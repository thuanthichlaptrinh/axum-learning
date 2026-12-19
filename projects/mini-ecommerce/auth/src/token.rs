//! Ký JWT bằng khoá BẤT ĐỐI XỨNG (Ed25519).
//!
//! blog-api dùng một secret chung (HS256): ai kiểm tra được token thì cũng TẠO được token.
//! Một service thì không sao. Nhiều service thì chỉ cần một cái bị lộ secret là kẻ xấu giả được
//! mọi người dùng. Ở đây chỉ auth giữ khoá riêng, các service khác chỉ có khoá công khai.

use std::time::Duration;

use anyhow::{Context, ensure};
use chrono::Utc;
use jsonwebtoken::{
    Algorithm, EncodingKey, Header, encode,
    jwk::{Jwk, JwkSet, PublicKeyUse, ThumbprintHash},
};
use serde::{Deserialize, Serialize};

pub const ISSUER: &str = "shop-auth";
pub const AUDIENCE: &str = "shop";
/// Ngắn, vì service khác kiểm tra token mà không hỏi lại auth: token lộ thì chỉ chờ nó hết hạn
pub const TOKEN_TTL: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub iss: String,
    pub aud: String,
    pub exp: i64,
}

pub struct Signer {
    key: EncodingKey,
    key_id: String,
    jwks: JwkSet,
}

impl Signer {
    /// `seed`: 32 byte viết dạng hex, tạo bằng `openssl rand -hex 32`
    pub fn from_seed(seed: &str) -> anyhow::Result<Self> {
        let seed = decode_hex(seed)
            .filter(|bytes| bytes.len() == 32)
            .context("AUTH_SIGNING_SEED phải là 64 ký tự hex, tạo bằng: openssl rand -hex 32")?;

        // Khoá riêng Ed25519 ở định dạng PKCS#8 DER = 16 byte đầu cố định + 32 byte seed
        let mut der = vec![
            0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22,
            0x04, 0x20,
        ];
        der.extend(seed);
        let key = EncodingKey::from_ed_der(&der);

        let mut jwk = Jwk::from_encoding_key(&key, Algorithm::EdDSA)?;
        // Mã định danh khoá, tính từ chính khoá công khai. Nhờ nó mà lúc đổi khoá,
        // service khác biết token này ký bằng khoá cũ hay khoá mới.
        let key_id = jwk.thumbprint(ThumbprintHash::SHA256)?;
        ensure!(!key_id.is_empty(), "không tính được key id");
        jwk.common.key_id = Some(key_id.clone());
        jwk.common.public_key_use = Some(PublicKeyUse::Signature);

        Ok(Self {
            key,
            key_id,
            jwks: JwkSet { keys: vec![jwk] },
        })
    }

    pub fn sign(&self, user_id: i64) -> anyhow::Result<String> {
        let mut header = Header::new(Algorithm::EdDSA);
        header.kid = Some(self.key_id.clone());
        let claims = Claims {
            sub: user_id.to_string(),
            iss: ISSUER.into(),
            aud: AUDIENCE.into(),
            exp: (Utc::now() + TOKEN_TTL).timestamp(),
        };
        Ok(encode(&header, &claims, &self.key)?)
    }

    /// Khoá công khai, ai xem cũng được
    pub fn jwks(&self) -> &JwkSet {
        &self.jwks
    }
}

fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    if !hex.is_ascii() || !hex.len().is_multiple_of(2) {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_seeds() {
        for seed in ["", "abc", "zz", &"a".repeat(63), &"é".repeat(32)] {
            assert!(Signer::from_seed(seed).is_err(), "{seed:?}");
        }
    }

    #[test]
    fn published_keys_contain_no_private_part() {
        let seed = "ab".repeat(32);
        let signer = Signer::from_seed(&seed).unwrap();
        let json = serde_json::to_value(signer.jwks()).unwrap();
        assert_eq!(json["keys"][0]["kty"], "OKP");
        assert!(json["keys"][0].get("d").is_none()); // `d` là phần bí mật
    }
}
