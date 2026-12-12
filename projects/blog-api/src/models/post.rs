use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};
use validator::Validate;

use super::{Author, not_blank};

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Post {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub body: String,
    /// flatten: gom các cột author_id, author_name vào struct con
    #[sqlx(flatten)]
    pub author: Author,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct CreatePost {
    #[validate(
        custom(function = not_blank),
        length(max = 200, message = "Tiêu đề tối đa 200 ký tự")
    )]
    #[schema(example = "Học Axum từ đầu")]
    pub title: String,

    #[validate(
        custom(function = not_blank),
        length(max = 50_000, message = "Nội dung tối đa 50000 ký tự")
    )]
    #[schema(example = "Bài đầu tiên...")]
    pub body: String,
}

/// Field nào có thì mới cập nhật. Validator bỏ qua field là None.
#[derive(Deserialize, Validate, ToSchema)]
pub struct UpdatePost {
    #[validate(
        custom(function = not_blank),
        length(max = 200, message = "Tiêu đề tối đa 200 ký tự")
    )]
    pub title: Option<String>,

    #[validate(
        custom(function = not_blank),
        length(max = 50_000, message = "Nội dung tối đa 50000 ký tự")
    )]
    pub body: Option<String>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PostFilter {
    /// Chỉ lấy bài của tác giả này
    pub author_id: Option<i64>,
}
