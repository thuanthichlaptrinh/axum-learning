use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use validator::Validate;

use super::{Author, not_blank};

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Comment {
    pub id: i64,
    pub body: String,
    #[sqlx(flatten)]
    pub author: Author,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct CreateComment {
    #[validate(
        custom(function = not_blank),
        length(max = 2_000, message = "Bình luận tối đa 2000 ký tự")
    )]
    #[schema(example = "Bài hay quá!")]
    pub body: String,
}
