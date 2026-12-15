//! Lỗi chung của cả app, cùng cách làm với projects/blog-api.

use axum::{
    Json,
    extract::{
        multipart::{MultipartError, MultipartRejection},
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;
use validator::ValidationErrors;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Không tìm thấy {0}")]
    NotFound(&'static str),
    #[error("Chưa đăng nhập, hoặc token/vé không hợp lệ")]
    Unauthorized,
    #[error("Tên đăng nhập hoặc mật khẩu không đúng")]
    InvalidCredentials,
    #[error("Bạn không ở trong phòng này")]
    NotAMember,
    #[error("{0}")]
    Conflict(&'static str),
    #[error("{0}")]
    Invalid(String),
    #[error("File phải là ảnh PNG, JPEG, GIF hoặc WebP")]
    UnsupportedImage,
    #[error("Bạn thao tác quá nhanh, chờ một chút rồi thử lại")]
    TooManyRequests,
    /// Extractor không đọc được request, giữ nguyên status mà Axum chọn
    #[error("{message}")]
    InvalidRequest { status: StatusCode, message: String },
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Redis(#[from] redis::RedisError),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

pub type AppResult<T> = Result<T, AppError>;

#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Serialize, ToSchema)]
pub struct ErrorDetail {
    #[schema(value_type = String, example = "NOT_A_MEMBER")]
    pub code: &'static str,
    pub message: String,
}

impl AppError {
    pub fn status_and_code(&self) -> (StatusCode, &'static str) {
        match self {
            Self::NotFound(_) => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED"),
            Self::InvalidCredentials => (StatusCode::UNAUTHORIZED, "INVALID_CREDENTIALS"),
            Self::NotAMember => (StatusCode::FORBIDDEN, "NOT_A_MEMBER"),
            Self::Conflict(_) => (StatusCode::CONFLICT, "CONFLICT"),
            Self::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION_ERROR"),
            Self::UnsupportedImage => (StatusCode::UNSUPPORTED_MEDIA_TYPE, "UNSUPPORTED_IMAGE"),
            Self::TooManyRequests => (StatusCode::TOO_MANY_REQUESTS, "TOO_MANY_REQUESTS"),
            Self::InvalidRequest { status, .. } => (*status, "INVALID_REQUEST"),
            // Redis mất kết nối là sự cố tạm thời → 503 để client biết nên thử lại
            Self::Redis(_) => (StatusCode::SERVICE_UNAVAILABLE, "UNAVAILABLE"),
            Self::Database(_) | Self::Internal(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR")
            }
        }
    }

    /// Phần trả cho client. Dùng chung cho cả response HTTP lẫn tin lỗi qua WebSocket.
    pub fn detail(&self) -> ErrorDetail {
        let (status, code) = self.status_and_code();
        let message = if status.is_server_error() {
            tracing::error!(error = ?self, "lỗi nội bộ"); // chi tiết chỉ nằm trong log
            "Lỗi hệ thống".to_string()
        } else {
            self.to_string()
        };
        ErrorDetail { code, message }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, _) = self.status_and_code();
        (
            status,
            Json(ErrorBody {
                error: self.detail(),
            }),
        )
            .into_response()
    }
}

impl From<ValidationErrors> for AppError {
    fn from(errors: ValidationErrors) -> Self {
        let messages: Vec<String> = errors
            .field_errors()
            .into_values()
            .flatten()
            .map(|e| e.message.as_ref().unwrap_or(&e.code).to_string())
            .collect();
        Self::Invalid(messages.join("; "))
    }
}

macro_rules! from_rejection {
    ($($rejection:ty),+) => {$(
        impl From<$rejection> for AppError {
            fn from(r: $rejection) -> Self {
                Self::InvalidRequest { status: r.status(), message: r.body_text() }
            }
        }
    )+};
}
from_rejection!(
    JsonRejection,
    PathRejection,
    QueryRejection,
    MultipartRejection,
    MultipartError
);
