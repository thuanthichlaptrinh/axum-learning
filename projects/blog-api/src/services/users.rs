use sqlx::PgPool;

use crate::{
    error::{AppError, AppResult},
    models::user::{UpdateMe, User},
    repositories::users,
};

pub async fn get(db: &PgPool, id: i64) -> AppResult<User> {
    users::find_by_id(db, id)
        .await?
        .ok_or(AppError::NotFound("người dùng"))
}

/// Token còn hạn nhưng tài khoản đã bị xoá → coi như chưa đăng nhập
pub async fn me(db: &PgPool, user_id: i64) -> AppResult<User> {
    users::find_by_id(db, user_id)
        .await?
        .ok_or(AppError::Unauthorized)
}

pub async fn update_me(db: &PgPool, user_id: i64, input: UpdateMe) -> AppResult<User> {
    users::update_name(db, user_id, input.name.trim())
        .await?
        .ok_or(AppError::Unauthorized)
}
