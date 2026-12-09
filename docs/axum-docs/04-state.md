# 04. State: chia sẻ dữ liệu giữa các handler

Connection pool tới DB, cấu hình, cache... cần được dùng chung giữa mọi request. Axum dùng **`State`** cho việc này.

## Cách dùng cơ bản

```rust
use axum::{extract::State, routing::get, Router};
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
    app_name: String,
    db: sqlx::PgPool,  // PgPool bên trong đã là Arc, clone rất rẻ
}

#[tokio::main]
async fn main() {
    let state = AppState { app_name: "demo".into(), db: /* ... */ };

    let app = Router::new()
        .route("/", get(handler))
        .with_state(state);   // gắn state vào router

    // ...
}

async fn handler(State(state): State<AppState>) -> String {
    state.app_name.clone()
}
```

**Yêu cầu:** state phải implement `Clone`, vì Axum clone state cho mỗi request. Vậy nên:

- Bọc dữ liệu lớn trong `Arc` để clone chỉ tăng bộ đếm tham chiếu.
- Các kiểu như `PgPool`, `reqwest::Client` bên trong đã dùng `Arc`, clone trực tiếp được.

```rust
#[derive(Clone)]
struct AppState {
    inner: Arc<Inner>,
}

struct Inner {
    config: Config,
    db: PgPool,
}
```

## State có thể thay đổi: `Mutex` / `RwLock`

State mặc định chỉ đọc. Muốn sửa thì cần cơ chế khoá:

```rust
use std::{collections::HashMap, sync::{Arc, RwLock}};

#[derive(Clone, Default)]
struct AppState {
    todos: Arc<RwLock<HashMap<u64, Todo>>>,
}

async fn list(State(s): State<AppState>) -> Json<Vec<Todo>> {
    let todos = s.todos.read().unwrap();
    Json(todos.values().cloned().collect())
}

async fn create(State(s): State<AppState>, Json(t): Json<Todo>) -> StatusCode {
    s.todos.write().unwrap().insert(t.id, t);
    StatusCode::CREATED
}
```

### `std::sync::Mutex` hay `tokio::sync::Mutex`?

| | `std::sync::Mutex` / `RwLock` | `tokio::sync::Mutex` / `RwLock` |
| --- | --- | --- |
| Nhanh hơn | ✅ | |
| Được giữ khoá qua `.await` | ❌ (future không `Send`, lỗi compile) | ✅ |
| Dùng khi | Thao tác nhanh, không có `.await` trong lúc giữ khoá | Phải `.await` trong lúc giữ khoá |

Khuyến nghị: **ưu tiên `std::sync`**, khoá trong phạm vi ngắn nhất có thể. Nếu cần `.await`, sao chép dữ liệu ra ngoài rồi thả khoá trước:

```rust
// ❌ Lỗi compile: guard sống qua .await
let guard = s.data.lock().unwrap();
do_io().await;

// ✅ Thả khoá trước khi await
let value = { s.data.lock().unwrap().clone() };
do_io_with(value).await;
```

Với dữ liệu có ghi đồng thời nhiều, có thể cân nhắc `dashmap`.

## Router con và kiểu `Router<S>`

`Router<S>` nghĩa là "router **còn thiếu** state kiểu `S`". Gọi `.with_state(s)` thì nó trở thành `Router<()>`, tức đã đủ và chạy được.

```rust
// routes/users.rs: router con chưa có state
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list_users))
        .route("/{id}", get(get_user))
}

// app.rs: chỉ gọi with_state một lần ở ngoài cùng
pub fn app(state: AppState) -> Router {
    Router::new()
        .nest("/users", users::routes())
        .with_state(state)
}
```

## Substate với `FromRef`

Handler chỉ cần một phần của state thì có thể lấy riêng phần đó:

```rust
use axum::extract::FromRef;

#[derive(Clone, FromRef)]   // cần feature "macros"
struct AppState {
    db: PgPool,
    config: Arc<Config>,
}

// Chỉ lấy PgPool
async fn handler(State(db): State<PgPool>) { /* ... */ }
```

Cách này giúp handler chỉ phụ thuộc thứ nó cần, dễ test và dễ tái sử dụng hơn.

## `State` hay `Extension`?

| | `State` | `Extension` |
| --- | --- | --- |
| Kiểm tra lúc compile | ✅ Quên `with_state` là lỗi compile | ❌ Quên thì lỗi 500 lúc runtime |
| Dùng cho | Dữ liệu toàn ứng dụng (DB, config) | Dữ liệu theo từng request do middleware gắn vào (user hiện tại) |

Khuyến nghị: dùng **`State`** cho dữ liệu chung. Chỉ dùng `Extension` để truyền dữ liệu từ middleware xuống handler.

## Bài tập

1. Viết Todo API CRUD đầy đủ với `Arc<RwLock<HashMap<u64, Todo>>>`, sinh id bằng `AtomicU64`.
2. Tách thành `routes/todos.rs` trả về `Router<AppState>`.
3. Thêm `Config` vào state và lấy riêng bằng `FromRef`.
