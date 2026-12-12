//! Tạo và kiểm tra JWT. Xem docs/axum-docs/09-auth-jwt.md

use anyhow::Context;
use chrono::{Duration, Utc};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Serialize, Deserialize)]
struct Claims {
    /// Id của user. Chuẩn JWT quy định `sub` là chuỗi.
    sub: String,
    iat: i64,
    /// Thời điểm hết hạn, `decode` tự kiểm tra
    exp: i64,
}

#[derive(Clone)]
pub struct JwtKeys {
    encoding: EncodingKey,
    decoding: DecodingKey,
    ttl: Duration,
}

impl JwtKeys {
    pub fn new(secret: &str, ttl: Duration) -> anyhow::Result<Self> {
        Ok(Self {
            encoding: EncodingKey::from_secret(secret.as_bytes())?,
            decoding: DecodingKey::from_secret(secret.as_bytes())?,
            ttl,
        })
    }

    pub fn sign(&self, user_id: i64) -> anyhow::Result<String> {
        let now = Utc::now();
        let claims = Claims {
            sub: user_id.to_string(),
            iat: now.timestamp(),
            exp: (now + self.ttl).timestamp(),
        };
        encode(&Header::default(), &claims, &self.encoding).context("không tạo được JWT")
    }

    /// Trả về id của user. Sai chữ ký, hết hạn, sai định dạng... đều là `Unauthorized`.
    pub fn verify(&self, token: &str) -> Result<i64, AppError> {
        decode::<Claims>(token, &self.decoding, &Validation::default())
            .ok()
            .and_then(|data| data.claims.sub.parse().ok())
            .ok_or(AppError::Unauthorized)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(secret: &str, ttl: Duration) -> JwtKeys {
        JwtKeys::new(secret, ttl).unwrap()
    }

    #[test]
    fn round_trip() {
        let keys = keys("secret", Duration::minutes(5));
        assert_eq!(keys.verify(&keys.sign(42).unwrap()).unwrap(), 42);
    }

    #[test]
    fn rejects_expired_token() {
        let keys = keys("secret", Duration::hours(-1));
        assert!(keys.verify(&keys.sign(42).unwrap()).is_err());
    }

    #[test]
    fn rejects_token_signed_with_other_secret() {
        let token = keys("secret-khac", Duration::minutes(5)).sign(42).unwrap();
        assert!(keys("secret", Duration::minutes(5)).verify(&token).is_err());
    }

    #[test]
    fn rejects_garbage() {
        assert!(keys("secret", Duration::minutes(5)).verify("abc").is_err());
    }
}
