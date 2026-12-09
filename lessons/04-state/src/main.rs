//! Bài 04: State. Xem docs/axum-docs/04-state.md
//!
//! Chạy:  cargo run -p lesson-04-state
//! Thử:
//!   curl localhost:3000/            (gọi nhiều lần, số lượt tăng dần)
//!   curl localhost:3000/config
//!   curl -X POST localhost:3000/notes -d 'Học Axum'
//!   curl -X POST localhost:3000/notes -d 'Học Tokio'
//!   curl localhost:3000/notes

use std::sync::{
    Arc, RwLock,
    atomic::{AtomicU64, Ordering},
};

use axum::{
    Router,
    extract::{FromRef, State},
    http::StatusCode,
    routing::get,
};

struct Config {
    app_name: String,
    version: &'static str,
}

type Notes = Arc<RwLock<Vec<String>>>;

/// State phải Clone. Mọi field đều bọc Arc nên clone chỉ tăng bộ đếm tham chiếu.
/// #[derive(FromRef)] cho phép handler lấy riêng từng field làm State.
#[derive(Clone, FromRef)]
struct AppState {
    config: Arc<Config>,
    visits: Arc<AtomicU64>,
    notes: Notes,
}

#[tokio::main]
async fn main() {
    let state = AppState {
        config: Arc::new(Config {
            app_name: "Lesson 04".into(),
            version: "0.1.0",
        }),
        visits: Arc::new(AtomicU64::new(0)),
        notes: Arc::new(RwLock::new(Vec::new())),
    };

    let app = Router::new()
        .route("/", get(index))
        .route("/config", get(show_config))
        .nest("/notes", note_routes())
        // with_state gọi một lần, ở router ngoài cùng
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app).await.unwrap();
}

/// Router<AppState> nghĩa là: router này CẦN state kiểu AppState, sẽ được cấp sau.
fn note_routes() -> Router<AppState> {
    Router::new().route("/", get(list_notes).post(add_note))
}

/// Lấy toàn bộ state
async fn index(State(state): State<AppState>) -> String {
    // AtomicU64: tăng bộ đếm an toàn giữa nhiều thread, không cần Mutex
    let count = state.visits.fetch_add(1, Ordering::Relaxed) + 1;
    format!("{}: lượt truy cập thứ {count}", state.config.app_name)
}

/// Chỉ lấy phần config nhờ FromRef
async fn show_config(State(config): State<Arc<Config>>) -> String {
    format!("{} v{}", config.app_name, config.version)
}

async fn list_notes(State(notes): State<Notes>) -> String {
    // Khoá đọc, giữ trong thời gian ngắn nhất có thể
    let notes = notes.read().unwrap();
    if notes.is_empty() {
        return "Chưa có ghi chú".into();
    }
    notes
        .iter()
        .enumerate()
        .map(|(i, n)| format!("{}. {n}", i + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Extractor đọc body (String) phải đứng cuối
async fn add_note(State(notes): State<Notes>, body: String) -> StatusCode {
    notes.write().unwrap().push(body);
    StatusCode::CREATED
}

// BÀI TẬP:
// 1. Thêm DELETE /notes xoá toàn bộ ghi chú.
// 2. Thêm vào handler một `tokio::time::sleep(...).await` trong lúc đang giữ
//    notes.write() và đọc lỗi compile. Sau đó sửa bằng cách thả khoá trước khi await.
// 3. Chuyển Notes sang lưu struct Note { id, text } và thêm GET /notes/{id}.
