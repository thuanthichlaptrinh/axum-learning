//! Lỗi chung của cả app. Mọi tầng đều trả `AppResult<T>` và dùng `?`.

use std::collections::BTreeMap;

use axum::{
    Json,
    extract::rejection::{JsonRejection, PathRejection, QueryRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;
use validator::ValidationErrors;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Tham số là tên thứ không tìm thấy: "bài viết", "bình luận"...
    #[error("Không tìm thấy {0}")]
    NotFound(&'static str),

    #[error("Chưa đăng nhập hoặc token không hợp lệ")]
    Unauthorized,

    #[error("Email hoặc mật khẩu không đúng")]
    InvalidCredentials,

    #[error("Bạn không có quyền thực hiện thao tác này")]
    Forbidden,

    #[error("{0}")]
    Conflict(&'static str),

    #[error("Dữ liệu không hợp lệ")]
    Validation(#[from] ValidationErrors),

    /// Extractor không đọc được request (JSON sai cú pháp, id không phải số...).
    /// Giữ nguyên status mà Axum chọn: 400, 413, 415, 422.
    #[error("{message}")]
    InvalidRequest { status: StatusCode, message: String },

    #[error(transparent)]
    Database(#[from] sqlx::Error),

    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

pub type AppResult<T> = Result<T, AppError>;

/// Format lỗi thống nhất trả về cho client
#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Serialize, ToSchema)]
pub struct ErrorDetail {
    /// Mã cố định để frontend so sánh, ví dụ `NOT_FOUND`
    #[schema(value_type = String, example = "VALIDATION_ERROR")]
    pub code: &'static str,
    /// Thông báo cho người đọc
    #[schema(example = "Dữ liệu không hợp lệ")]
    pub message: String,
    /// Lỗi theo từng field, chỉ có khi code là `VALIDATION_ERROR`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<BTreeMap<String, Vec<String>>>,
}

impl AppError {
    fn status_and_code(&self) -> (StatusCode, &'static str) {
        match self {
            Self::NotFound(_) => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED"),
            Self::InvalidCredentials => (StatusCode::UNAUTHORIZED, "INVALID_CREDENTIALS"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "FORBIDDEN"),
            Self::Conflict(_) => (StatusCode::CONFLICT, "CONFLICT"),
            Self::Validation(_) => (StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION_ERROR"),
            Self::InvalidRequest { status, .. } => (*status, "INVALID_REQUEST"),
            Self::Database(_) | Self::Internal(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR")
            }
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = self.status_and_code();

        let message = if status.is_server_error() {
            // Chi tiết ghi vào log, client chỉ nhận thông báo chung
            tracing::error!(error = ?self, "lỗi nội bộ");
            "Lỗi hệ thống".to_string()
        } else {
            self.to_string()
        };

        let fields = match &self {
            Self::Validation(errors) => Some(messages_by_field(errors)),
            _ => None,
        };

        let body = ErrorBody {
            error: ErrorDetail {
                code,
                message,
                fields,
            },
        };
        (status, Json(body)).into_response()
    }
}

/// { "email": ["Email không hợp lệ"], "password": ["..."] }
fn messages_by_field(errors: &ValidationErrors) -> BTreeMap<String, Vec<String>> {
    errors
        .field_errors()
        .into_iter()
        .map(|(field, errors)| {
            let messages = errors
                .iter()
                .map(|e| e.message.as_ref().unwrap_or(&e.code).to_string())
                .collect();
            (field.to_string(), messages)
        })
        .collect()
}

// Ba rejection có cùng hai hàm status() và body_text() nên dùng macro cho đỡ lặp
macro_rules! from_rejection {
    ($($rejection:ty),+) => {$(
        impl From<$rejection> for AppError {
            fn from(r: $rejection) -> Self {
                Self::InvalidRequest { status: r.status(), message: r.body_text() }
            }
        }
    )+};
}
from_rejection!(JsonRejection, PathRejection, QueryRejection);
