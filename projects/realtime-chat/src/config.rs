//! Cấu hình đọc từ biến môi trường, thiếu hoặc sai thì báo lỗi ngay khi khởi động.

use std::{env, path::PathBuf, str::FromStr};

use anyhow::{Context, ensure};

const MIN_SECRET_LEN: usize = 32;

// Không derive Debug: tránh lỡ tay in secret ra log
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub redis_url: String,
    pub jwt_secret: String,
    pub upload_dir: PathBuf,
    /// Tên của bản đang chạy, để biết mình đang nối vào instance nào
    pub instance: String,
    pub log_json: bool,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let jwt_secret = required("JWT_SECRET")?;
        ensure!(
            jwt_secret.len() >= MIN_SECRET_LEN,
            "JWT_SECRET phải dài ít nhất {MIN_SECRET_LEN} ký tự, hãy tạo bằng: openssl rand -hex 32"
        );

        Ok(Self {
            port: or_default("PORT", 3000)?,
            // Tên riêng vì DATABASE_URL trong .env đang dành cho blog-api
            database_url: required("CHAT_DATABASE_URL")?,
            redis_url: required("REDIS_URL")?,
            jwt_secret,
            upload_dir: or_default("UPLOAD_DIR", env::temp_dir().join("realtime-chat"))?,
            instance: or_default("INSTANCE", "local".to_string())?,
            log_json: or_default("LOG_FORMAT", "pretty".to_string())? == "json",
        })
    }
}

fn required(name: &str) -> anyhow::Result<String> {
    env::var(name).with_context(|| format!("thiếu biến môi trường {name} (xem .env.example)"))
}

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
