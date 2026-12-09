use axum::{
    Json,
    extract::rejection::{JsonRejection, PathRejection, QueryRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

/// Mọi lỗi của API. Handler trả `AppResult<T>` và dùng `?` thoải mái.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Không tìm thấy todo có id {0}")]
    TodoNotFound(u64),

    #[error("Không tìm thấy đường dẫn")]
    RouteNotFound,

    #[error("{0}")]
    Validation(String),

    /// Lỗi khi trích xuất request (JSON sai, path sai kiểu...).
    /// Giữ nguyên status mà Axum chọn (400, 415, 422...).
    #[error("{message}")]
    InvalidRequest { status: StatusCode, message: String },
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    fn status_and_code(&self) -> (StatusCode, &'static str) {
        match self {
            Self::TodoNotFound(_) | Self::RouteNotFound => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            Self::Validation(_) => (StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION_ERROR"),
            Self::InvalidRequest { status, .. } => (*status, "INVALID_REQUEST"),
        }
    }
}

/// Format lỗi thống nhất: { "error": { "code": "...", "message": "..." } }
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = self.status_and_code();
        let body = Json(json!({
            "error": { "code": code, "message": self.to_string() }
        }));
        (status, body).into_response()
    }
}

// Chuyển rejection của các extractor có sẵn thành AppError,
// để lỗi parse request cũng trả về JSON đúng format.

impl From<JsonRejection> for AppError {
    fn from(r: JsonRejection) -> Self {
        Self::InvalidRequest {
            status: r.status(),
            message: r.body_text(),
        }
    }
}

impl From<PathRejection> for AppError {
    fn from(r: PathRejection) -> Self {
        Self::InvalidRequest {
            status: r.status(),
            message: r.body_text(),
        }
    }
}

impl From<QueryRejection> for AppError {
    fn from(r: QueryRejection) -> Self {
        Self::InvalidRequest {
            status: r.status(),
            message: r.body_text(),
        }
    }
}
