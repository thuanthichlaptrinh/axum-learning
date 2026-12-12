use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use validator::Validate;

use super::not_blank;

/// Dòng trong bảng users. Cố ý KHÔNG derive Serialize:
/// compiler sẽ chặn nếu lỡ tay trả password_hash ra client.
#[derive(FromRow)]
pub struct User {
    pub id: i64,
    pub email: String,
    pub name: String,
    pub password_hash: String,
    pub created_at: DateTime<Utc>,
}

/// Thông tin đầy đủ, chỉ chủ tài khoản xem được
#[derive(Debug, Serialize, ToSchema)]
pub struct UserResponse {
    pub id: i64,
    pub email: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

/// Thông tin công khai: không có email
#[derive(Debug, Serialize, ToSchema)]
pub struct PublicUser {
    pub id: i64,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

impl From<User> for UserResponse {
    fn from(u: User) -> Self {
        Self {
            id: u.id,
            email: u.email,
            name: u.name,
            created_at: u.created_at,
        }
    }
}

impl From<User> for PublicUser {
    fn from(u: User) -> Self {
        Self {
            id: u.id,
            name: u.name,
            created_at: u.created_at,
        }
    }
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct RegisterInput {
    #[validate(
        email(message = "Email không hợp lệ"),
        length(max = 254, message = "Email tối đa 254 ký tự")
    )]
    #[schema(example = "an@example.com")]
    pub email: String,

    #[validate(
        custom(function = not_blank),
        length(max = 100, message = "Tên tối đa 100 ký tự")
    )]
    #[schema(example = "An")]
    pub name: String,

    // Giới hạn trên để không ai bắt server hash một chuỗi khổng lồ
    #[validate(length(min = 8, max = 128, message = "Mật khẩu từ 8 đến 128 ký tự"))]
    #[schema(example = "matkhau123")]
    pub password: String,
}

/// Không kiểm tra độ dài mật khẩu ở đây: sai thì trả "không đúng" là đủ
#[derive(Deserialize, Validate, ToSchema)]
pub struct LoginInput {
    #[schema(example = "an@example.com")]
    pub email: String,
    #[schema(example = "matkhau123")]
    pub password: String,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct UpdateMe {
    #[validate(
        custom(function = not_blank),
        length(max = 100, message = "Tên tối đa 100 ký tự")
    )]
    pub name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TokenResponse {
    pub access_token: String,
    #[schema(value_type = String, example = "Bearer")]
    pub token_type: &'static str,
}
