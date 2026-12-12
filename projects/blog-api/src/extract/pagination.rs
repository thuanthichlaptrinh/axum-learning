use axum::{extract::FromRequestParts, http::request::Parts};
use serde::Deserialize;

use super::AppQuery;
use crate::error::AppError;

const DEFAULT_LIMIT: u32 = 10;
const MAX_LIMIT: u32 = 100;

/// `?page=2&limit=10`, có giá trị mặc định và giới hạn trên
#[derive(Debug, Clone, Copy)]
pub struct Pagination {
    pub page: u32,
    pub limit: u32,
}

impl Pagination {
    /// Số dòng cần bỏ qua. Dùng i64 vì Postgres nhận BIGINT, và để phép nhân không tràn.
    pub fn offset(&self) -> i64 {
        (i64::from(self.page) - 1) * i64::from(self.limit)
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Pagination {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        #[derive(Deserialize)]
        struct Raw {
            page: Option<u32>,
            limit: Option<u32>,
        }

        let AppQuery(raw) = AppQuery::<Raw>::from_request_parts(parts, state).await?;
        Ok(Self {
            page: raw.page.unwrap_or(1).max(1),
            limit: raw.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT),
        })
    }
}
