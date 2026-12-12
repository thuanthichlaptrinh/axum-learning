//! Cấu hình đọc từ biến môi trường. Thiếu hoặc sai thì báo lỗi NGAY khi khởi động,
//! thay vì để tới lúc có request mới hỏng.

use std::{env, str::FromStr};

use anyhow::{Context, ensure};
use axum::http::HeaderValue;

const MIN_SECRET_LEN: usize = 32;

// Cố ý không derive Debug: tránh lỡ tay in jwt_secret và mật khẩu DB ra log
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub jwt_secret: String,
    pub jwt_ttl_minutes: i64,
    pub cors_origins: Vec<HeaderValue>,
    pub log_json: bool,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let jwt_secret = required("JWT_SECRET")?;
        ensure!(
            jwt_secret.len() >= MIN_SECRET_LEN,
            "JWT_SECRET phải dài ít nhất {MIN_SECRET_LEN} ký tự, hãy tạo bằng: openssl rand -hex 32"
        );
        let jwt_ttl_minutes = or_default("JWT_TTL_MINUTES", 60)?;
        ensure!(jwt_ttl_minutes > 0, "JWT_TTL_MINUTES phải lớn hơn 0");

        Ok(Self {
            port: or_default("PORT", 3000)?,
            database_url: required("DATABASE_URL")?,
            jwt_secret,
            jwt_ttl_minutes,
            cors_origins: or_default("CORS_ORIGINS", "http://localhost:5173".to_string())?
                .split(',')
                .map(|origin| {
                    origin
                        .trim()
                        .parse()
                        .with_context(|| format!("CORS_ORIGINS có giá trị sai: {origin}"))
                })
                .collect::<anyhow::Result<_>>()?,
            log_json: or_default("LOG_FORMAT", "pretty".to_string())? == "json",
        })
    }
}

fn required(name: &str) -> anyhow::Result<String> {
    env::var(name).with_context(|| format!("thiếu biến môi trường {name} (xem .env.example)"))
}

/// Không đặt biến → dùng mặc định. Có đặt nhưng sai kiểu → báo lỗi, không âm thầm bỏ qua.
fn or_default<T>(name: &str, default: T) -> anyhow::Result<T>
where
    T: FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    match env::var(name) {
        Ok(value) => value
            .parse()
            .with_context(|| format!("biến môi trường {name} có giá trị sai: {value}")),
        Err(_) => Ok(default),
    }
}
