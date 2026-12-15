use crate::{
    AppState,
    auth::{UserRef, hash_password, verify_password},
    error::{AppError, AppResult},
    repositories::users,
};

const LOGIN_MAX: u32 = 10;
const LOGIN_WINDOW_SECS: u64 = 60;

pub async fn register(state: &AppState, username: &str, password: String) -> AppResult<UserRef> {
    let hash = hash_password(password).await?;
    users::insert(&state.db, username, &hash)
        .await
        .map_err(|e| match &e {
            sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
                AppError::Conflict("Tên đăng nhập đã có người dùng")
            }
            _ => e.into(),
        })
}

/// Giới hạn theo username để chặn dò mật khẩu. Đánh đổi: kẻ xấu có thể cố tình làm
/// một người không đăng nhập được, nhưng chỉ trong một phút. Thực tế nên kết hợp thêm IP.
pub async fn login(state: &AppState, username: &str, password: String) -> AppResult<String> {
    let allowed = state
        .realtime
        .allow(&format!("login:{username}"), LOGIN_MAX, LOGIN_WINDOW_SECS)
        .await;
    if !allowed {
        return Err(AppError::TooManyRequests);
    }

    let (user, hash) = users::find_credentials(&state.db, username)
        .await?
        .ok_or(AppError::InvalidCredentials)?;
    if !verify_password(password, hash).await? {
        return Err(AppError::InvalidCredentials);
    }
    Ok(state.jwt.sign(&user)?)
}
