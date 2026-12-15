//! Mật khẩu (Argon2), JWT và extractor CurrentUser. Giải thích chi tiết ở projects/blog-api.

use anyhow::{Context, anyhow};
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use axum::{
    extract::{FromRef, FromRequestParts},
    http::{header, request::Parts},
};
use chrono::{Duration, Utc};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use tokio::task::spawn_blocking;
use utoipa::ToSchema;

use crate::error::AppError;

pub async fn hash_password(password: String) -> anyhow::Result<String> {
    spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|e| anyhow!("hash mật khẩu thất bại: {e}"))
    })
    .await?
}

pub async fn verify_password(password: String, hash: String) -> anyhow::Result<bool> {
    spawn_blocking(move || {
        let parsed =
            PasswordHash::new(&hash).map_err(|e| anyhow!("hash trong DB không hợp lệ: {e}"))?;
        Ok(Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok())
    })
    .await?
}

/// Danh tính gọn nhẹ, đi kèm trong token, tin nhắn và sự kiện
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct UserRef {
    pub id: i64,
    pub username: String,
}

#[derive(Serialize, Deserialize)]
struct Claims {
    sub: String,
    /// Username không đổi được, nên để trong token cho đỡ phải hỏi DB mỗi request
    username: String,
    exp: i64,
}

#[derive(Clone)]
pub struct JwtKeys {
    encoding: EncodingKey,
    decoding: DecodingKey,
}

impl JwtKeys {
    pub fn new(secret: &str) -> anyhow::Result<Self> {
        Ok(Self {
            encoding: EncodingKey::from_secret(secret.as_bytes())?,
            decoding: DecodingKey::from_secret(secret.as_bytes())?,
        })
    }

    pub fn sign(&self, user: &UserRef) -> anyhow::Result<String> {
        let claims = Claims {
            sub: user.id.to_string(),
            username: user.username.clone(),
            exp: (Utc::now() + Duration::hours(1)).timestamp(),
        };
        encode(&Header::default(), &claims, &self.encoding).context("không tạo được JWT")
    }

    pub fn verify(&self, token: &str) -> Result<UserRef, AppError> {
        let claims = decode::<Claims>(token, &self.decoding, &Validation::default())
            .map_err(|_| AppError::Unauthorized)?
            .claims;
        Ok(UserRef {
            id: claims.sub.parse().map_err(|_| AppError::Unauthorized)?,
            username: claims.username,
        })
    }
}

/// User đang đăng nhập, lấy từ `Authorization: Bearer <token>`
pub struct CurrentUser(pub UserRef);

impl<S> FromRequestParts<S> for CurrentUser
where
    S: Send + Sync,
    JwtKeys: FromRef<S>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(AppError::Unauthorized)?;
        JwtKeys::from_ref(state).verify(token).map(Self)
    }
}
