//! Bài 00: Hello World. Xem docs/axum-docs/00-gioi-thieu.md
//!
//! Chạy:  cargo run -p lesson-00-hello
//! Thử:   curl localhost:3000
//!        curl localhost:3000/health

use axum::{Router, routing::get};

#[tokio::main]
async fn main() {
    // 1. Khai báo route: path → handler
    let app = Router::new()
        .route("/", get(hello))
        .route("/health", get(health));

    // 2. Mở cổng TCP
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Đang chạy tại http://localhost:3000");

    // 3. Chạy server
    axum::serve(listener, app).await.unwrap();
}

async fn hello() -> &'static str {
    "Xin chào Axum!"
}

async fn health() -> &'static str {
    "OK"
}

// BÀI TẬP: đọc cổng từ biến môi trường PORT (mặc định 3000).
// Gợi ý: std::env::var("PORT")
