//! Bài 05: Xử lý lỗi. Xem docs/axum-docs/05-xu-ly-loi.md
//!
//! Chạy:  cargo run -p lesson-05-errors
//! Thử:
//!   curl -i localhost:3000/users/1          (200)
//!   curl -i localhost:3000/users/99         (404, lỗi dạng JSON)
//!   curl -i -X POST localhost:3000/users -H 'content-type: application/json' -d '{"name":"Chi"}'    (201)
//!   curl -i -X POST localhost:3000/users -H 'content-type: application/json' -d '{"name":" "}'      (422)
//!   curl -i -X POST localhost:3000/users -H 'content-type: application/json' -d '{"name":"An"}'     (409, trùng tên)
//!   curl -i localhost:3000/report           (500: client chỉ thấy "Lỗi hệ thống", chi tiết nằm trong log)
//!   curl -i localhost:3000/panic            (500 nhờ CatchPanicLayer, server vẫn sống)

use std::sync::{Arc, RwLock};

use anyhow::Context; // thêm hàm .context(...) cho Result
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tower_http::catch_panic::CatchPanicLayer;

// ---------- 1. Kiểu lỗi chung của cả app ----------

/// `thiserror` sinh sẵn `Display` từ `#[error("...")]`
/// và sinh `From` từ `#[from]` (nhờ đó toán tử `?` tự chuyển kiểu lỗi).
#[derive(Debug, thiserror::Error)]
enum AppError {
    #[error("Không tìm thấy user {0}")]
    UserNotFound(u64),

    #[error("{0}")]
    Validation(String),

    #[error("{0}")]
    Conflict(String),

    /// Gom mọi lỗi "không ngờ tới": file, mạng, DB...
    /// Client không làm gì được với những lỗi này nên đều trả 500.
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

type AppResult<T> = Result<T, AppError>;

// ---------- 2. Dạy Axum cách biến AppError thành response ----------

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            Self::UserNotFound(_) => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            Self::Validation(_) => (StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION_ERROR"),
            Self::Conflict(_) => (StatusCode::CONFLICT, "CONFLICT"),
            Self::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR"),
        };

        let message = match &self {
            Self::Internal(err) => {
                // Chi tiết chỉ ghi vào log. {err:?} in cả chuỗi nguyên nhân (Caused by).
                tracing::error!("lỗi nội bộ: {err:?}");
                // KHÔNG trả err ra client: có thể lộ đường dẫn file, câu SQL...
                "Lỗi hệ thống".to_string()
            }
            _ => self.to_string(),
        };

        let body = Json(json!({ "error": { "code": code, "message": message } }));
        (status, body).into_response()
    }
}

// ---------- 3. Handler: chỉ cần `?` và `Err(...)` ----------

#[derive(Clone, Serialize)]
struct User {
    id: u64,
    name: String,
}

#[derive(Deserialize)]
struct CreateUser {
    name: String,
}

type Users = Arc<RwLock<Vec<User>>>;

async fn get_user(State(users): State<Users>, Path(id): Path<u64>) -> AppResult<Json<User>> {
    let users = users.read().unwrap();
    let user = users
        .iter()
        .find(|u| u.id == id)
        .cloned()
        // Option → Result: None thành Err(UserNotFound), rồi `?` trả về ngay
        .ok_or(AppError::UserNotFound(id))?;
    Ok(Json(user))
}

async fn create_user(
    State(users): State<Users>,
    Json(input): Json<CreateUser>,
) -> AppResult<(StatusCode, Json<User>)> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::Validation("name không được để trống".into()));
    }

    let mut users = users.write().unwrap();
    if users.iter().any(|u| u.name == name) {
        return Err(AppError::Conflict(format!("Tên {name} đã tồn tại")));
    }

    let user = User {
        id: users.len() as u64 + 1,
        name: name.to_string(),
    };
    users.push(user.clone());
    Ok((StatusCode::CREATED, Json(user)))
}

/// Lỗi không cần phân loại: dùng `anyhow`, kèm `.context()` để log dễ hiểu.
fn read_report() -> anyhow::Result<String> {
    let path = "/khong-ton-tai/report.txt";
    std::fs::read_to_string(path).with_context(|| format!("không đọc được báo cáo tại {path}"))
}

async fn report() -> AppResult<String> {
    // anyhow::Error → AppError::Internal nhờ #[from]
    Ok(read_report()?)
}

/// Panic là lỗi của LẬP TRÌNH VIÊN (bug), đừng dùng để báo lỗi nghiệp vụ.
async fn panic_handler() -> &'static str {
    let numbers: Vec<i32> = vec![];
    let first = numbers.first().expect("danh sách rỗng");
    println!("{first}");
    "không bao giờ tới đây"
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let users: Users = Arc::new(RwLock::new(vec![
        User {
            id: 1,
            name: "An".into(),
        },
        User {
            id: 2,
            name: "Bình".into(),
        },
    ]));

    let app = Router::new()
        .route("/users", post(create_user))
        .route("/users/{id}", get(get_user))
        .route("/report", get(report))
        .route("/panic", get(panic_handler))
        // Không có layer này thì panic làm đứt kết nối, client không nhận được gì
        .layer(CatchPanicLayer::new())
        .with_state(users);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app).await.unwrap();
}

// BÀI TẬP:
// 1. Thêm biến thể `Forbidden` (403) và trả nó khi xoá user có id = 1 (DELETE /users/{id}).
// 2. Gọi POST /users với JSON sai cú pháp. Lỗi trả về là text, không phải JSON.
//    Sửa cho đúng format bằng cách làm giống `AppJson` trong projects/todo-api/src/extract.rs.
// 3. Xoá `#[from]` ở Internal và đọc lỗi compile tại dấu `?` trong `report`.
