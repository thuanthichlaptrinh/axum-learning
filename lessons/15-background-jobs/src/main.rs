//! Bài 15: Background job và graceful shutdown.
//! Xem docs/axum-docs/12-production.md, mục 3 (Graceful shutdown) và mục 7 (Background job).
//!
//! Chạy:  cargo run -p lesson-15-background-jobs
//! Thử:
//!   curl -i -X POST localhost:3000/emails -H 'content-type: application/json' -d '{"to":"an@example.com"}'
//!        → 202 NGAY LẬP TỨC, việc gửi (3 giây) chạy phía sau
//!   curl localhost:3000/emails/1            (queued → sending → sent)
//!   Gửi thật nhanh hơn 5 email:             (503: hàng đợi đầy)
//!   for i in 1 2 3 4 5 6 7 8; do curl -s -w ' [%{http_code}]\n' -X POST localhost:3000/emails -H 'content-type: application/json' -d '{"to":"x"}'; done
//!   Gửi vài email rồi bấm Ctrl+C: server chờ gửi nốt rồi mới tắt.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::{self, error::TrySendError};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

struct Job {
    id: u64,
    to: String,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Queued,
    Sending,
    Sent,
}

type Statuses = Arc<Mutex<HashMap<u64, Status>>>;

#[derive(Clone)]
struct AppState {
    queue: mpsc::Sender<Job>,
    statuses: Statuses,
    next_id: Arc<AtomicU64>,
}

#[derive(Deserialize)]
struct NewEmail {
    to: String,
}

/// 202 Accepted: "đã nhận, sẽ làm", khác với 201 Created là "đã làm xong"
async fn send_email(
    State(state): State<AppState>,
    Json(input): Json<NewEmail>,
) -> Result<(StatusCode, Json<u64>), (StatusCode, &'static str)> {
    let id = state.next_id.fetch_add(1, Ordering::Relaxed);
    state.statuses.lock().unwrap().insert(id, Status::Queued);

    // try_send: hàng đợi đầy thì báo lỗi ngay. Dùng send().await thì request sẽ phải chờ.
    let job = Job { id, to: input.to };
    state.queue.try_send(job).map_err(|e| {
        state.statuses.lock().unwrap().remove(&id);
        match e {
            TrySendError::Full(_) => (StatusCode::SERVICE_UNAVAILABLE, "hàng đợi đầy"),
            TrySendError::Closed(_) => (StatusCode::SERVICE_UNAVAILABLE, "server đang tắt"),
        }
    })?;
    Ok((StatusCode::ACCEPTED, Json(id)))
}

async fn email_status(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> Result<Json<Status>, StatusCode> {
    let statuses = state.statuses.lock().unwrap();
    statuses
        .get(&id)
        .copied()
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

/// Worker: lấy từng job ra làm. Kết thúc khi mọi Sender bị drop VÀ hàng đợi đã rỗng.
async fn worker(mut queue: mpsc::Receiver<Job>, statuses: Statuses) {
    while let Some(job) = queue.recv().await {
        statuses.lock().unwrap().insert(job.id, Status::Sending);
        tracing::info!(job.id, "đang gửi email tới {}", job.to);
        tokio::time::sleep(Duration::from_secs(3)).await; // giả lập việc chậm
        statuses.lock().unwrap().insert(job.id, Status::Sent);
        tracing::info!(job.id, "gửi xong");
    }
    tracing::info!("worker: hết việc, nghỉ");
}

/// Job định kỳ: chạy mỗi 10 giây cho tới khi có lệnh tắt
async fn report(statuses: Statuses, shutdown: CancellationToken) {
    let mut interval = tokio::time::interval(Duration::from_secs(10));
    loop {
        tokio::select! {
            _ = interval.tick() => {
                let total = statuses.lock().unwrap().len();
                tracing::info!("báo cáo: đã nhận {total} email");
            }
            () = shutdown.cancelled() => break,
        }
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().with_env_filter("info").init();

    // Giới hạn 5: hàng đợi vô hạn (unbounded) sẽ ăn hết RAM khi việc đến nhanh hơn làm
    let (queue, jobs) = mpsc::channel(5);
    let statuses = Statuses::default();
    let shutdown = CancellationToken::new(); // "công tắc" báo tắt cho mọi task
    let tracker = TaskTracker::new(); //        đếm task đang chạy để chờ chúng xong

    tracker.spawn(worker(jobs, statuses.clone()));
    tracker.spawn(report(statuses.clone(), shutdown.clone()));

    let app = Router::new()
        .route("/emails", post(send_email))
        .route("/emails/{id}", get(email_status))
        .with_state(AppState {
            queue, // chuyển hẳn vào app: server tắt → queue bị drop → worker biết hết việc
            statuses,
            next_id: Arc::new(AtomicU64::new(1)),
        });

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    tracing::info!("Đang chạy tại http://localhost:3000, bấm Ctrl+C để tắt");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            tokio::signal::ctrl_c().await.unwrap();
            tracing::info!("đang tắt: ngừng nhận request mới");
        })
        .await
        .unwrap();

    shutdown.cancel(); // báo cho job định kỳ dừng
    tracker.close(); //   không nhận thêm task
    // Chờ các task xong, nhưng không chờ mãi
    if tokio::time::timeout(Duration::from_secs(30), tracker.wait())
        .await
        .is_err()
    {
        tracing::warn!("quá 30 giây, bỏ dở các việc còn lại");
    }
    tracing::info!("tạm biệt");
}

// Hàng đợi này nằm trong RAM: server sập (mất điện, kill -9) là MẤT việc.
// Việc quan trọng (thanh toán, email hoá đơn) phải lưu vào Postgres hoặc message queue,
// sẽ gặp lại ở Project 4.

// BÀI TẬP:
// 1. Chạy 2 worker song song. Gợi ý: Receiver không clone được, bọc trong Arc<tokio::sync::Mutex<_>>.
// 2. Cho việc gửi thất bại ngẫu nhiên, thử lại tối đa 3 lần, mỗi lần chờ lâu gấp đôi (1s, 2s, 4s).
// 3. Đổi try_send thành send().await rồi chạy lại vòng lặp 8 email. Khác nhau thế nào?
