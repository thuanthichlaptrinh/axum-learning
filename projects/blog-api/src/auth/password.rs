//! Hash mật khẩu bằng Argon2id. Xem docs/axum-docs/09-auth-jwt.md

use anyhow::anyhow;
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use tokio::task::spawn_blocking;

/// Argon2 tốn nhiều CPU, chạy thẳng trong async sẽ chặn thread của Tokio,
/// nên cả hai hàm đều đẩy việc sang `spawn_blocking`.
pub async fn hash(password: String) -> anyhow::Result<String> {
    spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes()) // tự sinh salt ngẫu nhiên
            .map(|hash| hash.to_string())
            .map_err(|e| anyhow!("hash mật khẩu thất bại: {e}"))
    })
    .await?
}

/// Ok(false): sai mật khẩu. Err: hash lưu trong DB bị hỏng, hoặc task lỗi.
pub async fn verify(password: String, hash: String) -> anyhow::Result<bool> {
    spawn_blocking(move || {
        let parsed =
            PasswordHash::new(&hash).map_err(|e| anyhow!("hash trong DB không hợp lệ: {e}"))?;
        Ok(Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok())
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn verifies_only_the_right_password() {
        let hash = hash("matkhau123".into()).await.unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify("matkhau123".into(), hash.clone()).await.unwrap());
        assert!(!verify("matkhau124".into(), hash).await.unwrap());
    }

    #[tokio::test]
    async fn same_password_gives_different_hashes() {
        let a = hash("matkhau123".into()).await.unwrap();
        let b = hash("matkhau123".into()).await.unwrap();
        assert_ne!(a, b);
    }
}
