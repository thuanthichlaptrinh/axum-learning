//! Service auth: tài khoản và token. Chỗ duy nhất biết mật khẩu và giữ khoá ký.

pub mod token;

use std::sync::Arc;

use argon2::{Argon2, PasswordHasher, PasswordVerifier, password_hash::phc::PasswordHash};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use jsonwebtoken::jwk::JwkSet;
use serde::{Deserialize, Serialize};
use shop_common::error::{ApiError, ApiJson};
use sqlx::PgPool;
use tokio::task::spawn_blocking;
use validator::Validate;

use crate::token::{Signer, TOKEN_TTL};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub signer: Arc<Signer>,
}

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        // Đường dẫn chuẩn: thư viện JWT ở ngôn ngữ nào cũng biết tìm khoá ở đây
        .route("/.well-known/jwks.json", get(jwks))
        .with_state(state)
}

// KHÔNG derive Debug: tránh lỡ tay in mật khẩu ra log
#[derive(Deserialize, Validate)]
struct Credentials {
    #[validate(email(message = "Email không hợp lệ"), length(max = 254))]
    email: String,
    #[validate(length(min = 8, max = 128, message = "Mật khẩu dài 8 đến 128 ký tự"))]
    password: String,
}

#[derive(Serialize)]
struct Registered {
    id: i64,
}

#[derive(Serialize)]
struct Token {
    access_token: String,
    token_type: &'static str,
    expires_in: u64,
}

async fn register(
    State(state): State<AppState>,
    ApiJson(input): ApiJson<Credentials>,
) -> Result<(StatusCode, Json<Registered>), ApiError> {
    input.validate().map_err(|_| {
        ApiError::invalid("Email không hợp lệ, hoặc mật khẩu không dài 8-128 ký tự")
    })?;
    let hash = hash_password(input.password).await?;
    let id =
        sqlx::query_scalar("INSERT INTO users (email, password_hash) VALUES ($1, $2) RETURNING id")
            .bind(&input.email)
            .bind(hash)
            .fetch_one(&state.db)
            .await
            .map_err(|e| match e.as_database_error() {
                Some(db) if db.is_unique_violation() => {
                    ApiError::new(StatusCode::CONFLICT, "CONFLICT", "Email đã được đăng ký")
                }
                _ => e.into(),
            })?;
    Ok((StatusCode::CREATED, Json(Registered { id })))
}

async fn login(
    State(state): State<AppState>,
    ApiJson(input): ApiJson<Credentials>,
) -> Result<Json<Token>, ApiError> {
    let user: Option<(i64, String)> =
        sqlx::query_as("SELECT id, password_hash FROM users WHERE lower(email) = lower($1)")
            .bind(&input.email)
            .fetch_optional(&state.db)
            .await?;

    let wrong = || {
        ApiError::new(
            StatusCode::UNAUTHORIZED,
            "INVALID_CREDENTIALS",
            "Email hoặc mật khẩu không đúng",
        )
    };
    let Some((id, hash)) = user else {
        // Vẫn tốn thời gian băm như thật. Nếu trả lời ngay, kẻ xấu đo thời gian
        // là biết email nào đã có tài khoản.
        hash_password(input.password).await?;
        return Err(wrong());
    };
    if !verify_password(input.password, hash).await? {
        return Err(wrong());
    }
    Ok(Json(Token {
        access_token: state.signer.sign(id)?,
        token_type: "Bearer",
        expires_in: TOKEN_TTL.as_secs(),
    }))
}

async fn jwks(State(state): State<AppState>) -> Json<JwkSet> {
    Json(state.signer.jwks().clone())
}

// Argon2 cố tình tốn CPU nên chạy ở nhóm luồng riêng (lessons/19-performance)

async fn hash_password(password: String) -> anyhow::Result<String> {
    spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|e| anyhow::anyhow!("băm mật khẩu thất bại: {e}"))
    })
    .await?
}

async fn verify_password(password: String, hash: String) -> anyhow::Result<bool> {
    spawn_blocking(move || {
        let hash = PasswordHash::new(&hash)
            .map_err(|e| anyhow::anyhow!("hash trong database bị hỏng: {e}"))?;
        Ok(Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok())
    })
    .await?
}
