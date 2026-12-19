//! Order nói chuyện với hàng xóm THẬT: service payment, service auth và NATS.

mod common;

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use common::*;
use serde_json::{Value, json};
use shop_auth::token::Signer;
use shop_common::nats;
use shop_order::{
    AppState,
    adapters::{auth::TokenVerifier, http::app, payment_grpc::GrpcPayments, worker::publish_batch},
    application::{ChargeOutcome, PaymentGateway, place_order},
};
use shop_payment::{Chaos, PaymentService};
use sqlx::PgPool;
use tokio::{net::TcpListener, time::Instant};
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;
use uuid::Uuid;

static PAYMENT_MIGRATIONS: sqlx::migrate::Migrator = sqlx::migrate!("../payment/migrations");

async fn payments(db: PgPool, chaos: Chaos) -> GrpcPayments {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let service = PaymentService { db, chaos };
    tokio::spawn(shop_payment::serve(
        listener,
        service,
        CancellationToken::new(),
    ));
    GrpcPayments::new(&url).unwrap()
}

#[sqlx::test(migrator = "PAYMENT_MIGRATIONS")]
async fn flaky_payment_never_charges_twice(db: PgPool) {
    // 40% lời gọi lỗi, một nửa trong số đó lỗi SAU khi đã trừ tiền
    let chaos = Chaos {
        fail_percent: 40,
        ..Default::default()
    };
    let gateway = payments(db.clone(), chaos).await;
    for _ in 0..30 {
        let order = Uuid::new_v4();
        // Làm như reconcile: hỏi tới khi có câu trả lời
        while gateway.charge(order, 100, "tok_ok").await.is_err() {}
    }
    let (count, sum): (i64, i64) =
        sqlx::query_as("SELECT count(*), sum(amount)::bigint FROM payments")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!((count, sum), (30, 3000));
}

#[sqlx::test(migrator = "PAYMENT_MIGRATIONS")]
async fn understands_declines_and_gives_up_on_a_hung_payment(db: PgPool) {
    let gateway = payments(db.clone(), Chaos::default()).await;
    let declined = gateway
        .charge(Uuid::new_v4(), 100, "tok_declined")
        .await
        .unwrap();
    assert!(matches!(declined, ChargeOutcome::Declined { reason } if !reason.is_empty()));

    let hung = Chaos {
        latency: Duration::from_secs(60),
        ..Default::default()
    };
    let gateway = payments(db, hung).await;
    let start = Instant::now();
    assert!(gateway.charge(Uuid::new_v4(), 100, "tok_ok").await.is_err());
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
}

#[sqlx::test]
async fn outbox_reaches_nats_exactly_once(db: PgPool) {
    let url = std::env::var("NATS_URL").expect("test cần NATS_URL (xem .env.example)");
    let name = format!("test_{}", Uuid::new_v4().simple());
    let (js, mut stream) = nats::connect(&url, &name).await.unwrap();

    let state = state(&db, FakePayments::answers(Some(ChargeOutcome::Approved)));
    let id = product(&db, 10).await;
    for user in 0..3 {
        place_order(&state, user, "key-0001", &cart(&[(id, 1)]), "tok")
            .await
            .unwrap();
    }
    assert_eq!(publish_batch(&db, &js, &name).await.unwrap(), 3);
    assert_eq!(publish_batch(&db, &js, &name).await.unwrap(), 0);

    // Giả lập sập ngay trước commit: NATS đã nhận nhưng database chưa kịp ghi nhớ
    sqlx::query("UPDATE outbox SET published_at = NULL")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(publish_batch(&db, &js, &name).await.unwrap(), 3);
    assert_eq!(stream.info().await.unwrap().state.messages, 3);

    let message = stream.get_raw_message(1).await.unwrap();
    assert_eq!(message.subject.as_str(), format!("{name}.paid"));
    js.delete_stream(&name).await.unwrap();
}

/// Một server chỉ phát khoá công khai, như service auth
async fn jwks_server(signer: &Signer) -> String {
    let jwks = signer.jwks().clone();
    let app = Router::new().route(
        "/.well-known/jwks.json",
        axum::routing::get(async move || axum::Json(jwks)),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async { axum::serve(listener, app).await });
    url
}

async fn send(app: &Router, req: Request<Body>) -> (StatusCode, Value) {
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[sqlx::test]
async fn http_api(db: PgPool) {
    let signer = Signer::from_seed(&"07".repeat(32)).unwrap();
    let app = app(AppState {
        tokens: Arc::new(TokenVerifier::new(&jwks_server(&signer).await).unwrap()),
        ..state(&db, FakePayments::answers(Some(ChargeOutcome::Approved)))
    });
    let (an, binh) = (signer.sign(1).unwrap(), signer.sign(2).unwrap());
    let id = product(&db, 10).await;

    let place = |token: &str, key: &str, quantity: i32| {
        Request::post("/orders")
            .header("authorization", format!("Bearer {token}"))
            .header("idempotency-key", key)
            .header("content-type", "application/json")
            .body(Body::from(
                json!({ "items": [{ "product_id": id, "quantity": quantity }], "card_token": "tok" })
                    .to_string(),
            ))
            .unwrap()
    };
    let (status, order) = send(&app, place(&an, "key-0001", 2)).await;
    assert_eq!(
        (status, order["status"].as_str()),
        (StatusCode::CREATED, Some("paid"))
    );

    // Mỗi dòng: request sai và mã lỗi phải nhận được
    let stranger = Signer::from_seed(&"08".repeat(32))
        .unwrap()
        .sign(1)
        .unwrap(); // khoá lạ
    for (req, status, code) in [
        (
            place("rac", "key-0002", 1),
            StatusCode::UNAUTHORIZED,
            "UNAUTHORIZED",
        ),
        (
            place(&stranger, "key-0002", 1),
            StatusCode::UNAUTHORIZED,
            "UNAUTHORIZED",
        ),
        (
            place(&an, "ngan", 1),
            StatusCode::BAD_REQUEST,
            "IDEMPOTENCY_KEY_REQUIRED",
        ),
        (
            place(&an, "key-0002", 0),
            StatusCode::UNPROCESSABLE_ENTITY,
            "VALIDATION_ERROR",
        ),
        (
            place(&an, "key-0001", 3),
            StatusCode::UNPROCESSABLE_ENTITY,
            "IDEMPOTENCY_KEY_REUSED",
        ),
        (
            place(&an, "key-0002", 99),
            StatusCode::CONFLICT,
            "OUT_OF_STOCK",
        ),
    ] {
        let (got, body) = send(&app, req).await;
        assert_eq!((got, body["error"]["code"].as_str()), (status, Some(code)));
    }

    // Đơn của An: An xem được, Bình thì 404
    let show = |token: &str| {
        Request::get(format!("/orders/{}", order["id"].as_str().unwrap()))
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap()
    };
    assert_eq!(send(&app, show(&an)).await.0, StatusCode::OK);
    assert_eq!(send(&app, show(&binh)).await.0, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn auth_outage_is_503_not_401(db: PgPool) {
    let app = app(state(&db, FakePayments::answers(None))); // địa chỉ auth trỏ vào chỗ không có ai
    let token = Signer::from_seed(&"07".repeat(32))
        .unwrap()
        .sign(1)
        .unwrap();
    let req = Request::get("/orders")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app, req).await.0, StatusCode::SERVICE_UNAVAILABLE);
}
