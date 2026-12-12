//! Extractor tự viết. Xem docs/axum-docs/07-custom-extractor.md

mod current_user;
mod json;
mod pagination;

use axum::extract::FromRequestParts;

pub use current_user::CurrentUser;
pub use json::ValidatedJson;
pub use pagination::Pagination;

use crate::error::AppError;

/// Giống `Path` của Axum nhưng lỗi trả về dạng JSON
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(AppError))]
pub struct AppPath<T>(pub T);

/// Giống `Query` của Axum nhưng lỗi trả về dạng JSON
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(AppError))]
pub struct AppQuery<T>(pub T);
