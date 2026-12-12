//! Struct dữ liệu: dòng trong DB, body request, body response.

pub mod comment;
pub mod post;
pub mod user;

use serde::Serialize;
use sqlx::FromRow;
use utoipa::ToSchema;
use validator::ValidationError;

use crate::extract::Pagination;

/// Tác giả, nhúng trong bài viết và bình luận.
/// `rename` vì câu SQL đặt tên cột là author_id, author_name.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Author {
    #[sqlx(rename = "author_id")]
    pub id: i64,
    #[sqlx(rename = "author_name")]
    pub name: String,
}

/// Một trang dữ liệu
#[derive(Debug, Serialize, ToSchema)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub page: u32,
    pub limit: u32,
    /// Tổng số phần tử của mọi trang
    pub total: i64,
}

impl<T> Page<T> {
    pub fn new(items: Vec<T>, total: i64, pagination: Pagination) -> Self {
        Self {
            items,
            page: pagination.page,
            limit: pagination.limit,
            total,
        }
    }
}

/// Dùng với `#[validate(custom(...))]`: chặn chuỗi chỉ toàn khoảng trắng,
/// trường hợp mà `length(min = 1)` để lọt.
fn not_blank(value: &str) -> Result<(), ValidationError> {
    if value.trim().is_empty() {
        return Err(ValidationError::new("blank").with_message("Không được để trống".into()));
    }
    Ok(())
}
