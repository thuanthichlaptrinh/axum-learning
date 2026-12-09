# 99. Cheatsheet và lỗi thường gặp

## Khung project tối thiểu

```rust
use axum::{extract::{Path, Query, State}, http::StatusCode, routing::get, Json, Router};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone)]
struct AppState { /* db, config ... */ }

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let state = AppState {};
    let app = Router::new()
        .route("/", get(|| async { "OK" }))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
```

## Routing

```rust
Router::new()
    .route("/items", get(list).post(create))
    .route("/items/{id}", get(read).put(update).delete(remove))
    .route("/files/{*path}", get(file))
    .nest("/api/v1", api_routes())
    .merge(other_routes())
    .nest_service("/static", ServeDir::new("public"))
    .fallback(not_found)
    .layer(TraceLayer::new_for_http())
    .with_state(state)
```

## Extractor

```rust
Path(id): Path<u64>
Path((a, b)): Path<(u64, String)>
Query(q): Query<MyQuery>
Json(body): Json<MyBody>          // body: phải đứng cuối
Form(f): Form<MyForm>             // body
State(s): State<AppState>
Extension(u): Extension<User>
headers: HeaderMap
method: Method
uri: Uri
ConnectInfo(addr): ConnectInfo<SocketAddr>
body: String / Bytes              // body
req: Request                      // body
mut mp: Multipart                 // body
ws: WebSocketUpgrade
Result<Json<T>, JsonRejection>    // tự xử lý lỗi
```

## Response

```rust
"text"                                       // 200 text/plain
Json(value)                                  // 200 application/json
Html("<h1>hi</h1>")
StatusCode::NO_CONTENT
(StatusCode::CREATED, Json(v))
(StatusCode::OK, [(header::X, "v")], body)
Redirect::to("/")
Result<T, AppError>
impl IntoResponse
x.into_response()                            // khi các nhánh khác kiểu
```

## Middleware

```rust
// Hàm
async fn mw(req: Request, next: Next) -> Response { next.run(req).await }
.layer(middleware::from_fn(mw))
.layer(middleware::from_fn_with_state(state.clone(), mw_with_state))
.route_layer(...)                             // chỉ áp dụng cho route đã khai báo trước đó

// Thứ tự: .layer() gọi sau thì nằm ngoài hơn (chạy trước)
//        ServiceBuilder: trên cùng chạy trước
```

## Feature flags hay cần bật

| Crate | Feature | Để dùng |
| --- | --- | --- |
| `axum` | `macros` | `#[debug_handler]`, `#[derive(FromRef, FromRequest)]` |
| `axum` | `ws` | WebSocket |
| `axum` | `multipart` | Upload file |
| `axum-extra` | `typed-header` | `TypedHeader` |
| `axum-extra` | `cookie` | `CookieJar` |
| `tower` | `util` | `ServiceExt::oneshot` trong test |
| `tower-http` | `trace`, `cors`, `timeout`, `fs`, `compression-gzip`, `request-id`, `limit`, `catch-panic` | Middleware tương ứng |
| `tokio` | `full` | Mọi thứ (dễ nhất khi học) |

## Lỗi thường gặp

### Lỗi compile

| Thông báo | Nguyên nhân | Cách sửa |
| --- | --- | --- |
| `the trait bound fn(..) {handler}: Handler<_, _> is not satisfied` | Sai chữ ký handler | Thêm `#[debug_handler]` để biết chính xác lỗi |
| (sau `#[debug_handler]`) `Json<_> consumes the request body...` | Extractor đọc body không đứng cuối | Chuyển `Json`/`Form`/`String` xuống cuối |
| `future cannot be sent between threads safely` | Giữ `MutexGuard` (std) hoặc `Rc`/`RefCell` qua `.await` | Thả guard trước `.await` (đặt trong `{ }`), dùng `Arc` thay cho `Rc` |
| `the trait Clone is not implemented for AppState` | State thiếu `Clone` | `#[derive(Clone)]`, bọc phần không clone được trong `Arc` |
| `expected Router<()>, found Router<AppState>` | Chưa gọi `.with_state(state)` | Gọi `.with_state` ở router ngoài cùng |
| `IntoResponse is not implemented for ...` | Kiểu trả về không phải response | Bọc trong `Json(...)` hoặc implement `IntoResponse` |
| `` `?` couldn't convert the error to `AppError` `` | Thiếu `From<E> for AppError` | Thêm `#[from]` vào biến thể hoặc dùng `.map_err(...)` |
| Lỗi liên quan `async_trait` khi tự viết extractor | Dùng code mẫu của 0.7 | Axum 0.8: bỏ `#[async_trait]`, viết `async fn` trực tiếp |

### Lỗi runtime

| Hiện tượng | Nguyên nhân | Cách sửa |
| --- | --- | --- |
| Panic khi khởi động, báo path chứa `:` | Cú pháp cũ `/:id` | Đổi thành `/{id}` |
| Panic `Overlapping method route` | Khai báo trùng path + method | Gộp: `get(a).post(b)` |
| 415 Unsupported Media Type | Thiếu `Content-Type: application/json` | Client thêm header |
| 422 Unprocessable Entity | JSON thiếu field hoặc sai kiểu | Sửa input, hoặc dùng `Option`/`#[serde(default)]` |
| 413 Payload Too Large | Body > 2 MB | `DefaultBodyLimit::max(...)` |
| 500 `Missing request extension` | Handler dùng `Extension<T>` nhưng middleware chưa gắn | Kiểm tra thứ tự layer, hoặc chuyển sang `State` |
| 405 Method Not Allowed | Path đúng nhưng method chưa khai báo | Thêm method vào route |
| Lỗi CORS trên trình duyệt | Thiếu `CorsLayer` hoặc cấu hình sai | Thêm `CorsLayer`, cho phép đúng origin/method/header |
| Server chậm bất thường dưới tải | Tác vụ nặng chặn runtime | `spawn_blocking`, kiểm tra bằng `tokio-console` |
| `PoolTimedOut` của SQLx | Hết connection trong pool | Tăng `max_connections`, kiểm tra transaction bị treo |

## Lệnh hay dùng

```bash
cargo watch -x run                 # tự reload
RUST_LOG=debug cargo run           # bật log chi tiết
cargo clippy -- -D warnings        # lint
cargo test                         # chạy test
sqlx migrate add <ten>             # tạo migration
sqlx migrate run                   # chạy migration
cargo sqlx prepare                 # chuẩn bị offline mode
oha -z 10s -c 50 http://localhost:3000/   # load test
```
