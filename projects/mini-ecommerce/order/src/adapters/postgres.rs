//! Mọi câu SQL của service nằm ở đây.

use chrono::{DateTime, Utc};
use serde::Serialize;
use shop_common::telemetry::{self, TraceContext};
use shop_contracts::events::{OrderEvent, OrderEventKind};
use sqlx::{FromRow, PgPool, types::Json};
use uuid::Uuid;

use crate::{
    application::{ChargeOutcome, OrderError},
    domain::{Cart, OrderStatus},
};

#[derive(Debug, Serialize, FromRow)]
pub struct Product {
    pub id: i64,
    pub name: String,
    pub price: i64,
    pub stock: i32,
}

#[derive(Debug, Serialize, FromRow)]
pub struct Order {
    pub id: Uuid,
    pub status: OrderStatus,
    pub total: i64,
    pub cancel_reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Đủ thông tin để gọi payment
#[derive(Debug, FromRow)]
pub struct PendingCharge {
    pub order_id: Uuid,
    pub total: i64,
    pub card_token: String,
}

pub enum Created {
    New(PendingCharge),
    Existing(Order),
}

pub async fn list_products(db: &PgPool) -> sqlx::Result<Vec<Product>> {
    sqlx::query_as("SELECT id, name, price, stock FROM products ORDER BY id")
        .fetch_all(db)
        .await
}

pub async fn find_order(db: &PgPool, user_id: i64, id: Uuid) -> sqlx::Result<Option<Order>> {
    sqlx::query_as(
        "SELECT id, status, total, cancel_reason, created_at FROM orders
         WHERE id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await
}

pub async fn list_orders(db: &PgPool, user_id: i64) -> sqlx::Result<Vec<Order>> {
    sqlx::query_as(
        "SELECT id, status, total, cancel_reason, created_at FROM orders
         WHERE user_id = $1 ORDER BY created_at DESC LIMIT 50",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

/// Bước 1 của saga: giữ hàng và tạo đơn, tất cả hoặc không gì cả.
pub async fn create_order(
    db: &PgPool,
    user_id: i64,
    key: &str,
    cart: &Cart,
    card_token: &str,
) -> Result<Created, OrderError> {
    let id = Uuid::new_v4();
    let fingerprint = cart.fingerprint(card_token);
    let mut tx = db.begin().await?;

    // Hai request cùng khoá tới cùng lúc: cái thứ hai CHỜ ở đây tới khi cái đầu commit, rồi thấy trùng.
    // next_attempt_at sau 30 giây: trong lúc request này tự xử lý, worker đừng chen vào.
    let inserted = sqlx::query(
        "INSERT INTO orders (id, user_id, idempotency_key, fingerprint, card_token, next_attempt_at)
         VALUES ($1, $2, $3, $4, $5, now() + interval '30 seconds')
         ON CONFLICT (user_id, idempotency_key) DO NOTHING",
    )
    .bind(id)
    .bind(user_id)
    .bind(key)
    .bind(&fingerprint)
    .bind(card_token)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if inserted == 0 {
        tx.rollback().await?;
        return existing_order(db, user_id, key, &fingerprint).await;
    }

    let mut total = 0;
    for line in cart.lines() {
        // Kiểm tra VÀ trừ kho trong một câu lệnh. SELECT trước rồi UPDATE sau thì hai người
        // cùng thấy "còn 1 cái" và cùng mua được.
        let price: Option<i64> = sqlx::query_scalar(
            "UPDATE products SET stock = stock - $2 WHERE id = $1 AND stock >= $2 RETURNING price",
        )
        .bind(line.product_id)
        .bind(line.quantity)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(price) = price else {
            let exists: bool =
                sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM products WHERE id = $1)")
                    .bind(line.product_id)
                    .fetch_one(&mut *tx)
                    .await?;
            // Return sớm thì tx tự rollback: hàng đã giữ ở các dòng trước được trả lại hết
            return Err(if exists {
                OrderError::OutOfStock(line.product_id)
            } else {
                OrderError::NoSuchProduct(line.product_id)
            });
        };
        sqlx::query(
            "INSERT INTO order_items (order_id, product_id, quantity, unit_price)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(id)
        .bind(line.product_id)
        .bind(line.quantity)
        .bind(price)
        .execute(&mut *tx)
        .await?;
        total += price * i64::from(line.quantity);
    }
    sqlx::query("UPDATE orders SET total = $2 WHERE id = $1")
        .bind(id)
        .bind(total)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(Created::New(PendingCharge {
        order_id: id,
        total,
        card_token: card_token.to_owned(),
    }))
}

async fn existing_order(
    db: &PgPool,
    user_id: i64,
    key: &str,
    fingerprint: &[u8],
) -> Result<Created, OrderError> {
    let (id, saved): (Uuid, Vec<u8>) = sqlx::query_as(
        "SELECT id, fingerprint FROM orders WHERE user_id = $1 AND idempotency_key = $2",
    )
    .bind(user_id)
    .bind(key)
    .fetch_one(db)
    .await?;
    if saved != fingerprint {
        return Err(OrderError::KeyReused);
    }
    let order = find_order(db, user_id, id)
        .await?
        .ok_or(sqlx::Error::RowNotFound)?;
    Ok(Created::Existing(order))
}

/// Bước 3 của saga: chốt đơn. Gọi bao nhiêu lần cũng được, chỉ lần đầu có tác dụng.
pub async fn settle(db: &PgPool, order_id: Uuid, outcome: &ChargeOutcome) -> sqlx::Result<()> {
    let (status, reason) = match outcome {
        ChargeOutcome::Approved => (OrderStatus::Paid, None),
        ChargeOutcome::Declined { reason } => (OrderStatus::Cancelled, Some(reason.clone())),
    };
    let mut tx = db.begin().await?;

    // `AND status = 'pending'` là chìa khoá: request gốc và worker cùng chốt một đơn
    // thì chỉ một bên thắng, hàng không bị trả lại hai lần.
    let settled: Option<(i64, i64)> = sqlx::query_as(
        "UPDATE orders SET status = $2, cancel_reason = $3, card_token = NULL
         WHERE id = $1 AND status = 'pending' RETURNING user_id, total",
    )
    .bind(order_id)
    .bind(status)
    .bind(&reason)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((user_id, total)) = settled else {
        return Ok(());
    };

    let kind = match reason {
        None => OrderEventKind::Paid { total },
        Some(reason) => {
            restock(&mut tx, order_id).await?;
            OrderEventKind::Cancelled { reason }
        }
    };
    let event = OrderEvent {
        id: Uuid::new_v4(),
        order_id,
        user_id,
        occurred_at: Utc::now(),
        kind,
    };
    // Cùng transaction với UPDATE ở trên: hoặc có cả hai, hoặc không có gì
    sqlx::query("INSERT INTO outbox (event, trace) VALUES ($1, $2)")
        .bind(Json(event))
        .bind(Json(telemetry::inject()))
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}

/// Bước "làm ngược": trả hàng về kho, theo đúng thứ tự product_id để tránh deadlock
async fn restock(tx: &mut sqlx::PgTransaction<'_>, order_id: Uuid) -> sqlx::Result<()> {
    let items: Vec<(i64, i32)> = sqlx::query_as(
        "SELECT product_id, quantity FROM order_items WHERE order_id = $1 ORDER BY product_id",
    )
    .bind(order_id)
    .fetch_all(&mut **tx)
    .await?;
    for (product_id, quantity) in items {
        sqlx::query("UPDATE products SET stock = stock + $2 WHERE id = $1")
            .bind(product_id)
            .bind(quantity)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

/// Nhận về các đơn pending đã quá hẹn, đồng thời hẹn lần sau (5s, 10s, 20s... tối đa 5 phút).
/// SKIP LOCKED: dòng nào instance khác đang giữ thì bỏ qua, không đứng chờ.
pub async fn claim_stale_orders(db: &PgPool, limit: i64) -> sqlx::Result<Vec<PendingCharge>> {
    sqlx::query_as(
        "UPDATE orders SET
             attempts = attempts + 1,
             next_attempt_at = now()
                 + LEAST(interval '5 minutes', interval '5 seconds' * power(2, LEAST(attempts, 10)))
         WHERE id IN (
             SELECT id FROM orders
             WHERE status = 'pending' AND next_attempt_at <= now()
             ORDER BY next_attempt_at LIMIT $1
             FOR UPDATE SKIP LOCKED
         )
         RETURNING id AS order_id, total, card_token",
    )
    .bind(limit)
    .fetch_all(db)
    .await
}

/// Số đơn đang chờ và tuổi của sự kiện cũ nhất chưa gửi. Hai con số đáng báo động nhất của service này.
pub async fn backlog(db: &PgPool) -> sqlx::Result<(i64, f64)> {
    sqlx::query_as(
        "SELECT
             (SELECT count(*) FROM orders WHERE status = 'pending'),
             (SELECT coalesce(extract(epoch FROM now() - min(created_at)), 0)::float8
              FROM outbox WHERE published_at IS NULL)",
    )
    .fetch_one(db)
    .await
}

#[derive(FromRow)]
pub struct OutboxRow {
    pub seq: i64,
    pub event: Json<OrderEvent>,
    pub trace: Json<TraceContext>,
}
