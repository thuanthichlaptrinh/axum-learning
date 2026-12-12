//! Bài 07: Tự viết extractor. Xem docs/axum-docs/07-custom-extractor.md
//!
//! Chạy:  cargo run -p lesson-07-custom-extractor
//! Thử:
//!   curl 'localhost:3000/items'                         (page=1, limit=5 mặc định)
//!   curl 'localhost:3000/items?page=2&limit=3'
//!   curl -i 'localhost:3000/items?page=abc'             (400)
//!   curl -i localhost:3000/me                           (401)
//!   curl localhost:3000/me -H 'authorization: Bearer token-an'
//!   curl -i localhost:3000/admin -H 'authorization: Bearer token-an'      (403)
//!   curl localhost:3000/admin -H 'authorization: Bearer token-admin'
//!   curl -i -X POST localhost:3000/register -H 'content-type: application/json' -d '{"email":"sai","password":"123"}'   (422)
//!   curl -i -X POST localhost:3000/register -H 'content-type: application/json' -d '{"email":"an@example.com","password":"12345678"}'

use std::{collections::HashMap, sync::Arc};

use axum::{
    Json, Router,
    extract::{FromRef, FromRequest, FromRequestParts, Query, Request},
    http::{StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::json;
use validator::Validate;

// ---------- Lỗi ----------

#[derive(Debug, thiserror::Error)]
enum AppError {
    #[error("Chưa đăng nhập")]
    Unauthorized,
    #[error("Không có quyền")]
    Forbidden,
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Validation(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
        };
        (
            status,
            Json(json!({ "error": { "message": self.to_string() } })),
        )
            .into_response()
    }
}

// ---------- State ----------

/// Danh sách token giả: token → user. Bài 09 sẽ thay bằng JWT thật.
#[derive(Clone)]
struct Tokens(Arc<HashMap<&'static str, CurrentUser>>);

#[derive(Clone, FromRef)]
struct AppState {
    tokens: Tokens,
}

// ---------- Extractor 1: Pagination (không đọc body → FromRequestParts) ----------

struct Pagination {
    page: u32,
    limit: u32,
}

impl<S: Send + Sync> FromRequestParts<S> for Pagination {
    /// Kiểu lỗi khi trích xuất thất bại. Phải implement IntoResponse.
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        #[derive(Deserialize)]
        struct Raw {
            page: Option<u32>,
            limit: Option<u32>,
        }

        // Dùng lại extractor Query có sẵn, chỉ thêm giá trị mặc định và giới hạn
        let Query(raw) = Query::<Raw>::from_request_parts(parts, state)
            .await
            .map_err(|e| AppError::BadRequest(e.body_text()))?;

        Ok(Self {
            page: raw.page.unwrap_or(1).max(1),
            limit: raw.limit.unwrap_or(5).clamp(1, 100),
        })
    }
}

// ---------- Extractor 2: CurrentUser (cần state) ----------

#[derive(Clone, Serialize)]
struct CurrentUser {
    id: u64,
    name: &'static str,
    is_admin: bool,
}

/// `Tokens: FromRef<S>` đọc là: "state S nào cũng được, miễn lấy được Tokens từ nó".
/// Nhờ vậy extractor không dính chặt vào AppState.
impl<S> FromRequestParts<S> for CurrentUser
where
    S: Send + Sync,
    Tokens: FromRef<S>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Tokens(tokens) = Tokens::from_ref(state);

        let token = parts
            .headers
            .get(header::AUTHORIZATION) // Option<&HeaderValue>
            .and_then(|v| v.to_str().ok()) // Option<&str>
            .and_then(|v| v.strip_prefix("Bearer ")) // bỏ phần "Bearer " ở đầu
            .ok_or(AppError::Unauthorized)?;

        tokens.get(token).cloned().ok_or(AppError::Unauthorized)
    }
}

// ---------- Extractor 3: AdminUser (xây trên CurrentUser) ----------

struct AdminUser(CurrentUser);

impl<S> FromRequestParts<S> for AdminUser
where
    S: Send + Sync,
    Tokens: FromRef<S>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let user = CurrentUser::from_request_parts(parts, state).await?; // chưa đăng nhập → 401
        if !user.is_admin {
            return Err(AppError::Forbidden); // đã đăng nhập nhưng thiếu quyền → 403
        }
        Ok(Self(user))
    }
}

// ---------- Extractor 4: ValidatedJson (đọc body → FromRequest) ----------

struct ValidatedJson<T>(T);

impl<T, S> FromRequest<S> for ValidatedJson<T>
where
    T: DeserializeOwned + Validate, // parse được từ JSON và biết tự kiểm tra
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<T>::from_request(req, state)
            .await
            .map_err(|e| AppError::BadRequest(e.body_text()))?;
        value
            .validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;
        Ok(Self(value))
    }
}

#[derive(Deserialize, Validate)]
struct Register {
    #[validate(email(message = "Email không hợp lệ"))]
    email: String,
    #[validate(length(min = 8, message = "Mật khẩu tối thiểu 8 ký tự"))]
    password: String,
}

// ---------- Handler: gọn vì logic đã nằm trong extractor ----------

async fn list_items(p: Pagination) -> Json<serde_json::Value> {
    let start = (u64::from(p.page) - 1) * u64::from(p.limit);
    let items: Vec<String> = (1..=u64::from(p.limit))
        .map(|i| format!("Item {}", start + i))
        .collect();
    Json(json!({ "page": p.page, "limit": p.limit, "items": items }))
}

async fn me(user: CurrentUser) -> Json<CurrentUser> {
    Json(user)
}

async fn admin(AdminUser(user): AdminUser) -> String {
    format!("Chào admin {}", user.name)
}

async fn register(ValidatedJson(input): ValidatedJson<Register>) -> (StatusCode, String) {
    // Tới được đây thì input chắc chắn hợp lệ
    (
        StatusCode::CREATED,
        format!(
            "Đã đăng ký {} (mật khẩu {} ký tự)",
            input.email,
            input.password.chars().count()
        ),
    )
}

#[tokio::main]
async fn main() {
    let tokens = HashMap::from([
        (
            "token-an",
            CurrentUser {
                id: 1,
                name: "An",
                is_admin: false,
            },
        ),
        (
            "token-admin",
            CurrentUser {
                id: 2,
                name: "Sếp",
                is_admin: true,
            },
        ),
    ]);

    let app = Router::new()
        .route("/items", get(list_items))
        .route("/me", get(me))
        .route("/admin", get(admin))
        .route("/register", post(register))
        .with_state(AppState {
            tokens: Tokens(Arc::new(tokens)),
        });

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app).await.unwrap();
}

// BÀI TẬP:
// 1. Viết extractor `UserAgent(String)`, trả "unknown" nếu thiếu header (không bao giờ lỗi).
// 2. Thêm `#[validate(length(...))]` cho một field `name` mới trong Register.
// 3. Cho handler `me` nhận `Option<CurrentUser>`, đọc lỗi compile,
//    rồi tìm hiểu trait `OptionalFromRequestParts`.
