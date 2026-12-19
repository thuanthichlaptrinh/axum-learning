//! Kiểm tra JWT do service auth ký, chỉ bằng khoá công khai. Không gọi auth cho mỗi request:
//! khoá được tải một lần rồi giữ lại, auth có chết thì người đã đăng nhập vẫn mua hàng được.

use std::time::Duration;

use axum::{
    extract::FromRequestParts,
    http::{StatusCode, header::AUTHORIZATION, request::Parts},
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use serde::Deserialize;
use shop_common::error::ApiError;
use tokio::{sync::RwLock, time::Instant};

use crate::AppState;

/// Gặp key id lạ (auth vừa đổi khoá) thì tải lại, nhưng không quá một lần trong khoảng này.
/// Không có giới hạn thì ai gửi token bịa cũng bắt được ta đi gọi auth liên tục.
const REFRESH_AT_MOST_EVERY: Duration = Duration::from_secs(10);

#[derive(Deserialize)]
struct Claims {
    sub: String,
}

#[derive(Default)]
struct Cache {
    keys: Option<JwkSet>,
    fetched_at: Option<Instant>,
}

pub struct TokenVerifier {
    http: reqwest::Client,
    jwks_url: String,
    cache: RwLock<Cache>,
    validation: Validation,
}

impl TokenVerifier {
    pub fn new(auth_url: &str) -> anyhow::Result<Self> {
        // Ghi cứng thuật toán. Không bao giờ tin trường `alg` trong token: đó là thứ kẻ xấu sửa được.
        let mut validation = Validation::new(Algorithm::EdDSA);
        validation.set_issuer(&["shop-auth"]);
        validation.set_audience(&["shop"]);
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(2))
                .build()?,
            jwks_url: format!("{auth_url}/.well-known/jwks.json"),
            cache: RwLock::default(),
            validation,
        })
    }

    /// Trả về id người dùng
    pub async fn verify(&self, token: &str) -> Result<i64, ApiError> {
        let key_id = decode_header(token)
            .ok()
            .and_then(|header| header.kid)
            .ok_or_else(ApiError::unauthorized)?;
        let key = self.key(&key_id).await?;
        let claims = decode::<Claims>(token, &key, &self.validation)
            .map_err(|_| ApiError::unauthorized())?
            .claims;
        claims.sub.parse().map_err(|_| ApiError::unauthorized())
    }

    async fn key(&self, id: &str) -> Result<DecodingKey, ApiError> {
        if let Some(key) = find(&*self.cache.read().await, id) {
            return Ok(key);
        }
        // Giữ khoá ghi trong lúc tải: 100 request cùng tới thì chỉ một cái đi tải, số còn lại chờ
        let mut cache = self.cache.write().await;
        if let Some(key) = find(&cache, id) {
            return Ok(key);
        }
        let fetched_recently = cache
            .fetched_at
            .is_some_and(|at| at.elapsed() < REFRESH_AT_MOST_EVERY);
        if !fetched_recently {
            match self.fetch().await {
                Ok(keys) => {
                    cache.keys = Some(keys);
                    cache.fetched_at = Some(Instant::now());
                }
                Err(e) => {
                    // Không phải lỗi của khách: 503 chứ đừng 401, nếu không app sẽ bắt họ đăng nhập lại
                    tracing::error!(error = %e, "không tải được khoá công khai từ auth");
                    return Err(ApiError::new(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "UNAVAILABLE",
                        "Hệ thống đăng nhập đang bận, thử lại sau",
                    ));
                }
            }
        }
        find(&cache, id).ok_or_else(ApiError::unauthorized)
    }

    async fn fetch(&self) -> reqwest::Result<JwkSet> {
        self.http
            .get(&self.jwks_url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    }
}

fn find(cache: &Cache, id: &str) -> Option<DecodingKey> {
    DecodingKey::from_jwk(cache.keys.as_ref()?.find(id)?).ok()
}

pub struct CurrentUser(pub i64);

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or_else(ApiError::unauthorized)?;
        Ok(Self(state.tokens.verify(token).await?))
    }
}
