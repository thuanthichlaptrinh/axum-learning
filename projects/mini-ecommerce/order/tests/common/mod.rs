#![allow(dead_code)] // mỗi file test là một chương trình riêng, không file nào dùng hết mọi hàm

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use async_trait::async_trait;
use shop_order::{
    AppState,
    adapters::auth::TokenVerifier,
    application::{ChargeOutcome, OutcomeUnknown, PaymentGateway},
    domain::{Cart, Line},
};
use sqlx::PgPool;
use uuid::Uuid;

/// Cổng thanh toán giả: trả lời theo ý ta và đếm số lần bị gọi
#[derive(Default)]
pub struct FakePayments {
    /// None = "không rõ kết quả"
    pub answer: Mutex<Option<ChargeOutcome>>,
    pub calls: AtomicUsize,
}

impl FakePayments {
    pub fn answers(answer: Option<ChargeOutcome>) -> Arc<Self> {
        Arc::new(Self {
            answer: Mutex::new(answer),
            calls: AtomicUsize::new(0),
        })
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl PaymentGateway for FakePayments {
    async fn charge(&self, _: Uuid, _: i64, _: &str) -> Result<ChargeOutcome, OutcomeUnknown> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        tokio::task::yield_now().await;
        let answer = self.answer.lock().unwrap().clone();
        answer.ok_or(OutcomeUnknown("giả lập".into()))
    }
}

pub fn declined() -> Option<ChargeOutcome> {
    Some(ChargeOutcome::Declined {
        reason: "hết tiền".into(),
    })
}

pub fn state(db: &PgPool, payments: Arc<dyn PaymentGateway>) -> AppState {
    AppState {
        db: db.clone(),
        payments,
        tokens: Arc::new(TokenVerifier::new("http://127.0.0.1:1").unwrap()),
    }
}

pub fn cart(lines: &[(i64, i32)]) -> Cart {
    Cart::new(lines.iter().map(|&(product_id, quantity)| Line {
        product_id,
        quantity,
    }))
    .unwrap()
}

pub async fn product(db: &PgPool, stock: i32) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO products (name, price, stock) VALUES ('x', 100, $1) RETURNING id",
    )
    .bind(stock)
    .fetch_one(db)
    .await
    .unwrap()
}

pub async fn stock(db: &PgPool, id: i64) -> i32 {
    sqlx::query_scalar("SELECT stock FROM products WHERE id = $1")
        .bind(id)
        .fetch_one(db)
        .await
        .unwrap()
}

/// Các sự kiện trong outbox, theo thứ tự ghi
pub async fn events(db: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT event->>'type' FROM outbox ORDER BY seq")
        .fetch_all(db)
        .await
        .unwrap()
}
