use futures_util::future::join_all;
use shop_contracts::payment::{
    ChargeRequest, ChargeResponse, charge_response::Status as ChargeStatus,
    payments_server::Payments,
};
use shop_payment::{Chaos, PaymentService};
use sqlx::PgPool;
use tonic::{Code, Request, Status};
use uuid::Uuid;

async fn charge(
    service: &PaymentService,
    order_id: Uuid,
    amount: i64,
    card: &str,
) -> Result<ChargeResponse, Status> {
    let request = ChargeRequest {
        order_id: order_id.to_string(),
        amount,
        card_token: card.into(),
    };
    Ok(service.charge(Request::new(request)).await?.into_inner())
}

#[sqlx::test]
async fn charging_twice_takes_money_once(db: PgPool) {
    let service = PaymentService {
        db: db.clone(),
        chaos: Chaos::default(),
    };
    let order = Uuid::new_v4();

    // 10 lời gọi cùng lúc cho cùng một đơn
    // 10 lời gọi CÙNG LÚC cho cùng một đơn
    let calls = (0..10).map(|_| charge(&service, order, 500, "tok_ok"));
    for result in join_all(calls).await {
        assert_eq!(result.unwrap().status(), ChargeStatus::Approved);
    }
    // Gọi lại bằng thẻ khác vẫn nhận kết quả cũ
    let again = charge(&service, order, 500, "tok_declined").await.unwrap();
    assert_eq!(again.status(), ChargeStatus::Approved);

    let total: Option<i64> = sqlx::query_scalar("SELECT sum(amount)::bigint FROM payments")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(total, Some(500));
}

#[sqlx::test]
async fn bad_requests_and_declines(db: PgPool) {
    let service = PaymentService {
        db,
        chaos: Chaos::default(),
    };
    let order = Uuid::new_v4();
    let declined = charge(&service, order, 500, "tok_declined").await.unwrap();
    assert_eq!(declined.status(), ChargeStatus::Declined);
    assert!(!declined.decline_reason.is_empty());

    let code = async |id, amount| {
        charge(&service, id, amount, "tok_ok")
            .await
            .unwrap_err()
            .code()
    };
    assert_eq!(code(order, 999).await, Code::FailedPrecondition); // số tiền khác lần trước
    assert_eq!(code(Uuid::new_v4(), 0).await, Code::InvalidArgument);
}
