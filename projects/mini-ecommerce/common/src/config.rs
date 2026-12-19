//! Đọc biến môi trường. Thiếu hoặc sai thì báo ngay lúc khởi động, không chờ tới lúc có khách.

use std::{env, str::FromStr};

use anyhow::Context;

pub fn required(name: &str) -> anyhow::Result<String> {
    env::var(name).with_context(|| format!("thiếu biến môi trường {name} (xem .env.example)"))
}

pub fn or_default<T>(name: &str, default: T) -> anyhow::Result<T>
where
    T: FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    match env::var(name) {
        Ok(value) => value
            .parse()
            .with_context(|| format!("biến môi trường {name} có giá trị sai")),
        Err(_) => Ok(default),
    }
}
