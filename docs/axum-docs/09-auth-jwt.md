# 09. Authentication với JWT

> **Code chạy được của bài này:** [lessons/09-auth](../../lessons/09-auth/src/main.rs), chạy bằng `cargo run -p lesson-09-auth`.

## Luồng tổng quát

```
1. POST /auth/register  { email, password }  → hash password, lưu DB
2. POST /auth/login     { email, password }  → kiểm tra hash → trả access_token (JWT)
3. GET  /me             Authorization: Bearer <token>  → verify JWT → trả thông tin user
```

## Dependencies

```toml
argon2 = "0.6"
jsonwebtoken = { version = "12", features = ["rust_crypto"] }   # bắt buộc chọn rust_crypto hoặc aws_lc_rs
chrono = { version = "0.4", features = ["serde"] }
```

## Hash password bằng Argon2

**Không bao giờ** lưu password dạng thô hoặc hash bằng MD5/SHA. Argon2 là lựa chọn được khuyến nghị.

```rust
use argon2::{
    password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier},
    Argon2,
};

pub fn hash_password(password: &str) -> anyhow::Result<String> {
    let hash = Argon2::default()
        .hash_password(password.as_bytes())        // tự sinh salt ngẫu nhiên
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .to_string();
    Ok(hash)
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
        .unwrap_or(false)
}
```

> Argon2 **tốn CPU** (đó là mục đích của nó). Chạy trực tiếp trong handler async sẽ chặn thread của runtime. Hãy bọc trong `spawn_blocking`:
>
> ```rust
> let hash = tokio::task::spawn_blocking(move || hash_password(&password)).await??;
> ```

> **Đọc code trên mạng:** bài viết cũ dùng `argon2` 0.5 (tự tạo `SaltString`) và `jsonwebtoken` 9 (`from_secret` không trả `Result`). API đã đổi, code trong tài liệu này theo bản mới.

## Tạo và verify JWT

```rust
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,   // user id. Chuẩn JWT quy định sub là chuỗi
    pub role: String,
    pub exp: usize,    // thời điểm hết hạn (unix timestamp), BẮT BUỘC
    pub iat: usize,
}

#[derive(Clone)]
pub struct JwtKeys {
    pub encoding: EncodingKey,
    pub decoding: DecodingKey,
}

impl JwtKeys {
    pub fn new(secret: &[u8]) -> anyhow::Result<Self> {
        Ok(Self {
            encoding: EncodingKey::from_secret(secret)?,   // lỗi nếu secret rỗng
            decoding: DecodingKey::from_secret(secret)?,
        })
    }

    pub fn sign(&self, user_id: i64, role: &str) -> anyhow::Result<String> {
        let now = chrono::Utc::now();
        let claims = Claims {
            sub: user_id.to_string(),
            role: role.to_string(),
            iat: now.timestamp() as usize,
            exp: (now + chrono::Duration::minutes(15)).timestamp() as usize,
        };
        Ok(encode(&Header::default(), &claims, &self.encoding)?)
    }

    pub fn verify(&self, token: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
        decode::<Claims>(token, &self.decoding, &Validation::default()).map(|d| d.claims)
    }
}
```

`Validation::default()` tự kiểm tra `exp`. Token hết hạn sẽ bị từ chối.

## State

```rust
#[derive(Clone, FromRef)]
pub struct AppState {
    pub db: PgPool,
    pub jwt: JwtKeys,
}
```

Secret đọc từ biến môi trường (`JWT_SECRET`), dài tối thiểu 32 byte ngẫu nhiên, **không** hard-code trong code.

## Handler đăng ký / đăng nhập

```rust
#[derive(Deserialize)]
pub struct Credentials { email: String, password: String }

#[derive(Serialize)]
pub struct TokenResponse { access_token: String, token_type: &'static str }

async fn register(
    State(db): State<PgPool>,
    Json(c): Json<Credentials>,
) -> AppResult<StatusCode> {
    let password = c.password.clone();
    let hash = tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(anyhow::Error::from)??;

    sqlx::query("INSERT INTO users (email, password_hash, role) VALUES ($1, $2, 'user')")
        .bind(&c.email)
        .bind(&hash)
        .execute(&db)
        .await?;
    Ok(StatusCode::CREATED)
}

async fn login(
    State(state): State<AppState>,
    Json(c): Json<Credentials>,
) -> AppResult<Json<TokenResponse>> {
    let row: Option<(i64, String, String)> =
        sqlx::query_as("SELECT id, password_hash, role FROM users WHERE email = $1")
            .bind(&c.email)
            .fetch_optional(&state.db)
            .await?;

    // Thông báo lỗi CHUNG cho cả "sai email" lẫn "sai mật khẩu",
    // để kẻ tấn công không dò được email nào tồn tại
    let (id, hash, role) = row.ok_or(AppError::Unauthorized)?;

    let ok = tokio::task::spawn_blocking(move || verify_password(&c.password, &hash))
        .await
        .map_err(anyhow::Error::from)?;
    if !ok {
        return Err(AppError::Unauthorized);
    }

    let token = state.jwt.sign(id, &role)?;
    Ok(Json(TokenResponse { access_token: token, token_type: "Bearer" }))
}
```

## Bảo vệ route bằng extractor

```rust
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

        let claims = JwtKeys::from_ref(state)
            .verify(token)
            .map_err(|_| AppError::Unauthorized)?;

        let id = claims.sub.parse().map_err(|_| AppError::Unauthorized)?;
        Ok(CurrentUser { id, role: claims.role })
    }
}

async fn me(user: CurrentUser) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "id": user.id, "role": user.role }))
}
```

## Phân quyền

```rust
pub struct AdminUser(pub CurrentUser);

impl<S> FromRequestParts<S> for AdminUser
where
    S: Send + Sync,
    JwtKeys: FromRef<S>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let user = CurrentUser::from_request_parts(parts, state).await?;
        if user.role != "admin" {
            return Err(AppError::Forbidden);
        }
        Ok(AdminUser(user))
    }
}

async fn delete_any_user(_admin: AdminUser, Path(id): Path<i64>) -> AppResult<StatusCode> { /* ... */ }
```

## Refresh token (nên làm ở mức junior trở lên)

- **Access token** sống ngắn (5–15 phút), gửi trong header.
- **Refresh token** sống dài (7–30 ngày), lưu trong **cookie `HttpOnly; Secure; SameSite=Strict`**, và lưu hash của nó trong DB để có thể thu hồi.
- `POST /auth/refresh`: kiểm tra refresh token → cấp access token mới, đồng thời xoay vòng (rotate) refresh token.
- `POST /auth/logout`: xoá refresh token khỏi DB.

Cookie trong Axum: dùng `axum_extra::extract::cookie::{CookieJar, Cookie}` (feature `cookie`).

## Session thay cho JWT

Với web app server-side rendering, session thường đơn giản và an toàn hơn JWT. Tham khảo crate `tower-sessions` (lưu session trong Redis hoặc Postgres).

## Checklist bảo mật

- [ ] Hash password bằng Argon2, chạy trong `spawn_blocking`
- [ ] JWT có `exp` ngắn, secret mạnh đọc từ biến môi trường
- [ ] Thông báo lỗi đăng nhập chung chung
- [ ] Rate limit endpoint `/auth/login` (xem [bài 12](12-production.md))
- [ ] Không log password hoặc token (`SetSensitiveHeadersLayer`)
- [ ] Bắt buộc HTTPS ở production

## Bài tập

1. Làm đầy đủ register / login / me cho Blog API.
2. Thêm `AdminUser` và route `DELETE /admin/users/{id}`.
3. Cài đặt refresh token lưu trong cookie.
