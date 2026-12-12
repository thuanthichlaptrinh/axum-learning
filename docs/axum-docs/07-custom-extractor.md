# 07. Tự viết Extractor

> **Code chạy được của bài này:** [lessons/07-custom-extractor](../../lessons/07-custom-extractor/src/main.rs), chạy bằng `cargo run -p lesson-07-custom-extractor`.

Tự viết extractor giúp handler sạch hơn: logic lặp lại (xác thực, validate, phân trang) được gom về một chỗ.

## Hai trait cần biết

```rust
// Không đọc body: dùng được ở bất kỳ vị trí tham số nào
pub trait FromRequestParts<S>: Sized {
    type Rejection: IntoResponse;
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection>;
}

// Có đọc body: phải là tham số cuối
pub trait FromRequest<S>: Sized {
    type Rejection: IntoResponse;
    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection>;
}
```

> Từ Axum 0.8 **không cần `#[async_trait]`**, cứ viết `async fn` trực tiếp trong `impl`.

`Rejection` là kiểu lỗi trả về khi trích xuất thất bại. Nó phải implement `IntoResponse`, và `AppError` ở [bài 05](05-xu-ly-loi.md) là lựa chọn lý tưởng.

## Ví dụ 1: `CurrentUser` lấy từ JWT

```rust
use axum::{extract::FromRequestParts, http::{header, request::Parts}};

pub struct CurrentUser {
    pub id: i64,
    pub role: String,
}

impl<S> FromRequestParts<S> for CurrentUser
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(AppError::Unauthorized)?;

        let claims = decode_jwt(token).map_err(|_| AppError::Unauthorized)?;
        let id = claims.sub.parse().map_err(|_| AppError::Unauthorized)?;   // sub là chuỗi
        Ok(CurrentUser { id, role: claims.role })
    }
}

// Handler chỉ cần khai báo là có user, không cần middleware
async fn me(user: CurrentUser) -> String {
    format!("Bạn là user {}", user.id)
}
```

### Cần state (ví dụ đọc secret từ config)

Ràng buộc `S` để lấy được phần state cần thiết thông qua `FromRef`:

```rust
use axum::extract::FromRef;

impl<S> FromRequestParts<S> for CurrentUser
where
    S: Send + Sync,
    JwtKeys: FromRef<S>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let keys = JwtKeys::from_ref(state);
        let token = /* lấy Bearer token từ parts.headers như ví dụ trên */ todo!();
        let claims = keys.verify(token).map_err(|_| AppError::Unauthorized)?;
        let id = claims.sub.parse().map_err(|_| AppError::Unauthorized)?;   // sub là chuỗi
        Ok(CurrentUser { id, role: claims.role })
    }
}
```

Như vậy extractor không phụ thuộc cứng vào `AppState`, nên dùng lại được ở nhiều app.

## Ví dụ 2: `ValidatedJson<T>`: parse và validate trong một bước

```toml
validator = { version = "0.21", features = ["derive"] }
```

```rust
use axum::{extract::{FromRequest, Request}, Json};
use serde::de::DeserializeOwned;
use validator::Validate;

pub struct ValidatedJson<T>(pub T);

impl<T, S> FromRequest<S> for ValidatedJson<T>
where
    T: DeserializeOwned + Validate,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        // Tái sử dụng Json có sẵn
        let Json(value) = Json::<T>::from_request(req, state)
            .await
            .map_err(|e| AppError::Validation(e.body_text()))?;

        value
            .validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        Ok(ValidatedJson(value))
    }
}
```

```rust
#[derive(serde::Deserialize, Validate)]
struct Register {
    #[validate(email(message = "Email không hợp lệ"))]
    email: String,
    #[validate(length(min = 8, message = "Mật khẩu tối thiểu 8 ký tự"))]
    password: String,
}

async fn register(ValidatedJson(input): ValidatedJson<Register>) -> AppResult<StatusCode> {
    // input chắc chắn đã hợp lệ
    Ok(StatusCode::CREATED)
}
```

## Ví dụ 3: đổi rejection mặc định bằng `#[derive(FromRequest)]`

Muốn mọi lỗi của `Json` trả về theo format `AppError` mà không viết lại toàn bộ:

```rust
use axum::{extract::{rejection::JsonRejection, FromRequest}, response::IntoResponse};

#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(AppError))]
pub struct AppJson<T>(pub T);

impl From<JsonRejection> for AppError {
    fn from(r: JsonRejection) -> Self {
        AppError::Validation(r.body_text())
    }
}

// AppJson cũng dùng được làm response
impl<T: serde::Serialize> IntoResponse for AppJson<T> {
    fn into_response(self) -> axum::response::Response {
        axum::Json(self.0).into_response()
    }
}
```

Từ đó dùng `AppJson<T>` thay cho `Json<T>` trong toàn bộ dự án.

## Ví dụ 4: `Pagination` có giá trị mặc định và giới hạn

```rust
pub struct Pagination { pub page: u32, pub limit: u32 }

impl<S: Send + Sync> FromRequestParts<S> for Pagination {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        #[derive(serde::Deserialize)]
        struct Raw { page: Option<u32>, limit: Option<u32> }

        let Query(raw) = Query::<Raw>::from_request_parts(parts, state)
            .await
            .map_err(|e| AppError::Validation(e.body_text()))?;

        Ok(Pagination {
            page: raw.page.unwrap_or(1).max(1),
            limit: raw.limit.unwrap_or(20).clamp(1, 100),
        })
    }
}
```

## Extractor hay middleware?

| | Extractor | Middleware |
| --- | --- | --- |
| Áp dụng | Từng handler, khai báo bằng tham số | Cả nhóm route |
| Trả dữ liệu cho handler | Trực tiếp, có kiểu rõ ràng | Qua `Extension`, dễ quên |
| Dùng khi | Handler **cần dữ liệu** (user, input đã validate) | Logic **xuyên suốt** (log, CORS, rate limit) hoặc bắt buộc cho cả nhóm route |

Thực tế hay kết hợp cả hai: middleware chặn nhóm `/admin`, extractor `CurrentUser` lấy thông tin user cho handler.

## Bài tập

1. Viết `CurrentUser` và `AdminUser` (trả 403 nếu `role != "admin"`).
2. Viết `ValidatedJson<T>` và dùng cho API đăng ký.
3. Viết `Pagination` và dùng cho `GET /todos`.
