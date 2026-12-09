//! Bài 03: Response. Xem docs/axum-docs/03-response.md
//!
//! Chạy:  cargo run -p lesson-03-responses
//! Thử (dùng -i để xem status và header):
//!   curl -i localhost:3000/text
//!   curl -i localhost:3000/html
//!   curl -i localhost:3000/json
//!   curl -i localhost:3000/no-content
//!   curl -i localhost:3000/redirect
//!   curl -i -X POST localhost:3000/users
//!   curl -i localhost:3000/headers
//!   curl -i localhost:3000/users/5
//!   curl -i localhost:3000/users/500       → 404
//!   curl -i localhost:3000/api/ok
//!   curl -i localhost:3000/api/fail

use axum::{
    Json, Router,
    extract::Path,
    http::{StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use serde::Serialize;
use serde_json::{Value, json};

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/text", get(text))
        .route("/html", get(html))
        .route("/json", get(json_value))
        .route("/no-content", get(no_content))
        .route("/redirect", get(redirect))
        .route("/users", post(created))
        .route("/headers", get(with_headers))
        .route("/users/{id}", get(maybe_user))
        .route("/api/ok", get(api_ok))
        .route("/api/fail", get(api_fail));

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app).await.unwrap();
}

#[derive(Serialize)]
struct User {
    id: u32,
    name: String,
}

// ---------- Các kiểu có sẵn ----------

async fn text() -> &'static str {
    "text/plain"
}

async fn html() -> Html<&'static str> {
    Html("<h1>Xin chào</h1>")
}

async fn json_value() -> Json<Value> {
    Json(json!({ "ok": true, "items": [1, 2, 3] }))
}

async fn no_content() -> StatusCode {
    StatusCode::NO_CONTENT
}

async fn redirect() -> Redirect {
    Redirect::to("/text")
}

// ---------- Tuple: status → header → body ----------

async fn created() -> impl IntoResponse {
    let user = User {
        id: 1,
        name: "An".into(),
    };
    let location = format!("/users/{}", user.id);
    (
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(user),
    )
}

async fn with_headers() -> impl IntoResponse {
    (
        [
            (header::CACHE_CONTROL, "no-cache"),
            (header::HeaderName::from_static("x-lesson"), "03"),
        ],
        "body kèm header tuỳ chỉnh",
    )
}

// ---------- Các nhánh trả kiểu khác nhau → .into_response() ----------

async fn maybe_user(Path(id): Path<u32>) -> Response {
    if id > 100 {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "không tìm thấy" })),
        )
            .into_response();
    }
    Json(User {
        id,
        name: format!("User {id}"),
    })
    .into_response()
}

// ---------- Tự implement IntoResponse ----------

/// Format response chung cho toàn API
#[derive(Serialize)]
struct ApiResponse<T> {
    success: bool,
    message: Option<String>,
    data: Option<T>,
}

impl<T: Serialize> IntoResponse for ApiResponse<T> {
    fn into_response(self) -> Response {
        let status = if self.success {
            StatusCode::OK
        } else {
            StatusCode::BAD_REQUEST
        };
        (status, Json(self)).into_response()
    }
}

async fn api_ok() -> ApiResponse<User> {
    ApiResponse {
        success: true,
        message: None,
        data: Some(User {
            id: 7,
            name: "Bình".into(),
        }),
    }
}

async fn api_fail() -> ApiResponse<()> {
    ApiResponse {
        success: false,
        message: Some("Có lỗi xảy ra".into()),
        data: None,
    }
}

// BÀI TẬP:
// 1. Thêm constructor ApiResponse::ok(data) và ApiResponse::err(msg).
// 2. Cho ApiResponse tự chọn status code (thêm field `status` có #[serde(skip)]).
// 3. Viết GET /download trả một file text với header Content-Disposition: attachment.
