//! Những tình huống dễ sai nhất: lỗi giữa chừng, gọi lặp, và nhiều người cùng mua một lúc.

mod common;

use std::time::Duration;

use common::*;
use futures_util::future::join_all;
use shop_order::{
    adapters::postgres::settle,
    application::{ChargeOutcome, OrderError, place_order, reconcile},
    domain::OrderStatus,
};
use sqlx::PgPool;

const APPROVED: Option<ChargeOutcome> = Some(ChargeOutcome::Approved);

#[sqlx::test]
async fn paid_order_takes_stock_and_emits_one_event(db: PgPool) {
    let state = state(&db, FakePayments::answers(APPROVED));
    let id = product(&db, 10).await;

    let order = place_order(&state, 1, "key-0001", &cart(&[(id, 3)]), "tok")
        .await
        .unwrap();
    assert_eq!((order.status, order.total), (OrderStatus::Paid, 300));
    assert_eq!(stock(&db, id).await, 7);
    assert_eq!(events(&db).await, ["paid"]);
}

#[sqlx::test]
async fn declined_order_gives_the_stock_back(db: PgPool) {
    let state = state(&db, FakePayments::answers(declined()));
    let id = product(&db, 10).await;

    let order = place_order(&state, 1, "key-0001", &cart(&[(id, 3)]), "tok")
        .await
        .unwrap();
    assert_eq!(order.status, OrderStatus::Cancelled);
    assert_eq!(order.cancel_reason.as_deref(), Some("hết tiền"));
    assert_eq!(stock(&db, id).await, 10);
    assert_eq!(events(&db).await, ["cancelled"]);
}

#[sqlx::test]
async fn unknown_outcome_stays_pending_until_reconciled(db: PgPool) {
    let payments = FakePayments::answers(None);
    let state = state(&db, payments.clone());
    let id = product(&db, 10).await;
    let place = async || {
        place_order(&state, 1, "key-0001", &cart(&[(id, 3)]), "tok")
            .await
            .unwrap()
    };

    // Không rõ kết quả: vẫn GIỮ hàng, chưa báo gì cho ai
    assert_eq!(place().await.status, OrderStatus::Pending);
    assert_eq!(stock(&db, id).await, 7);
    assert!(events(&db).await.is_empty());
    assert_eq!(
        reconcile(&state).await.unwrap(),
        0,
        "chưa tới giờ hẹn thì không được đụng vào"
    );

    let due = "UPDATE orders SET next_attempt_at = now() WHERE status = 'pending'";
    sqlx::query(due).execute(&db).await.unwrap();
    assert_eq!(reconcile(&state).await.unwrap(), 1); // payment vẫn chết
    assert_eq!(place().await.status, OrderStatus::Pending);

    *payments.answer.lock().unwrap() = APPROVED; // payment sống lại
    sqlx::query(due).execute(&db).await.unwrap();
    // Hai instance cùng chạy reconcile: chỉ một bên nhận được đơn
    let (a, b) = tokio::join!(reconcile(&state), reconcile(&state));
    assert_eq!(a.unwrap() + b.unwrap(), 1);
    assert_eq!(place().await.status, OrderStatus::Paid);
    assert_eq!(stock(&db, id).await, 7);
    assert_eq!(events(&db).await, ["paid"]);
}

#[sqlx::test]
async fn double_click_creates_one_order(db: PgPool) {
    let payments = FakePayments::answers(APPROVED);
    let state = state(&db, payments.clone());
    let id = product(&db, 10).await;

    let cart_1 = cart(&[(id, 1)]);
    let orders =
        join_all((0..10).map(|_| place_order(&state, 1, "key-0001", &cart_1, "tok"))).await;
    let first = orders[0].as_ref().unwrap().id;
    assert!(orders.iter().all(|o| o.as_ref().unwrap().id == first));
    assert_eq!((payments.calls(), stock(&db, id).await), (1, 9));

    // Cùng khoá nhưng nội dung khác: báo lỗi, đừng im lặng trả về đơn cũ
    let other = place_order(&state, 1, "key-0001", &cart(&[(id, 2)]), "tok").await;
    assert!(matches!(other, Err(OrderError::KeyReused)));
    // Khoá chỉ có ý nghĩa trong phạm vi một người dùng
    let someone_else = place_order(&state, 2, "key-0001", &cart_1, "tok")
        .await
        .unwrap();
    assert_ne!(someone_else.id, first);
}

#[sqlx::test]
async fn never_sells_more_than_in_stock(db: PgPool) {
    let state = state(&db, FakePayments::answers(APPROVED));
    let id = product(&db, 5).await;

    let one = cart(&[(id, 1)]);
    let results =
        join_all((0..20).map(|user| place_order(&state, user, "key-0001", &one, "tok"))).await;
    let sold = results.iter().filter(|r| r.is_ok()).count();
    let refused = results
        .iter()
        .filter(|r| matches!(r, Err(OrderError::OutOfStock(p)) if *p == id))
        .count();
    assert_eq!((sold, refused), (5, 15));
    assert_eq!(stock(&db, id).await, 0);
}

#[sqlx::test]
async fn a_failed_line_releases_the_others_and_the_key(db: PgPool) {
    let payments = FakePayments::answers(APPROVED);
    let state = state(&db, payments.clone());
    let (plenty, empty) = (product(&db, 10).await, product(&db, 0).await);

    let result = place_order(
        &state,
        1,
        "key-0001",
        &cart(&[(plenty, 2), (empty, 1)]),
        "tok",
    )
    .await;
    assert!(matches!(result, Err(OrderError::OutOfStock(p)) if p == empty));
    let result = place_order(&state, 1, "key-0001", &cart(&[(999_999, 1)]), "tok").await;
    assert!(matches!(result, Err(OrderError::NoSuchProduct(999_999))));
    assert_eq!((stock(&db, plenty).await, payments.calls()), (10, 0));

    // Đơn không thành thì khoá vẫn dùng lại được
    place_order(&state, 1, "key-0001", &cart(&[(plenty, 2)]), "tok")
        .await
        .unwrap();
}

/// Request gốc và worker cùng chốt một đơn: hàng chỉ được trả lại một lần
#[sqlx::test]
async fn settling_twice_has_no_extra_effect(db: PgPool) {
    let state = state(&db, FakePayments::answers(None));
    let id = product(&db, 10).await;
    let order = place_order(&state, 1, "key-0001", &cart(&[(id, 3)]), "tok")
        .await
        .unwrap();

    let outcome = declined().unwrap();
    for _ in 0..2 {
        settle(&db, order.id, &outcome).await.unwrap();
    }
    settle(&db, order.id, &ChargeOutcome::Approved)
        .await
        .unwrap(); // kết quả cũ không đổi được nữa
    assert_eq!(stock(&db, id).await, 10);
    assert_eq!(events(&db).await, ["cancelled"]);
}

/// Deadlock chỉ thỉnh thoảng mới xảy ra, nên chạy song song cho nhiều rồi cầu may là test tồi.
/// Thay vào đó kiểm tra thẳng nguyên nhân: mọi nơi phải khoá sản phẩm theo id TĂNG DẦN.
#[sqlx::test]
async fn products_are_always_locked_in_id_order(db: PgPool) {
    let state = state(&db, FakePayments::answers(None));
    let (low, high) = (product(&db, 10).await, product(&db, 10).await);
    let both = cart(&[(high, 1), (low, 1)]);
    let order = place_order(&state, 1, "key-0001", &both, "tok")
        .await
        .unwrap();

    let buy = async {
        place_order(&state, 2, "key-0001", &both, "tok")
            .await
            .map(drop)
            .unwrap()
    };
    assert_waits_for_first_only(&db, low, high, buy).await;
    let outcome = declined().unwrap();
    let restock = async { settle(&db, order.id, &outcome).await.unwrap() };
    assert_waits_for_first_only(&db, low, high, restock).await;
}

/// Ta giữ khoá `first`, rồi chạy `work`. Khi `work` đã đứng chờ thì `second` phải còn tự do.
async fn assert_waits_for_first_only(db: &PgPool, first: i64, second: i64, work: impl Future) {
    const LOCK: &str = "SELECT id FROM products WHERE id = $1 FOR UPDATE NOWAIT";
    let mut ours = db.begin().await.unwrap();
    sqlx::query(LOCK)
        .bind(first)
        .execute(&mut *ours)
        .await
        .unwrap();

    let check = async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM pg_stat_activity
                 WHERE datname = current_database() AND wait_event_type = 'Lock')",
            )
            .fetch_one(db)
            .await
            .unwrap();
            if waiting {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let free = sqlx::query(LOCK).bind(second).execute(db).await;
        ours.rollback().await.unwrap(); // thả ra cho `work` chạy nốt
        free.expect("sản phẩm id lớn bị khoá trước id nhỏ: có thể deadlock");
    };
    tokio::time::timeout(Duration::from_secs(10), async { tokio::join!(check, work) })
        .await
        .expect("không ai đứng chờ khoá");
}
