# 10. Testing

> **Code chạy được của bài này:** [lessons/10-testing](../../lessons/10-testing/tests/api.rs), chạy bằng `cargo test -p lesson-10-testing`. Test với database thật thì xem [projects/blog-api/tests](../../projects/blog-api/tests/posts.rs).

Điểm mạnh của Axum: `Router` là một `Service` của Tower, nên có thể **gọi trực tiếp trong test mà không cần mở cổng mạng**.

## Chuẩn bị

```toml
[dev-dependencies]
tower = { version = "0.5", features = ["util"] }   # để dùng ServiceExt::oneshot
http-body-util = "0.1"
serde_json = "1"
```

Tách việc dựng router ra một hàm để test dùng lại được:

```rust
// src/lib.rs
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(|| async { "OK" }))
        .route("/users", post(create_user))
        .with_state(state)
}

// src/main.rs chỉ gọi my_crate::app(state)
```

## Test cơ bản với `oneshot`

```rust
// tests/api.rs
use axum::{body::Body, http::{Request, StatusCode}};
use http_body_util::BodyExt;
use tower::ServiceExt; // cho .oneshot()

#[tokio::test]
async fn health_ok() {
    let app = my_crate::app(test_state());

    let response = app
        .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body[..], b"OK");
}
```

## Test gửi JSON

```rust
use serde_json::{json, Value};

#[tokio::test]
async fn create_user_returns_201() {
    let app = my_crate::app(test_state());

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/users")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "name": "An", "email": "an@example.com" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::CREATED);

    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["name"], "An");
}
```

## Gửi nhiều request trên cùng một app

`oneshot` tiêu thụ router. Nếu cần gọi nhiều lần, hãy clone (rẻ) hoặc dùng `ready()` + `call()`:

```rust
let app = my_crate::app(state);

let res1 = app.clone().oneshot(req1).await.unwrap();
let res2 = app.clone().oneshot(req2).await.unwrap();
```

## Helper cho gọn

```rust
// tests/common/mod.rs
pub async fn send(app: &Router, req: Request<Body>) -> (StatusCode, Value) {
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

pub fn json_req(method: &str, uri: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}
```

## Test với database: `#[sqlx::test]`

SQLx tự tạo **một database riêng cho từng test**, chạy migration, và xoá sau khi test xong:

```rust
#[sqlx::test]
async fn get_user_not_found(pool: PgPool) {
    let app = my_crate::app(AppState { db: pool });

    let (status, body) = send(
        &app,
        Request::builder().uri("/users/999").body(Body::empty()).unwrap(),
    ).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "NOT_FOUND");
}

// Nạp dữ liệu mẫu từ tests/fixtures/users.sql
#[sqlx::test(fixtures("users"))]
async fn list_users(pool: PgPool) { /* ... */ }
```

Yêu cầu: có biến `DATABASE_URL` trỏ tới một Postgres mà user có quyền tạo database.

## Mock dependency bằng trait

Để unit test tầng service mà không cần DB thật:

```rust
#[cfg_attr(test, mockall::automock)]
pub trait UserRepo: Send + Sync {
    async fn find(&self, id: i64) -> anyhow::Result<Option<User>>;
}

#[derive(Clone)]
pub struct AppState {
    pub users: Arc<dyn UserRepo>,
}
```

> Lưu ý: muốn dùng `Arc<dyn Trait>` với `async fn` trong trait thì trait phải *dyn-compatible*. Hiện tại cách phổ biến vẫn là dùng crate `async-trait` cho các trait này, hoặc dùng generic `AppState<R: UserRepo>` thay cho `dyn`.

Một cách đơn giản không cần `mockall` là tự viết struct giả:

```rust
struct FakeRepo(Vec<User>);

#[async_trait::async_trait]
impl UserRepo for FakeRepo {
    async fn find(&self, id: i64) -> anyhow::Result<Option<User>> {
        Ok(self.0.iter().find(|u| u.id == id).cloned())
    }
}
```

## Test qua mạng thật (end-to-end)

Khi cần test cả `ConnectInfo`, WebSocket, hoặc dùng client HTTP thật:

```rust
#[tokio::test]
async fn e2e() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(); // cổng ngẫu nhiên
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, my_crate::app(test_state())).await.unwrap();
    });

    let res = reqwest::get(format!("http://{addr}/health")).await.unwrap();
    assert_eq!(res.status(), 200);
}
```

Crate `axum-test` cung cấp API tiện hơn nếu bạn muốn.

## Kim tự tháp test gợi ý

| Loại | Phạm vi | Số lượng |
| --- | --- | --- |
| Unit test | Hàm thuần, service với repo giả | Nhiều |
| Integration test | Router + DB thật (`#[sqlx::test]`) | Vừa phải, mỗi endpoint vài case |
| E2E | Qua mạng thật | Ít, chỉ luồng quan trọng |

## Bài tập

1. Viết test cho mọi endpoint của Todo API: case thành công, 404, 422.
2. Viết test `#[sqlx::test]` cho register/login.
3. Đo coverage bằng `cargo llvm-cov`.
