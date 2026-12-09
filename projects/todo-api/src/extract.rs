//! Bọc các extractor có sẵn để rejection trả về `AppError` (JSON)
//! thay vì text thuần. Xem docs/axum-docs/07-custom-extractor.md (ví dụ 3).

use axum::extract::{FromRequest, FromRequestParts};

use crate::error::AppError;

/// Giống `axum::Json` nhưng lỗi trả về dạng JSON
#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(AppError))]
pub struct AppJson<T>(pub T);

/// Giống `axum::extract::Path` nhưng lỗi trả về dạng JSON
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(AppError))]
pub struct AppPath<T>(pub T);

/// Giống `axum::extract::Query` nhưng lỗi trả về dạng JSON
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(AppError))]
pub struct AppQuery<T>(pub T);
