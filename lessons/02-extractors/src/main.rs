//! Bài 02: Handler và Extractor. Xem docs/axum-docs/02-handler-extractor.md
//!
//! Chạy:  cargo run -p lesson-02-extractors
//! Thử:
//!   curl localhost:3000/users/42
//!   curl -i localhost:3000/users/abc                       → 400 (không parse được u64)
//!   curl localhost:3000/users/1/posts/2
//!   curl "localhost:3000/search?q=rust&page=2"
//!   curl "localhost:3000/search?q=rust"                    → page mặc định = 1
//!   curl -i "localhost:3000/search"                        → 400 (thiếu q)
//!   curl -X POST localhost:3000/users -H 'content-type: application/json' \
//!        -d '{"name":"An","email":"an@example.com"}'
//!   curl -i -X POST localhost:3000/users -d '{}'           → 415 (thiếu content-type)
//!   curl -i -X POST localhost:3000/users -H 'content-type: application/json' -d '{}'  → 422
//!   curl -i -X POST localhost:3000/strict/users -H 'content-type: application/json' -d '{}'
//!                                                          → lỗi dạng JSON do mình tự xử lý
//!   curl -X POST localhost:3000/login -d 'username=an&password=123'
//!   curl localhost:3000/whoami

use std::net::SocketAddr;

use axum::{
    Form, Json, Router, debug_handler,
    extract::{ConnectInfo, Path, Query, rejection::JsonRejection},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/users/{id}", get(get_user))
        .route("/users/{user_id}/posts/{post_id}", get(get_post))
        .route("/search", get(search))
        .route("/users", post(create_user))
        .route("/strict/users", post(create_user_strict))
        .route("/login", post(login))
        .route("/whoami", get(whoami));

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Đang chạy tại http://localhost:3000");

    // ConnectInfo cần dạng service đặc biệt này để biết địa chỉ client
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();
}

// ---------- Path ----------

async fn get_user(Path(id): Path<u64>) -> String {
    format!("User {id}")
}

/// Nhiều tham số: dùng struct, tên field khớp tên trong path
#[derive(Deserialize)]
struct PostPath {
    user_id: u64,
    post_id: u64,
}

async fn get_post(Path(p): Path<PostPath>) -> String {
    format!("User {} / post {}", p.user_id, p.post_id)
}

// ---------- Query ----------

#[derive(Deserialize)]
struct SearchParams {
    q: String, // bắt buộc
    #[serde(default = "default_page")]
    page: u32, // không có thì lấy mặc định
}

fn default_page() -> u32 {
    1
}

async fn search(Query(params): Query<SearchParams>) -> String {
    format!("Tìm '{}' ở trang {}", params.q, params.page)
}

// ---------- Json ----------

#[derive(Deserialize)]
struct CreateUser {
    name: String,
    email: String,
}

#[derive(Serialize)]
struct User {
    id: u64,
    name: String,
    email: String,
}

/// #[debug_handler] cho thông báo lỗi compile dễ hiểu hơn.
/// Thử đổi thứ tự: đặt Json lên trước một extractor khác và xem lỗi.
#[debug_handler]
async fn create_user(Json(input): Json<CreateUser>) -> (StatusCode, Json<User>) {
    let user = User {
        id: 1,
        name: input.name,
        email: input.email,
    };
    (StatusCode::CREATED, Json(user))
}

/// Bọc extractor trong Result để tự quyết định response khi lỗi
async fn create_user_strict(
    payload: Result<Json<CreateUser>, JsonRejection>,
) -> Result<(StatusCode, Json<User>), (StatusCode, Json<Value>)> {
    let Json(input) = payload.map_err(|rejection| {
        (
            rejection.status(),
            Json(json!({ "error": rejection.body_text() })),
        )
    })?;

    Ok((
        StatusCode::CREATED,
        Json(User {
            id: 1,
            name: input.name,
            email: input.email,
        }),
    ))
}

// ---------- Form ----------

#[derive(Deserialize)]
struct Login {
    username: String,
    #[allow(dead_code)]
    password: String,
}

async fn login(Form(form): Form<Login>) -> String {
    format!("Xin chào {}", form.username)
}

// ---------- Header + ConnectInfo ----------

async fn whoami(ConnectInfo(addr): ConnectInfo<SocketAddr>, headers: HeaderMap) -> Json<Value> {
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown");

    Json(json!({ "ip": addr.to_string(), "user_agent": user_agent }))
}

// BÀI TẬP:
// 1. Thêm field `limit` vào SearchParams, mặc định 20, tối đa 100.
// 2. Viết GET /users/{id}/avatar trả về "avatar của user {id}".
// 3. Thêm Path(id) vào create_user ở SAU Json và đọc lỗi compile.
