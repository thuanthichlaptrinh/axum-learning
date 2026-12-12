//! Bài 09: Đăng nhập bằng JWT. Xem docs/axum-docs/09-auth-jwt.md
//! User lưu trong bộ nhớ để tập trung vào phần auth. Bản dùng database nằm ở projects/blog-api.
//!
//! Chạy:  cargo run -p lesson-09-auth
//! Thử:
//!   curl -i -X POST localhost:3000/register -H 'content-type: application/json' -d '{"email":"an@example.com","password":"matkhau123"}'
//!   curl -i -X POST localhost:3000/login -H 'content-type: application/json' -d '{"email":"an@example.com","password":"sai"}'    (401)
//!   curl -s -X POST localhost:3000/login -H 'content-type: application/json' -d '{"email":"an@example.com","password":"matkhau123"}'
//!   TOKEN=<dán access_token vào đây>
//!   curl -i localhost:3000/me                                       (401)
//!   curl -i localhost:3000/me -H "authorization: Bearer $TOKEN"     (200)
//!
//! Dán token vào https://jwt.io để thấy: nội dung ai cũng ĐỌC được, chỉ không SỬA được.
//! Vì vậy đừng bao giờ để thông tin bí mật trong JWT.

use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use axum::{
    Json, Router,
    extract::{FromRef, FromRequestParts, State},
    http::{StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use serde_json::json;

// ---------- 1. Mật khẩu ----------

/// Kết quả dạng `$argon2id$v=19$m=...$<salt>$<hash>`: đã chứa sẵn salt ngẫu nhiên,
/// nên hai người dùng cùng mật khẩu vẫn ra hai hash khác nhau.
fn hash_password(password: &str) -> anyhow::Result<String> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|e| anyhow::anyhow!("hash mật khẩu thất bại: {e}"))
}

/// Hash không "giải mã" ngược được. Kiểm tra bằng cách hash lại với cùng salt rồi so sánh.
fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|parsed| {
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    })
}

// ---------- 2. JWT ----------

/// Nội dung của token
#[derive(Serialize, Deserialize)]
struct Claims {
    sub: String, // subject: token này của ai (chuẩn JWT quy định là chuỗi)
    iat: i64,    // issued at: cấp lúc nào
    exp: i64,    // expire: hết hạn lúc nào. decode() tự kiểm tra field này
}

#[derive(Clone)]
struct JwtKeys {
    encoding: EncodingKey,
    decoding: DecodingKey,
}

impl JwtKeys {
    fn new(secret: &[u8]) -> anyhow::Result<Self> {
        Ok(Self {
            encoding: EncodingKey::from_secret(secret)?,
            decoding: DecodingKey::from_secret(secret)?,
        })
    }

    fn sign(&self, email: &str) -> anyhow::Result<String> {
        let now = chrono::Utc::now().timestamp();
        let claims = Claims {
            sub: email.to_string(),
            iat: now,
            exp: now + 15 * 60, // sống 15 phút
        };
        Ok(encode(&Header::default(), &claims, &self.encoding)?)
    }

    /// Sai chữ ký, hết hạn, sai định dạng... đều trả về 401 như nhau
    fn verify(&self, token: &str) -> Result<Claims, AppError> {
        decode::<Claims>(token, &self.decoding, &Validation::default())
            .map(|data| data.claims)
            .map_err(|_| AppError::Unauthorized)
    }
}

// ---------- 3. Lỗi và state ----------

#[derive(Debug, thiserror::Error)]
enum AppError {
    #[error("Chưa đăng nhập hoặc token không hợp lệ")]
    Unauthorized,
    #[error("Email hoặc mật khẩu không đúng")]
    InvalidCredentials,
    #[error("Email đã được đăng ký")]
    EmailTaken,
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            Self::Unauthorized | Self::InvalidCredentials => {
                (StatusCode::UNAUTHORIZED, self.to_string())
            }
            Self::EmailTaken => (StatusCode::CONFLICT, self.to_string()),
            Self::Internal(e) => {
                tracing::error!("lỗi nội bộ: {e:?}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Lỗi hệ thống".into())
            }
        };
        (status, Json(json!({ "error": { "message": message } }))).into_response()
    }
}

/// email → hash mật khẩu
type Users = Arc<RwLock<HashMap<String, String>>>;

#[derive(Clone, FromRef)]
struct AppState {
    users: Users,
    jwt: JwtKeys,
}

// ---------- 4. Extractor: có tham số này nghĩa là route bắt buộc đăng nhập ----------

struct CurrentUser {
    email: String,
}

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
        let claims = JwtKeys::from_ref(state).verify(token)?;
        Ok(Self { email: claims.sub })
    }
}

// ---------- 5. Handler ----------

#[derive(Deserialize)]
struct Credentials {
    email: String,
    password: String,
}

async fn register(
    State(users): State<Users>,
    Json(input): Json<Credentials>,
) -> Result<StatusCode, AppError> {
    // Argon2 cố tình tốn CPU. Chạy thẳng ở đây sẽ chặn thread của Tokio, khiến các
    // request khác phải chờ → đẩy sang nhóm thread dành riêng cho việc nặng.
    let hash = tokio::task::spawn_blocking(move || hash_password(&input.password))
        .await
        .map_err(anyhow::Error::from)??; // dấu ? thứ nhất: task lỗi, thứ hai: hash lỗi

    let mut users = users.write().unwrap();
    if users.contains_key(&input.email) {
        return Err(AppError::EmailTaken);
    }
    users.insert(input.email, hash);
    Ok(StatusCode::CREATED)
}

async fn login(
    State(users): State<Users>,
    State(jwt): State<JwtKeys>,
    Json(input): Json<Credentials>,
) -> Result<Json<serde_json::Value>, AppError> {
    // Khối { } để khoá được thả ngay, trước khi gặp .await bên dưới
    let hash = { users.read().unwrap().get(&input.email).cloned() };

    // Sai email và sai mật khẩu trả CÙNG một lỗi, để không lộ email nào có tài khoản
    let hash = hash.ok_or(AppError::InvalidCredentials)?;
    let ok = tokio::task::spawn_blocking(move || verify_password(&input.password, &hash))
        .await
        .map_err(anyhow::Error::from)?;
    if !ok {
        return Err(AppError::InvalidCredentials);
    }

    let token = jwt.sign(&input.email)?;
    Ok(Json(
        json!({ "access_token": token, "token_type": "Bearer" }),
    ))
}

async fn me(user: CurrentUser) -> Json<serde_json::Value> {
    Json(json!({ "email": user.email }))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let state = AppState {
        users: Users::default(),
        // Chỉ dùng cho bài học! App thật phải đọc secret từ biến môi trường.
        jwt: JwtKeys::new(b"secret-chi-dung-de-hoc-khong-dung-that")?,
    };

    let app = Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/me", get(me))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    println!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app).await?;
    Ok(())
}

// BÀI TẬP:
// 1. Đổi một ký tự ở giữa token rồi gọi /me. Vì sao server biết token bị sửa?
// 2. Đổi thời hạn thành đã qua (`now - 3600`), đăng nhập lại và gọi /me.
// 3. Thêm `role` vào Claims và viết extractor `AdminUser` như bài 07.
// 4. Khởi động lại server rồi gọi /me bằng token cũ. Vì sao vẫn trả 200 dù user đã mất?
