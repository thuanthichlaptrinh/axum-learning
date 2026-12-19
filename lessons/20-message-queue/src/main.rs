//! Bài 20: Message queue với NATS JetStream. Gửi việc cho service khác mà không cần nó đang sống.
//! Xem docs/axum-docs/16-message-queue.md
//!
//!   POST /emails ──publish──► NATS (lưu xuống đĩa) ──► worker ──ack──► xong
//!                                   ▲                     │
//!                                   └──── gửi lại ◄─nak───┘ lỗi
//!
//! Khác gì channel ở bài 15? Tin nằm ở NATS: server này sập, khởi động lại vẫn còn việc để làm,
//! và worker có thể là một chương trình khác, trên máy khác.
//!
//! Chạy:  docker compose up -d --wait     (bật NATS)
//!        cargo run -p lesson-20-message-queue
//! Thử:
//!   curl -i localhost:3000/emails -H 'content-type: application/json' -d '{"id":"a1","to":"an@example.com"}'
//!   Gửi lại đúng lệnh trên: worker KHÔNG gửi email lần hai (trùng id)
//!   curl -i localhost:3000/emails -H 'content-type: application/json' -d '{"id":"a2","to":"hong@example.com"}'
//!        → địa chỉ bắt đầu bằng "hong" luôn lỗi: xem log thử lại 3 lần rồi bỏ vào dead letter
//!   curl localhost:3000/dead-letters
//! Test:  cargo test -p lesson-20-message-queue      (cũng cần NATS)

use std::{collections::HashSet, time::Duration};

use anyhow::Context;
use async_nats::jetstream::{
    self, AckKind,
    consumer::{PullConsumer, pull},
    message::PublishMessage,
    stream,
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

const MAX_ATTEMPTS: i64 = 3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Email {
    id: String,
    to: String,
}

// ============================================================
// Phần 1: hàng đợi
// ============================================================

#[derive(Clone)]
struct Queue {
    js: jetstream::Context,
    stream: stream::Stream,
    /// Tên riêng, để mỗi test có một hàng đợi riêng
    name: String,
}

impl Queue {
    async fn connect(url: &str, name: &str) -> anyhow::Result<Self> {
        let client = async_nats::connect(url)
            .await
            .context("không kết nối được NATS, đã `docker compose up -d --wait` chưa?")?;
        let js = jetstream::new(client);
        // Stream: nơi NATS lưu tin. Mọi tin gửi vào các subject khai báo ở đây đều được giữ lại.
        let stream = js
            .get_or_create_stream(stream::Config {
                name: name.to_owned(),
                subjects: vec![format!("{name}.*")],
                // Trong 2 phút, tin có id trùng sẽ bị NATS bỏ qua
                duplicate_window: Duration::from_secs(120),
                max_age: Duration::from_secs(7 * 24 * 3600),
                ..Default::default()
            })
            .await?;
        Ok(Self {
            js,
            stream,
            name: name.to_owned(),
        })
    }

    async fn publish(&self, kind: &str, email: &Email) -> anyhow::Result<()> {
        let message = PublishMessage::build()
            .payload(serde_json::to_vec(email)?.into())
            .message_id(&email.id);
        self.js
            .send_publish(format!("{}.{kind}", self.name), message)
            .await? // đã gửi đi...
            .await?; // ...và NATS xác nhận ĐÃ LƯU. Bỏ dòng này thì có thể mất tin mà không biết.
        Ok(())
    }

    /// Consumer "durable": NATS nhớ worker này đã xử lý tới đâu, kể cả khi nó tắt đi.
    /// Nhiều worker dùng chung một tên thì NATS chia việc cho nhau.
    async fn consumer(&self) -> anyhow::Result<PullConsumer> {
        let consumer = self
            .stream
            .get_or_create_consumer(
                "email-worker",
                pull::Config {
                    durable_name: Some("email-worker".into()),
                    filter_subject: format!("{}.new", self.name),
                    // Nhận tin mà 30 giây chưa ack thì coi như worker đã chết, giao cho người khác
                    ack_wait: Duration::from_secs(30),
                    ..Default::default()
                },
            )
            .await?;
        Ok(consumer)
    }
}

// ============================================================
// Phần 2: worker
// ============================================================

/// JetStream đảm bảo "ít nhất một lần": worker gửi email xong mà sập TRƯỚC khi ack thì
/// tin sẽ được giao lại. Vì vậy worker phải tự nhận ra việc đã làm rồi.
/// Ở đây nhớ trong RAM cho gọn. Thật thì lưu vào database (xem projects/mini-ecommerce).
#[derive(Default)]
struct Worker {
    done: HashSet<String>,
}

impl Worker {
    async fn run(mut self, queue: Queue, retry_delay: Duration) -> anyhow::Result<()> {
        let mut messages = queue.consumer().await?.messages().await?;
        while let Some(message) = messages.next().await {
            let message = message?;
            // Đọc ra không được thì thử lại cũng vô ích. Term = đừng giao lại nữa.
            let Ok(email) = serde_json::from_slice::<Email>(&message.payload) else {
                tracing::error!("tin không đọc được, bỏ qua");
                message
                    .ack_with(AckKind::Term)
                    .await
                    .map_err(anyhow::Error::from_boxed)?;
                continue;
            };
            let attempt = message.info().map_err(anyhow::Error::from_boxed)?.delivered;

            let reply = match self.send(&email) {
                Ok(()) => AckKind::Ack,
                Err(e) if attempt < MAX_ATTEMPTS => {
                    tracing::warn!(id = email.id, attempt, "{e}, sẽ thử lại");
                    AckKind::Nak(Some(retry_delay * 2u32.pow(attempt as u32 - 1)))
                }
                Err(e) => {
                    // Dead letter: cất riêng cho con người xem, đừng để một tin hỏng chặn cả hàng
                    tracing::error!(id = email.id, attempt, "{e}, chuyển vào dead letter");
                    let dead = Email {
                        id: format!("dead-{}", email.id),
                        ..email
                    };
                    queue.publish("dead", &dead).await?;
                    AckKind::Term
                }
            };
            message
                .ack_with(reply)
                .await
                .map_err(anyhow::Error::from_boxed)?;
        }
        Ok(())
    }

    fn send(&mut self, email: &Email) -> Result<(), &'static str> {
        if self.done.contains(&email.id) {
            tracing::info!(id = email.id, "đã gửi trước đó rồi, bỏ qua");
            return Ok(());
        }
        if email.to.starts_with("hong") {
            return Err("máy chủ mail từ chối");
        }
        tracing::info!(id = email.id, to = email.to, "đã gửi email");
        self.done.insert(email.id.clone());
        Ok(())
    }
}

// ============================================================
// Phần 3: HTTP
// ============================================================

/// 202: đã nhận việc. NATS chết thì 503 ngay, không giả vờ đã nhận.
async fn enqueue(State(queue): State<Queue>, Json(email): Json<Email>) -> StatusCode {
    match queue.publish("new", &email).await {
        Ok(()) => StatusCode::ACCEPTED,
        Err(e) => {
            tracing::error!(error = %e, "không đưa được vào hàng đợi");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}

async fn dead_letters(State(queue): State<Queue>) -> Result<String, StatusCode> {
    let subject = format!("{}.dead", queue.name);
    match queue.stream.get_last_raw_message_by_subject(&subject).await {
        Ok(message) => Ok(String::from_utf8_lossy(&message.payload).into_owned()),
        Err(_) => Err(StatusCode::NOT_FOUND),
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter("info").init();
    let url = std::env::var("NATS_URL").unwrap_or("nats://localhost:54222".into());
    let queue = Queue::connect(&url, "lesson20").await?;

    let worker = tokio::spawn(Worker::default().run(queue.clone(), Duration::from_secs(1)));
    let app = Router::new()
        .route("/emails", post(enqueue))
        .route("/dead-letters", get(dead_letters))
        .with_state(queue);
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    tracing::info!("Đang chạy tại http://localhost:3000");
    tokio::select! {
        result = axum::serve(listener, app).into_future() => result?,
        result = worker => result??, // worker chết thì dừng luôn, đừng nhận việc mà không ai làm
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn queue() -> Queue {
        let url = std::env::var("NATS_URL").unwrap_or("nats://localhost:54222".into());
        let name = format!("test_{}", uuid::Uuid::new_v4().simple());
        Queue::connect(&url, &name).await.unwrap()
    }

    fn email(id: &str, to: &str) -> Email {
        Email {
            id: id.into(),
            to: to.into(),
        }
    }

    #[tokio::test]
    async fn duplicate_ids_are_stored_once() {
        let mut queue = queue().await;
        for _ in 0..3 {
            queue.publish("new", &email("1", "an@x.vn")).await.unwrap();
        }
        assert_eq!(queue.stream.info().await.unwrap().state.messages, 1);
        queue.js.delete_stream(&queue.name).await.unwrap();
    }

    #[tokio::test]
    async fn failing_messages_end_up_in_dead_letter() {
        let queue = queue().await;
        tokio::spawn(Worker::default().run(queue.clone(), Duration::from_millis(10)));
        queue
            .publish("new", &email("1", "hong@x.vn"))
            .await
            .unwrap();

        let dead = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                if let Ok(body) = dead_letters(State(queue.clone())).await {
                    return body;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("tin hỏng phải vào dead letter");
        assert!(dead.contains("dead-1"), "{dead}");
        queue.js.delete_stream(&queue.name).await.unwrap();
    }

    #[test]
    fn worker_is_idempotent() {
        let mut worker = Worker::default();
        assert_eq!(worker.send(&email("1", "an@x.vn")), Ok(()));
        assert_eq!(worker.send(&email("1", "an@x.vn")), Ok(()));
        assert_eq!(worker.done.len(), 1);
    }
}

// BÀI TẬP:
// 1. Tắt server bằng Ctrl+C, dùng `docker compose exec nats ...` hoặc viết một example nhỏ để gửi thêm
//    vài tin, rồi bật lại. Các tin đó có được xử lý không?
// 2. Chạy HAI server (đổi cổng server thứ hai), gửi 10 email. Việc được chia thế nào?
// 3. Đổi dead_letters để trả về TẤT CẢ tin hỏng, không chỉ tin cuối.
