use std::time::Duration;

use shop_common::nats;
use shop_contracts::events::{OrderEvent, OrderEventKind};
use shop_notification::{Failure, handle, run};
use sqlx::PgPool;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

fn event() -> OrderEvent {
    OrderEvent {
        id: Uuid::new_v4(),
        order_id: Uuid::new_v4(),
        user_id: 7,
        occurred_at: chrono::Utc::now(),
        kind: OrderEventKind::Paid { total: 99_000 },
    }
}

async fn count(db: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM notifications")
        .fetch_one(db)
        .await
        .unwrap()
}

#[sqlx::test]
async fn duplicates_notify_once(db: PgPool) {
    let payload = serde_json::to_vec(&event()).unwrap();
    for _ in 0..3 {
        handle(&db, &payload).await.unwrap();
    }
    assert_eq!(count(&db).await, 1);
    let bad = handle(&db, b"khong phai json").await;
    assert!(matches!(bad, Err(Failure::Malformed(_))));
}

#[sqlx::test]
async fn consumes_from_nats_and_survives_bad_messages(db: PgPool) {
    let url = std::env::var("NATS_URL").expect("test cần NATS_URL (xem .env.example)");
    let name = format!("test_{}", Uuid::new_v4().simple());
    let (js, stream) = nats::connect(&url, &name).await.unwrap();
    let shutdown = CancellationToken::new();
    let worker = tokio::spawn(run(db.clone(), stream, shutdown.clone()));

    // Tin hỏng đứng trước không được chặn tin tốt đứng sau
    let good = serde_json::to_vec(&event()).unwrap();
    for payload in [b"hong".to_vec(), good] {
        let ack = js.publish(format!("{name}.paid"), payload.into()).await;
        ack.unwrap().await.unwrap();
    }
    tokio::time::timeout(Duration::from_secs(10), async {
        while count(&db).await < 1 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("thông báo phải được ghi");

    shutdown.cancel();
    worker.await.unwrap().unwrap(); // dừng êm, không lỗi
    js.delete_stream(&name).await.unwrap();
}
