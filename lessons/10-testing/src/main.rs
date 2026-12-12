//! Chạy server: cargo run -p lesson-10-testing
//! Phần chính của bài là test: cargo test -p lesson-10-testing
//!
//! Thử:
//!   curl localhost:3000/greet/An
//!   curl -i -X POST localhost:3000/notes -H 'content-type: application/json' -d '{"text":"Học test"}'
//!   curl localhost:3000/notes

use lesson_10_testing::{AppState, SystemClock, app};

#[tokio::main]
async fn main() {
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app(AppState::new(SystemClock)))
        .await
        .unwrap();
}
