# 05. Xử lý lỗi

> **Code chạy được của bài này:** [lessons/05-errors](../../lessons/05-errors/src/main.rs), chạy bằng `cargo run -p lesson-05-errors`.

## Triết lý của Axum

Axum yêu cầu mọi lỗi đều phải được **chuyển thành response**. Handler trả `Result<T, E>` với `E: IntoResponse`, và server không bao giờ "sập" vì một handler lỗi.

```rust
async fn handler() -> Result<Json<User>, (StatusCode, String)> {
    let user = find_user().await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(user))
}
```

Cách trên chạy được nhưng lặp lại nhiều. Cách chuẩn là định nghĩa một kiểu lỗi chung.

## Mẫu chuẩn: `AppError` + `thiserror`

```toml
thiserror = "2"
anyhow = "1"
```

```rust
// src/error.rs
use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Không tìm thấy: {0}")]
    NotFound(String),

    #[error("Dữ liệu không hợp lệ: {0}")]
    Validation(String),

    #[error("Chưa đăng nhập")]
    Unauthorized,

    #[error("Không có quyền")]
    Forbidden,

    #[error("Xung đột: {0}")]
    Conflict(String),

    #[error(transparent)]
    Database(#[from] sqlx::Error),

    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            AppError::NotFound(_)   => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            AppError::Validation(_) => (StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION_ERROR"),
            AppError::Unauthorized  => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED"),
            AppError::Forbidden     => (StatusCode::FORBIDDEN, "FORBIDDEN"),
            AppError::Conflict(_)   => (StatusCode::CONFLICT, "CONFLICT"),
            AppError::Database(_) | AppError::Other(_) => {
                // Ghi log chi tiết, nhưng KHÔNG lộ ra client
                tracing::error!(error = ?self, "internal error");
                (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR")
            }
        };

        let message = match status {
            StatusCode::INTERNAL_SERVER_ERROR => "Lỗi hệ thống".to_string(),
            _ => self.to_string(),
        };

        (status, Json(json!({ "error": { "code": code, "message": message } }))).into_response()
    }
}

pub type AppResult<T> = Result<T, AppError>;
```

### Dùng trong handler

```rust
async fn get_user(
    State(db): State<PgPool>,
    Path(id): Path<i64>,
) -> AppResult<Json<User>> {
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(id)
        .fetch_optional(&db)
        .await?                                  // sqlx::Error → AppError::Database nhờ #[from]
        .ok_or_else(|| AppError::NotFound(format!("user {id}")))?;
    Ok(Json(user))
}
```

Toán tử `?` tự chuyển lỗi nhờ `#[from]`, nên handler gọn và rõ ràng.

### Response mẫu

```json
{ "error": { "code": "NOT_FOUND", "message": "Không tìm thấy: user 42" } }
```

## `thiserror` hay `anyhow`?

| | `thiserror` | `anyhow` |
| --- | --- | --- |
| Dùng cho | Lỗi có **phân loại** (cần map sang status khác nhau) | Lỗi "chỉ cần báo và log", không cần phân loại |
| Vị trí | Thư viện, tầng domain, `AppError` | Script, tầng hạ tầng, gom lỗi linh tinh |

Kết hợp như trên: `AppError` dùng `thiserror`, và có biến thể `Other(anyhow::Error)` để gom các lỗi không cần phân loại. Khi đó có thể viết `.context("đọc config thất bại")?`.

## Lỗi từ middleware Tower: `HandleErrorLayer`

Router của Axum yêu cầu service có lỗi kiểu `Infallible`. Một số layer của `tower` (như `tower::timeout::TimeoutLayer`) có thể trả lỗi, nên cần `HandleErrorLayer` để chuyển lỗi đó thành response:

```rust
use axum::{error_handling::HandleErrorLayer, BoxError};
use tower::{ServiceBuilder, timeout::TimeoutLayer};
use std::time::Duration;

let app = Router::new()
    .route("/", get(slow))
    .layer(
        ServiceBuilder::new()
            .layer(HandleErrorLayer::new(|err: BoxError| async move {
                if err.is::<tower::timeout::error::Elapsed>() {
                    (StatusCode::REQUEST_TIMEOUT, "Hết thời gian chờ".to_string())
                } else {
                    (StatusCode::INTERNAL_SERVER_ERROR, format!("Lỗi: {err}"))
                }
            }))
            .layer(TimeoutLayer::new(Duration::from_secs(10))),
    );
```

> Với timeout đơn giản, dùng `tower_http::timeout::TimeoutLayer` sẽ gọn hơn: nó tự trả 408 và không cần `HandleErrorLayer`.

## Panic

Mặc định panic trong handler chỉ làm đứt kết nối đó. Muốn trả về 500 đàng hoàng thì dùng `tower_http::catch_panic::CatchPanicLayer`:

```rust
use tower_http::catch_panic::CatchPanicLayer;

let app = Router::new().route("/", get(h)).layer(CatchPanicLayer::new());
```

Dù vậy, đừng dùng panic để báo lỗi nghiệp vụ. Hãy trả `Err`.

## Nguyên tắc

1. **Không lộ lỗi nội bộ** (câu SQL, stack trace) ra client. Log chi tiết, còn client chỉ nhận thông báo chung.
2. **Format lỗi thống nhất** cho toàn API, để frontend xử lý dễ dàng.
3. Tránh `unwrap()` trong handler. Dùng `?`.
4. Log lỗi 5xx ở mức `error`, còn lỗi 4xx thường chỉ cần `debug`/`info`.

## Bài tập

1. Viết `AppError` như trên cho Todo API ở bài 04, trả 404 khi không tìm thấy todo.
2. Thêm `#[error]` cho lỗi validation khi `title` rỗng.
3. Viết test kiểm tra body lỗi có đúng format (xem [bài 10](10-testing.md)).
