use sqlx::PgPool;

use crate::{
    auth::{jwt::JwtKeys, password},
    error::{AppError, AppResult},
    models::user::{LoginInput, RegisterInput, User},
    repositories::users,
};

pub async fn register(db: &PgPool, input: RegisterInput) -> AppResult<User> {
    let email = input.email.to_lowercase();
    let hash = password::hash(input.password).await?;

    users::insert(db, &email, input.name.trim(), &hash)
        .await
        .map_err(|e| match &e {
            // Dựa vào UNIQUE của DB thay vì SELECT kiểm tra trước: hai request đăng ký
            // cùng lúc có thể cùng thấy "chưa có ai", nhưng UNIQUE chỉ cho một cái qua.
            sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
                AppError::Conflict("Email đã được đăng ký")
            }
            _ => e.into(),
        })
}

/// Trả về access token. Sai email và sai mật khẩu cho CÙNG một lỗi.
pub async fn login(db: &PgPool, jwt: &JwtKeys, input: LoginInput) -> AppResult<String> {
    let user = users::find_by_email(db, &input.email.to_lowercase())
        .await?
        .ok_or(AppError::InvalidCredentials)?;

    if !password::verify(input.password, user.password_hash).await? {
        return Err(AppError::InvalidCredentials);
    }
    Ok(jwt.sign(user.id)?)
}
