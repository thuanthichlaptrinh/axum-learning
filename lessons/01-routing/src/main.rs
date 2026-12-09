//! Bài 01: Routing. Xem docs/axum-docs/01-routing.md
//!
//! Chạy:  cargo run -p lesson-01-routing
//! Thử:
//!   curl localhost:3000/api/users
//!   curl -X POST localhost:3000/api/users
//!   curl localhost:3000/api/users/42
//!   curl -X DELETE localhost:3000/api/users/42
//!   curl -X PUT localhost:3000/api/users/42      → 405 (chưa khai báo PUT)
//!   curl localhost:3000/api/posts
//!   curl localhost:3000/files/a/b/c.txt           → wildcard
//!   curl localhost:3000/static/hello.txt          → file tĩnh
//!   curl -i localhost:3000/khong-ton-tai          → fallback 404

use axum::{
    Router,
    extract::Path,
    http::StatusCode,
    response::IntoResponse,
    routing::get,
};
use tower_http::services::ServeDir;

#[tokio::main]
async fn main() {
    // Đường dẫn tuyệt đối tới thư mục public/ của crate này,
    // để chạy từ thư mục nào cũng tìm được file.
    let public_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/public");

    let app = Router::new()
        .route("/", get(root))
        // nest: gắn router con dưới một tiền tố
        .nest("/api/users", user_routes())
        .nest("/api/posts", post_routes())
        // wildcard: bắt mọi thứ phía sau /files/
        .route("/files/{*path}", get(file))
        // gắn một Service của Tower (không phải handler)
        .nest_service("/static", ServeDir::new(public_dir))
        // route không khớp → fallback
        .fallback(not_found);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app).await.unwrap();
}

/// Mỗi nhóm route nằm trong một hàm riêng (thực tế: mỗi file một nhóm).
fn user_routes() -> Router {
    Router::new()
        // nhiều method trên cùng path: nối chuỗi, KHÔNG gọi .route() hai lần
        .route("/", get(list_users).post(create_user))
        .route("/{id}", get(get_user).delete(delete_user))
}

fn post_routes() -> Router {
    Router::new().route("/", get(list_posts))
}

async fn root() -> &'static str {
    "Bài 01: Routing"
}

async fn list_users() -> &'static str {
    "Danh sách user"
}

async fn create_user() -> (StatusCode, &'static str) {
    (StatusCode::CREATED, "Đã tạo user")
}

async fn get_user(Path(id): Path<u64>) -> String {
    format!("User {id}")
}

async fn delete_user(Path(id): Path<u64>) -> String {
    format!("Đã xoá user {id}")
}

async fn list_posts() -> &'static str {
    "Danh sách bài viết"
}

async fn file(Path(path): Path<String>) -> String {
    format!("Bạn yêu cầu file: {path}")
}

async fn not_found() -> impl IntoResponse {
    (StatusCode::NOT_FOUND, "Không tìm thấy trang")
}

// BÀI TẬP:
// 1. Gom /api/users và /api/posts vào một router /api/v1.
// 2. Đổi fallback thành JSON {"error": "not found"} (cần serde_json).
// 3. Thử gọi .route("/", ...) hai lần trong user_routes() và xem panic.
