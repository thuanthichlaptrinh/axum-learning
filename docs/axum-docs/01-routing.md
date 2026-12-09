# 01. Routing

## Route cơ bản

```rust
use axum::{routing::{get, post, put, delete}, Router};

let app = Router::new()
    .route("/", get(root))
    .route("/users", get(list_users).post(create_user))
    .route("/users/{id}", get(get_user).put(update_user).delete(delete_user));
```

- Một path có thể gắn **nhiều method** bằng cách nối chuỗi: `get(a).post(b)`.
- Gọi `.route()` hai lần cho cùng một path sẽ **panic** lúc khởi động. Hãy gộp lại bằng cách nối method như trên.
- Method không được khai báo sẽ tự động trả về `405 Method Not Allowed`.

Các hàm có sẵn: `get`, `post`, `put`, `patch`, `delete`, `head`, `options`, `trace`, `any` (mọi method).

## Tham số trong path

```rust
.route("/users/{id}", get(get_user))                  // /users/42
.route("/users/{user_id}/posts/{post_id}", get(post)) // nhiều tham số
.route("/files/{*path}", get(serve_file))             // wildcard: /files/a/b/c.txt
```

Giá trị được lấy ra bằng extractor `Path`, xem [bài 02](02-handler-extractor.md#path).

> Từ Axum 0.8, cú pháp là `{id}`. Cú pháp cũ `:id` sẽ gây panic với thông báo hướng dẫn đổi.

## Nhóm route: `nest`

`nest` gắn cả một router con vào dưới một tiền tố:

```rust
fn user_routes() -> Router {
    Router::new()
        .route("/", get(list_users).post(create_user))   // /api/users
        .route("/{id}", get(get_user))                    // /api/users/{id}
}

fn post_routes() -> Router {
    Router::new().route("/", get(list_posts))             // /api/posts
}

let app = Router::new()
    .nest("/api/users", user_routes())
    .nest("/api/posts", post_routes());
```

Đây là cách tổ chức code phổ biến nhất: mỗi module (`users.rs`, `posts.rs`) export một hàm `routes()`.

## Gộp router: `merge`

`merge` gộp hai router ngang hàng, không thêm tiền tố:

```rust
let app = Router::new()
    .merge(user_routes())
    .merge(health_routes());
```

| | `nest` | `merge` |
| --- | --- | --- |
| Thêm tiền tố path | Có | Không |
| Dùng khi | Tách theo nhóm API (`/api/v1`) | Ghép các module ngang hàng |

## Fallback (404)

```rust
use axum::{http::StatusCode, response::IntoResponse};

async fn not_found() -> impl IntoResponse {
    (StatusCode::NOT_FOUND, "Không tìm thấy trang")
}

let app = Router::new()
    .route("/", get(root))
    .fallback(not_found);
```

## Phục vụ một Service của Tower

Ví dụ phục vụ file tĩnh bằng `tower-http`:

```rust
use tower_http::services::ServeDir;

let app = Router::new()
    .route("/api/hello", get(hello))
    .nest_service("/static", ServeDir::new("public"));
// GET /static/logo.png → đọc file public/logo.png
```

Dùng `route_service` / `nest_service` khi thứ cần gắn là một `Service` chứ không phải handler.

## Tổ chức thư mục gợi ý

```
src/
├── main.rs          // khởi tạo, gọi app::router()
├── app.rs           // ghép các router con
└── routes/
    ├── mod.rs
    ├── users.rs     // pub fn routes() -> Router<AppState>
    └── posts.rs
```

```rust
// app.rs
pub fn router(state: AppState) -> Router {
    Router::new()
        .nest("/api/users", routes::users::routes())
        .nest("/api/posts", routes::posts::routes())
        .fallback(not_found)
        .with_state(state)
}
```

(`Router<AppState>` và `with_state` được giải thích ở [bài 04](04-state.md).)

## Lỗi hay gặp

- **Panic "Overlapping method route"**: khai báo cùng path và method hai lần.
- **Panic về `:id`**: đang dùng cú pháp cũ, đổi sang `{id}`.
- **`/users` và `/users/` khác nhau**: Axum không tự bỏ dấu `/` cuối. Nếu cần, dùng `NormalizePathLayer` của `tower-http`.

## Bài tập

1. Tạo router `/api/v1` gồm `/users` và `/products`, mỗi nhóm đặt trong một file riêng.
2. Thêm fallback trả JSON `{"error": "not found"}`.
3. Phục vụ thư mục `public/` tại `/`.
