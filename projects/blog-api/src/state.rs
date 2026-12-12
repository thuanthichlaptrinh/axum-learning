use axum::extract::FromRef;
use sqlx::PgPool;

use crate::auth::jwt::JwtKeys;

/// FromRef cho phép handler lấy riêng `State<PgPool>` hoặc `State<JwtKeys>`
#[derive(Clone, FromRef)]
pub struct AppState {
    pub db: PgPool,
    pub jwt: JwtKeys,
}
