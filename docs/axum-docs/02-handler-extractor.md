# 02. Handler và Extractor

## Handler là gì?

Handler là một **hàm async** thoả mãn hai điều kiện:

1. Mọi tham số đều là **extractor** (implement `FromRequestParts` hoặc `FromRequest`).
2. Giá trị trả về implement **`IntoResponse`**.

```rust
async fn handler() -> &'static str { "ok" }

async fn handler2(Path(id): Path<u32>, Json(body): Json<NewUser>) -> Json<User> { ... }
```

Axum implement trait `Handler` cho các hàm có từ 0 đến 16 tham số thoả mãn hai điều kiện trên. Vì vậy hàm nào "đúng hình dạng" cũng dùng được làm handler.

## Extractor là gì?

Extractor là kiểu biết cách **tự tạo ra mình từ request**. Bạn chỉ cần khai báo kiểu ở tham số, Axum sẽ trích xuất dữ liệu trước khi gọi handler. Nếu trích xuất thất bại, Axum trả response lỗi (gọi là *rejection*) và **không gọi handler**.

Có hai loại:

| Trait | Đọc được | Ví dụ |
| --- | --- | --- |
| `FromRequestParts` | Chỉ phần đầu (method, URI, header) | `Path`, `Query`, `HeaderMap`, `State` |
| `FromRequest` | Cả body (chỉ đọc được **một lần**) | `Json`, `Form`, `String`, `Bytes`, `Multipart` |

> **Quy tắc vàng:** extractor đọc body phải là **tham số cuối cùng**, và mỗi handler chỉ có tối đa **một** extractor đọc body.

```rust
// ✅ Đúng
async fn ok(State(s): State<AppState>, Path(id): Path<u32>, Json(b): Json<Input>) {}

// ❌ Sai: Json không đứng cuối → lỗi compile rất khó đọc
async fn sai(Json(b): Json<Input>, Path(id): Path<u32>) {}
```

## Các extractor thường dùng

### Path

```rust
use axum::extract::Path;

// /users/{id}
async fn get_user(Path(id): Path<u64>) -> String {
    format!("User {id}")
}

// /users/{user_id}/posts/{post_id}: dùng tuple theo thứ tự xuất hiện
async fn get_post(Path((user_id, post_id)): Path<(u64, u64)>) -> String {
    format!("User {user_id}, post {post_id}")
}

// Hoặc dùng struct: tên field phải khớp tên tham số
#[derive(serde::Deserialize)]
struct PostPath { user_id: u64, post_id: u64 }

async fn get_post2(Path(p): Path<PostPath>) -> String {
    format!("{} / {}", p.user_id, p.post_id)
}
```

Gọi `/users/abc` với `Path<u64>` sẽ trả về `400 Bad Request`.

### Query

```rust
use axum::extract::Query;
use serde::Deserialize;

#[derive(Deserialize)]
struct Pagination {
    page: Option<u32>,
    #[serde(default = "default_limit")]
    limit: u32,
}
fn default_limit() -> u32 { 20 }

// GET /users?page=2&limit=10
async fn list_users(Query(p): Query<Pagination>) -> String {
    format!("page={:?}, limit={}", p.page, p.limit)
}
```

- Field nào có thể vắng mặt thì dùng `Option<T>` hoặc `#[serde(default)]`.
- Query lặp lại như `?tag=a&tag=b` không parse được thành `Vec` với `Query` mặc định. Dùng `axum_extra::extract::Query` cho trường hợp này.

### Json

```rust
use axum::Json;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct CreateUser { name: String, email: String }

#[derive(Serialize)]
struct User { id: u64, name: String, email: String }

async fn create_user(Json(input): Json<CreateUser>) -> Json<User> {
    Json(User { id: 1, name: input.name, email: input.email })
}
```

`Json` sẽ từ chối request khi:

| Tình huống | Status |
| --- | --- |
| Thiếu header `Content-Type: application/json` | 415 |
| JSON sai cú pháp | 400 |
| JSON đúng cú pháp nhưng sai kiểu/thiếu field | 422 |

### Form

```rust
use axum::Form;

#[derive(Deserialize)]
struct Login { username: String, password: String }

async fn login(Form(f): Form<Login>) -> String {
    format!("Hello {}", f.username)
}
```

### Header

```rust
use axum::http::{HeaderMap, header};

async fn ua(headers: HeaderMap) -> String {
    headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .to_string()
}
```

Muốn có kiểu rõ ràng hơn thì dùng `TypedHeader` trong `axum-extra` (bật feature `typed-header`):

```rust
use axum_extra::{TypedHeader, headers::UserAgent};

async fn ua2(TypedHeader(ua): TypedHeader<UserAgent>) -> String {
    ua.to_string()
}
```

### Các extractor khác

| Extractor | Lấy ra |
| --- | --- |
| `Method` | HTTP method |
| `Uri` | URI đầy đủ |
| `String` | Body dạng text |
| `Bytes` | Body dạng byte thô |
| `Request` | Toàn bộ request (phải đứng cuối) |
| `State<T>` | State dùng chung, xem [bài 04](04-state.md) |
| `Extension<T>` | Giá trị do middleware gắn vào, xem [bài 06](06-middleware.md) |
| `ConnectInfo<SocketAddr>` | IP client (cần `into_make_service_with_connect_info`) |
| `Multipart` | Upload file (feature `multipart`) |
| `WebSocketUpgrade` | WebSocket (feature `ws`) |

### Lấy IP client

```rust
use axum::extract::ConnectInfo;
use std::net::SocketAddr;

async fn ip(ConnectInfo(addr): ConnectInfo<SocketAddr>) -> String {
    addr.to_string()
}

// trong main
axum::serve(
    listener,
    app.into_make_service_with_connect_info::<SocketAddr>(),
).await.unwrap();
```

> Đứng sau reverse proxy (Nginx, load balancer) thì IP này là IP của proxy. Khi đó cần đọc header `X-Forwarded-For`.

### Upload file (Multipart)

```rust
// Cargo.toml: axum = { version = "0.8", features = ["multipart"] }
use axum::extract::Multipart;

async fn upload(mut multipart: Multipart) -> Result<String, String> {
    let mut count = 0;
    while let Some(field) = multipart.next_field().await.map_err(|e| e.to_string())? {
        let name = field.name().unwrap_or("").to_string();
        let file_name = field.file_name().map(str::to_string);
        let data = field.bytes().await.map_err(|e| e.to_string())?;
        println!("{name} {file_name:?}: {} bytes", data.len());
        count += 1;
    }
    Ok(format!("Đã nhận {count} field"))
}
```

Mặc định Axum giới hạn body ở **2 MB**. Nới giới hạn bằng `DefaultBodyLimit`:

```rust
use axum::extract::DefaultBodyLimit;

Router::new()
    .route("/upload", post(upload))
    .layer(DefaultBodyLimit::max(50 * 1024 * 1024)); // 50 MB
```

## Extractor tuỳ chọn và xử lý rejection

### Bắt lỗi trích xuất thay vì để Axum trả lỗi mặc định

Bọc extractor trong `Result` để tự quyết định cách xử lý lỗi:

```rust
use axum::extract::rejection::JsonRejection;

async fn create(payload: Result<Json<CreateUser>, JsonRejection>) -> String {
    match payload {
        Ok(Json(u)) => format!("OK {}", u.name),
        Err(e) => format!("Lỗi: {}", e.body_text()),
    }
}
```

Cách làm gọn hơn cho cả ứng dụng (tự viết `Json` có lỗi dạng JSON) nằm ở [bài 07](07-custom-extractor.md).

### `Option<T>`

Từ 0.8, `Option<T>` chỉ dùng được khi `T` implement `OptionalFromRequestParts` (ví dụ `TypedHeader`, `Query`). Trường hợp "thiếu thì `None`" sẽ ra `None`, còn "có nhưng sai định dạng" sẽ trả rejection chứ không bị nuốt thành `None` như trước.

## `#[debug_handler]`: cứu tinh khi lỗi compile

Handler sai thường gây lỗi kiểu `the trait bound fn(...) {handler}: Handler<_, _> is not satisfied`, rất khó hiểu. Thêm macro này để có thông báo rõ ràng:

```rust
// Cargo.toml: axum = { version = "0.8", features = ["macros"] }
use axum::debug_handler;

#[debug_handler]
async fn create(Json(b): Json<Input>, Path(id): Path<u32>) {}
// → lỗi chỉ rõ: Json phải là tham số cuối cùng
```

Nên bật feature `macros` ngay từ đầu.

## Lỗi hay gặp

| Triệu chứng | Nguyên nhân |
| --- | --- |
| `Handler<_, _> is not satisfied` | Extractor đọc body không đứng cuối, kiểu trả về không implement `IntoResponse`, hoặc future không `Send` (giữ `MutexGuard`/`Rc` qua `.await`) |
| 415 Unsupported Media Type | Client không gửi `Content-Type: application/json` |
| 422 Unprocessable Entity | JSON thiếu field hoặc sai kiểu |
| 413 Payload Too Large | Body vượt 2 MB mặc định |

## Bài tập

1. Viết `GET /search?q=...&page=...` với `page` mặc định là 1.
2. Viết `POST /users` nhận JSON và trả lại user có `id`.
3. Viết `GET /whoami` trả IP và User-Agent của client.
4. Thử cố tình đặt `Json` lên đầu, đọc lỗi compile, rồi thêm `#[debug_handler]` để so sánh.
