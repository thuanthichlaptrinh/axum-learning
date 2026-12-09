# 03. Response

Mọi kiểu implement **`IntoResponse`** đều có thể là giá trị trả về của handler.

## Các kiểu có sẵn

| Kiểu trả về | Response |
| --- | --- |
| `()` | 200, body rỗng |
| `&'static str`, `String` | 200, `text/plain; charset=utf-8` |
| `Json<T>` (`T: Serialize`) | 200, `application/json` |
| `Html<T>` | 200, `text/html` |
| `StatusCode` | Status đó, body rỗng |
| `Redirect` | 303/307/308 kèm header `Location` |
| `Vec<u8>`, `Bytes` | `application/octet-stream` |
| `Response` | Toàn quyền tự dựng |
| `Result<T, E>` (cả `T` và `E` implement `IntoResponse`) | `Ok` → T, `Err` → E |

```rust
use axum::{http::StatusCode, response::{Html, Redirect}, Json};
use serde_json::json;

async fn text() -> &'static str { "hello" }
async fn html() -> Html<&'static str> { Html("<h1>Hello</h1>") }
async fn json() -> Json<serde_json::Value> { Json(json!({ "ok": true })) }
async fn no_content() -> StatusCode { StatusCode::NO_CONTENT }
async fn go_home() -> Redirect { Redirect::to("/") }
```

## Tuple: kết hợp status, header và body

Tuple cho phép ghép nhiều phần. Thứ tự: **`StatusCode` (tuỳ chọn) → các header → body cuối cùng**.

```rust
use axum::http::{header, StatusCode};

async fn created() -> (StatusCode, Json<User>) {
    (StatusCode::CREATED, Json(user))
}

async fn with_headers() -> (StatusCode, [(header::HeaderName, &'static str); 2], &'static str) {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/plain"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        "body",
    )
}
```

## `impl IntoResponse`: khi kiểu trả về quá dài

```rust
use axum::response::IntoResponse;

async fn handler() -> impl IntoResponse {
    (StatusCode::CREATED, [(header::LOCATION, "/users/1")], Json(user))
}
```

Hạn chế: mọi nhánh phải trả **cùng một kiểu**. Nếu các nhánh trả kiểu khác nhau, gọi `.into_response()` cho từng nhánh:

```rust
use axum::response::{IntoResponse, Response};

async fn handler(Path(id): Path<u32>) -> Response {
    if id == 0 {
        return (StatusCode::BAD_REQUEST, "id không hợp lệ").into_response();
    }
    Json(json!({ "id": id })).into_response()
}
```

## Tự implement `IntoResponse`

Cách này hữu ích để chuẩn hoá format response của cả API:

```rust
use axum::response::{IntoResponse, Response};
use serde::Serialize;

#[derive(Serialize)]
struct ApiResponse<T: Serialize> {
    success: bool,
    data: T,
}

impl<T: Serialize> IntoResponse for ApiResponse<T> {
    fn into_response(self) -> Response {
        Json(self).into_response()
    }
}

async fn get_user() -> ApiResponse<User> {
    ApiResponse { success: true, data: user }
}
```

Implement `IntoResponse` cho kiểu lỗi là nền tảng của [bài 05: Xử lý lỗi](05-xu-ly-loi.md).

## Response dựng tay

```rust
use axum::{body::Body, http::Response};

async fn manual() -> Response<Body> {
    Response::builder()
        .status(200)
        .header("X-Custom", "abc")
        .body(Body::from("hello"))
        .unwrap()
}
```

## Streaming body

Dùng khi trả file lớn hoặc dữ liệu sinh dần, không cần nạp hết vào RAM:

```rust
use axum::body::Body;
use tokio_util::io::ReaderStream;

async fn download() -> impl IntoResponse {
    let file = tokio::fs::File::open("big.zip").await.unwrap();
    let body = Body::from_stream(ReaderStream::new(file));
    (
        [
            (header::CONTENT_TYPE, "application/zip"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"big.zip\""),
        ],
        body,
    )
}
```

(Cần crate `tokio-util` với feature `io`.)

## Bài tập

1. `POST /users` trả `201 Created` kèm header `Location: /users/{id}`.
2. Tạo `ApiResponse<T>` có `success`, `data`, `message` và dùng cho mọi handler.
3. Viết handler trả `404` khi id > 100, ngược lại trả JSON.
