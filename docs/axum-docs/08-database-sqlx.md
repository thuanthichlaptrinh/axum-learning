# 08. Database với SQLx

> **Code chạy được của bài này:** [lessons/08-database](../../lessons/08-database/src/main.rs), chạy bằng `cargo run -p lesson-08-database`.

[SQLx](https://github.com/launchbadge/sqlx) là thư viện SQL async, **không phải ORM**: bạn tự viết SQL, còn SQLx có thể **kiểm tra câu SQL lúc compile** với database thật.

## Cài đặt

```toml
sqlx = { version = "0.9", features = ["runtime-tokio", "tls-rustls", "postgres", "macros", "migrate", "chrono", "uuid"] }
chrono = { version = "0.4", features = ["serde"] }
uuid = { version = "1", features = ["serde", "v4"] }
dotenvy = "0.15"
```

```bash
cargo install sqlx-cli --no-default-features --features rustls,postgres
```

Chạy Postgres bằng Docker:

```yaml
# docker-compose.yml
services:
  db:
    image: postgres:17
    environment:
      POSTGRES_USER: app
      POSTGRES_PASSWORD: app
      POSTGRES_DB: app
    ports: ["55432:5432"]   # 55432 ở máy thật, tránh đụng Postgres khác đang dùng 5432
```

Repo này có sẵn [docker-compose.yml](../../docker-compose.yml) ở thư mục gốc, chỉ cần chạy `docker compose up -d --wait`.

```bash
# .env
DATABASE_URL=postgres://app:app@localhost:55432/app
```

## Migration

```bash
sqlx migrate add create_users      # tạo migrations/<timestamp>_create_users.sql
```

```sql
-- migrations/xxxx_create_users.sql
CREATE TABLE users (
    id          BIGSERIAL PRIMARY KEY,
    email       TEXT NOT NULL UNIQUE,
    name        TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

```bash
sqlx migrate run
```

Hoặc chạy migration ngay khi app khởi động:

```rust
sqlx::migrate!("./migrations").run(&pool).await?;
```

## Tạo connection pool và gắn vào state

```rust
use sqlx::postgres::PgPoolOptions;
use std::time::Duration;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL")?;

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        .connect(&url)
        .await?;

    sqlx::migrate!().run(&pool).await?;

    let app = Router::new()
        .nest("/users", users::routes())
        .with_state(AppState { db: pool });

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    axum::serve(listener, app).await?;
    Ok(())
}
```

`PgPool` có thể clone rẻ (bên trong là `Arc`), nên đặt thẳng vào state.

## Truy vấn

### Model

```rust
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Serialize, FromRow)]
pub struct User {
    pub id: i64,
    pub email: String,
    pub name: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize)]
pub struct CreateUser {
    pub email: String,
    pub name: String,
}
```

### Hai kiểu viết query

```rust
// 1. Hàm thường: kiểm tra lúc runtime, không cần DB khi compile
let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
    .bind(id)
    .fetch_one(&pool)
    .await?;

// 2. Macro: kiểm tra SQL và kiểu dữ liệu lúc compile (cần DATABASE_URL hoặc offline mode)
let user = sqlx::query_as!(User, "SELECT id, email, name, created_at FROM users WHERE id = $1", id)
    .fetch_one(&pool)
    .await?;
```

> Code trong repo này dùng **kiểu 1**, để `cargo build` chạy được cả khi chưa bật Postgres. Đổi lại, viết sai SQL chỉ phát hiện khi chạy, nên phải có test cho từng câu query.
>
> Từ SQLx 0.9, câu SQL phải là chuỗi cố định (`&'static str`). Truyền `String` ghép bằng `format!` sẽ **không compile**, nhờ đó khó mắc lỗi SQL injection hơn.

| Hàm `fetch_*` | Trả về |
| --- | --- |
| `fetch_one` | `T`, lỗi `RowNotFound` nếu không có dòng nào |
| `fetch_optional` | `Option<T>` |
| `fetch_all` | `Vec<T>` |
| `fetch` | Stream, dùng cho dữ liệu lớn |
| `execute` | Số dòng bị ảnh hưởng (INSERT/UPDATE/DELETE) |

### CRUD đầy đủ

```rust
// routes/users.rs
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(get_one).delete(remove))
}

async fn list(State(db): State<PgPool>) -> AppResult<Json<Vec<User>>> {
    let users = sqlx::query_as::<_, User>("SELECT * FROM users ORDER BY id")
        .fetch_all(&db)
        .await?;
    Ok(Json(users))
}

async fn get_one(State(db): State<PgPool>, Path(id): Path<i64>) -> AppResult<Json<User>> {
    sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(id)
        .fetch_optional(&db)
        .await?
        .map(Json)
        .ok_or_else(|| AppError::NotFound(format!("user {id}")))
}

async fn create(
    State(db): State<PgPool>,
    Json(input): Json<CreateUser>,
) -> AppResult<(StatusCode, Json<User>)> {
    let user = sqlx::query_as::<_, User>(
        "INSERT INTO users (email, name) VALUES ($1, $2) RETURNING *",
    )
    .bind(&input.email)
    .bind(&input.name)
    .fetch_one(&db)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
            AppError::Conflict("Email đã tồn tại".into())
        }
        _ => e.into(),
    })?;
    Ok((StatusCode::CREATED, Json(user)))
}

async fn remove(State(db): State<PgPool>, Path(id): Path<i64>) -> AppResult<StatusCode> {
    let result = sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(id)
        .execute(&db)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("user {id}")));
    }
    Ok(StatusCode::NO_CONTENT)
}
```

> Luôn dùng `$1, $2` kèm `.bind()`. **Không bao giờ** dùng `format!` để ghép giá trị vào SQL, vì sẽ bị SQL injection.

## Transaction

```rust
async fn transfer(State(db): State<PgPool>, Json(t): Json<Transfer>) -> AppResult<StatusCode> {
    let mut tx = db.begin().await?;

    sqlx::query("UPDATE accounts SET balance = balance - $1 WHERE id = $2")
        .bind(t.amount).bind(t.from)
        .execute(&mut *tx).await?;

    sqlx::query("UPDATE accounts SET balance = balance + $1 WHERE id = $2")
        .bind(t.amount).bind(t.to)
        .execute(&mut *tx).await?;

    tx.commit().await?;   // nếu return sớm vì lỗi, tx bị drop → tự động rollback
    Ok(StatusCode::OK)
}
```

## Phân trang

```rust
async fn list(State(db): State<PgPool>, p: Pagination) -> AppResult<Json<Vec<User>>> {
    let offset = (p.page - 1) * p.limit;
    let users = sqlx::query_as::<_, User>("SELECT * FROM users ORDER BY id LIMIT $1 OFFSET $2")
        .bind(p.limit as i64)
        .bind(offset as i64)
        .fetch_all(&db)
        .await?;
    Ok(Json(users))
}
```

Với bảng rất lớn, OFFSET chậm dần. Khi đó dùng **keyset pagination** (`WHERE id > $last_id ORDER BY id LIMIT $n`).

## Offline mode (cho CI/Docker)

Macro `query!` cần DB lúc compile. Để build ở nơi không có DB:

```bash
cargo sqlx prepare        # tạo thư mục .sqlx/ chứa metadata, commit vào git
SQLX_OFFLINE=true cargo build
```

## Tách tầng repository

Không nên để SQL nằm rải rác trong handler. Hãy gom về một tầng riêng:

```rust
// repositories/user_repo.rs
pub struct UserRepo;

impl UserRepo {
    pub async fn find_by_id(db: &PgPool, id: i64) -> sqlx::Result<Option<User>> {
        sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await
    }
}
```

Muốn mock được khi test thì dùng trait. Xem phần kiến trúc ở [bài 12](12-production.md#9-kiến-trúc-phân-tầng).

## Các lựa chọn khác

| Thư viện | Kiểu | Ghi chú |
| --- | --- | --- |
| **SQLx** | SQL thuần, kiểm tra lúc compile | Phổ biến nhất với Axum |
| SeaORM | ORM async (dựa trên SQLx) | Giống ORM bên Node/Java, có entity và relation |
| Diesel | ORM/query builder | Kiểu an toàn rất mạnh. Bản gốc là sync, dùng `diesel-async` cho async |

## Bài tập

1. Chuyển Todo API sang Postgres bằng SQLx.
2. Thêm bảng `posts` có khoá ngoại `user_id`, viết `GET /users/{id}/posts`.
3. Viết API chuyển tiền giữa 2 tài khoản dùng transaction, rollback nếu số dư âm.
