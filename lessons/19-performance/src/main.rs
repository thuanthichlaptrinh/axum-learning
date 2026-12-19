//! Bài 19: Hiệu năng. Đo trước, sửa sau, và đừng chặn runtime.
//! Xem docs/axum-docs/17-performance.md
//!
//! Chạy:  cargo run --release -p lesson-19-performance     (luôn đo bằng --release)
//! Thử (server cố tình chỉ dùng 2 luồng để dễ thấy):
//!   Gửi 2 việc nặng kiểu SAI, rồi đo /ping:
//!     for i in 1 2; do curl -s localhost:3000/blocking & done; sleep 0.2
//!     curl -s -w ' %{time_total}s\n' localhost:3000/ping; wait
//!       → /ping chẳng làm gì cũng phải chờ vài giây: hai luồng đều bị chiếm
//!   Làm lại với /spawn-blocking thay cho /blocking: /ping trả lời ngay.
//! Benchmark:  cargo bench -p lesson-19-performance
//! Test:       cargo test -p lesson-19-performance

use std::{sync::Arc, time::Instant};

use axum::{Router, extract::State, http::StatusCode, routing::get};
use lesson_19_performance::heavy_cpu_work;
use tokio::sync::Semaphore;

const ROUNDS: u64 = 1_500_000_000;

/// SAI: không có .await nào, nên luồng Tokio bị giữ từ đầu đến cuối.
/// Mọi request khác đang nằm trên luồng đó đều đứng hình.
async fn blocking() -> String {
    let start = Instant::now();
    let hash = heavy_cpu_work(ROUNDS);
    format!("{hash:x} sau {:.1?}\n", start.elapsed())
}

/// ĐÚNG: chuyển sang nhóm luồng riêng dành cho việc nặng, luồng Tokio rảnh tay phục vụ người khác.
/// Nhóm đó có tới 512 luồng, mà CPU chỉ có vài nhân, nên cần Semaphore để giới hạn.
async fn offloaded(State(cpu): State<Arc<Semaphore>>) -> Result<String, StatusCode> {
    let start = Instant::now();
    let permit = cpu
        .try_acquire_owned()
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let hash = tokio::task::spawn_blocking(move || {
        let _permit = permit; // giữ suất tới khi tính xong, kể cả khi client đã bỏ đi
        heavy_cpu_work(ROUNDS)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?; // việc nặng bị panic
    Ok(format!("{hash:x} sau {:.1?}\n", start.elapsed()))
}

#[tokio::main(worker_threads = 2)]
async fn main() {
    tracing_subscriber::fmt().with_env_filter("info").init();
    let app = Router::new()
        .route("/ping", get(async || "pong"))
        .route("/blocking", get(blocking))
        .route("/spawn-blocking", get(offloaded))
        .with_state(Arc::new(Semaphore::new(2)));
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    tracing::info!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app).await.unwrap();
}

// BÀI TẬP:
// 1. Chạy cargo bench, sửa slug_single_pass cho CHẬM đi rồi chạy lại: criterion báo gì?
// 2. Bỏ Semaphore, gửi 50 request /spawn-blocking cùng lúc. Mỗi request mất bao lâu? Vì sao?
// 3. Cài flamegraph (cargo install flamegraph) và tìm heavy_cpu_work trong biểu đồ.
