//! Service notification: nghe sự kiện đơn hàng từ NATS, "gửi" thông báo cho khách.
//! Order không biết service này tồn tại. Thêm service thứ năm cũng không phải sửa order.

use std::time::Duration;

use anyhow::Context;
use async_nats::{
    HeaderMap,
    jetstream::{
        AckKind, Message,
        consumer::{PullConsumer, pull},
        stream::Stream,
    },
};
use futures_util::StreamExt;
use shop_common::telemetry::{self, TraceContext};
use shop_contracts::events::{OrderEvent, OrderEventKind};
use sqlx::PgPool;
use tokio_util::sync::CancellationToken;
use tracing::{Instrument, field};

const MAX_ATTEMPTS: i64 = 10;

pub async fn run(db: PgPool, stream: Stream, shutdown: CancellationToken) -> anyhow::Result<()> {
    let consumer: PullConsumer = stream
        .get_or_create_consumer(
            "notification",
            pull::Config {
                durable_name: Some("notification".into()),
                ack_wait: Duration::from_secs(30),
                ..Default::default()
            },
        )
        .await
        .context("không tạo được consumer")?;
    let mut messages = consumer.messages().await?;

    loop {
        // Chỉ dừng GIỮA hai tin, không bao giờ bỏ dở một tin
        let message = tokio::select! {
            () = shutdown.cancelled() => return Ok(()),
            message = messages.next() => message,
        };
        match message {
            Some(Ok(message)) => process(&db, message).await,
            // Mất kết nối tạm thời. Thư viện tự nối lại, ta chỉ cần gọi tiếp.
            Some(Err(e)) => {
                tracing::warn!(error = %e, "không nhận được tin từ NATS");
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            None => anyhow::bail!("luồng tin từ NATS đã đóng"),
        }
    }
}

async fn process(db: &PgPool, message: Message) {
    let span = tracing::info_span!(
        "notification.process",
        otel.kind = "consumer",
        trace_id = field::Empty
    );
    // Nối tiếp trace của request đặt hàng, dù request đó đã kết thúc từ lâu
    telemetry::set_parent(&span, &trace_of(message.headers.as_ref()));

    async {
        let attempt = message.info().map_or(1, |info| info.delivered);
        let (reply, result) = match handle(db, &message.payload).await {
            Ok(()) => (AckKind::Ack, "ok"),
            Err(Failure::Malformed(e)) => {
                // Term: đừng giao lại. Tin vẫn còn trong stream để con người xem.
                tracing::error!(error = %e, "tin không đọc được, bỏ qua");
                (AckKind::Term, "malformed")
            }
            Err(Failure::Database(e)) if attempt < MAX_ATTEMPTS => {
                tracing::warn!(error = %e, attempt, "sẽ thử lại");
                let delay = Duration::from_secs(1 << attempt.clamp(0, 6));
                (AckKind::Nak(Some(delay)), "retry")
            }
            Err(Failure::Database(e)) => {
                tracing::error!(error = %e, attempt, "bỏ cuộc");
                (AckKind::Term, "gave_up")
            }
        };
        metrics::counter!("notifications_total", "result" => result).increment(1);
        if let Err(e) = message.ack_with(reply).await {
            // Không sao: NATS sẽ giao lại, và handle() nhận ra tin trùng
            tracing::warn!(error = %e, "không ack được");
        }
    }
    .instrument(span)
    .await;
}

#[derive(Debug)]
pub enum Failure {
    /// Thử lại cũng vô ích
    Malformed(serde_json::Error),
    /// Có thể tự khỏi
    Database(sqlx::Error),
}

/// Idempotent: cùng một sự kiện tới 2 lần thì khách vẫn chỉ nhận 1 thông báo
pub async fn handle(db: &PgPool, payload: &[u8]) -> Result<(), Failure> {
    let event: OrderEvent = serde_json::from_slice(payload).map_err(Failure::Malformed)?;
    let body = match &event.kind {
        OrderEventKind::Paid { total } => {
            format!("Đơn {} đã thanh toán {total} đ", event.order_id)
        }
        OrderEventKind::Cancelled { reason } => {
            format!("Đơn {} đã bị huỷ: {reason}", event.order_id)
        }
    };
    let inserted = sqlx::query(
        "INSERT INTO notifications (event_id, user_id, body) VALUES ($1, $2, $3)
         ON CONFLICT (event_id) DO NOTHING",
    )
    .bind(event.id)
    .bind(event.user_id)
    .bind(&body)
    .execute(db)
    .await
    .map_err(Failure::Database)?
    .rows_affected();

    if inserted == 0 {
        tracing::info!(event_id = %event.id, "sự kiện trùng, bỏ qua");
    } else {
        tracing::info!(user_id = event.user_id, body, "đã thông báo cho khách");
    }
    Ok(())
}

fn trace_of(headers: Option<&HeaderMap>) -> TraceContext {
    headers
        .into_iter()
        .flat_map(HeaderMap::iter)
        .filter_map(|(name, values)| {
            Some((
                name.to_string().to_lowercase(),
                values.first()?.as_str().to_owned(),
            ))
        })
        .collect()
}
