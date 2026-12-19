//! Hai việc chạy nền trong cùng tiến trình với API: đẩy outbox sang NATS, và làm nốt đơn bỏ dở.

use std::time::Duration;

use async_nats::{
    HeaderMap,
    jetstream::{self, message::PublishMessage},
};
use sqlx::PgPool;
use tokio_util::sync::CancellationToken;

use crate::{
    AppState,
    adapters::postgres::{self, OutboxRow},
    application,
};

const BATCH: i64 = 100;

/// Gọi `work` lặp đi lặp lại tới khi có lệnh tắt. Hết việc thì nghỉ `idle`, lỗi thì nghỉ lâu hơn.
/// Worker không bao giờ được chết vì một lỗi tạm thời của database hay NATS.
async fn repeat<E: std::fmt::Display>(
    name: &str,
    idle: Duration,
    shutdown: &CancellationToken,
    mut work: impl AsyncFnMut() -> Result<usize, E>,
) -> anyhow::Result<()> {
    while !shutdown.is_cancelled() {
        let pause = match work().await {
            Ok(0) => idle,
            Ok(_) => continue, // còn việc thì làm tiếp ngay
            Err(e) => {
                tracing::error!(worker = name, error = %e, "sẽ thử lại");
                Duration::from_secs(2)
            }
        };
        tokio::select! {
            () = shutdown.cancelled() => {}
            () = tokio::time::sleep(pause) => {}
        }
    }
    tracing::info!(worker = name, "đã dừng");
    Ok(())
}

pub async fn relay_outbox(
    db: PgPool,
    js: jetstream::Context,
    stream: String,
    shutdown: CancellationToken,
) -> anyhow::Result<()> {
    repeat(
        "outbox",
        Duration::from_millis(200),
        &shutdown,
        async || publish_batch(&db, &js, &stream).await,
    )
    .await
}

pub async fn reconcile_orders(state: AppState, shutdown: CancellationToken) -> anyhow::Result<()> {
    repeat("reconcile", Duration::from_secs(1), &shutdown, async || {
        let (pending, outbox_age) = postgres::backlog(&state.db).await?;
        metrics::gauge!("orders_pending").set(pending as f64);
        metrics::gauge!("outbox_oldest_unpublished_seconds").set(outbox_age);
        application::reconcile(&state).await
    })
    .await
}

/// Gửi một lô sự kiện. Sập ở bất kỳ dòng nào cũng không mất tin:
/// - sập trước commit: `published_at` chưa ghi, lần sau gửi lại, NATS bỏ bản trùng nhờ message id
/// - sập sau commit: đã xong việc
pub async fn publish_batch(
    db: &PgPool,
    js: &jetstream::Context,
    stream: &str,
) -> anyhow::Result<usize> {
    let mut tx = db.begin().await?;
    // SKIP LOCKED: instance khác đang gửi lô này thì ta lấy lô khác
    let rows: Vec<OutboxRow> = sqlx::query_as(
        "SELECT seq, event, trace FROM outbox WHERE published_at IS NULL
         ORDER BY seq LIMIT $1 FOR UPDATE SKIP LOCKED",
    )
    .bind(BATCH)
    .fetch_all(&mut *tx)
    .await?;
    if rows.is_empty() {
        return Ok(0);
    }

    // Gửi hết cả lô rồi mới chờ xác nhận, nhanh hơn nhiều so với gửi một cái chờ một cái
    let mut acks = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut headers = HeaderMap::new();
        for (key, value) in row.trace.iter() {
            headers.insert(key.as_str(), value.as_str());
        }
        let message = PublishMessage::build()
            .payload(serde_json::to_vec(&row.event.0)?.into())
            .headers(headers)
            .message_id(row.event.id.to_string());
        let subject = format!("{stream}.{}", row.event.kind.name());
        acks.push(js.send_publish(subject, message).await?);
    }
    for ack in acks {
        ack.await?;
    }

    let sent: Vec<i64> = rows.iter().map(|row| row.seq).collect();
    sqlx::query("UPDATE outbox SET published_at = now() WHERE seq = ANY($1)")
        .bind(&sent)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    metrics::counter!("outbox_published_total").increment(sent.len() as u64);
    Ok(sent.len())
}
