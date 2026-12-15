//! Bài 08: Database với SQLx. Xem docs/axum-docs/08-database-sqlx.md
//!
//! Chuẩn bị (chạy ở thư mục gốc của repo, cần bật Docker Desktop):
//!   docker compose up -d --wait
//! Chạy:  cargo run -p lesson-08-database
//! Thử:
//!   curl localhost:3000/accounts
//!   curl -i localhost:3000/accounts/99      (404)
//!   curl -i -X POST localhost:3000/accounts -H 'content-type: application/json' -d '{"owner":"Chi","balance":10}'
//!   curl -i -X POST localhost:3000/accounts -H 'content-type: application/json' -d '{"owner":"An","balance":10}'    (409, trùng tên)
//!   curl -i -X POST localhost:3000/transfer -H 'content-type: application/json' -d '{"from":1,"to":2,"amount":30}'
//!   curl -i -X POST localhost:3000/transfer -H 'content-type: application/json' -d '{"from":1,"to":2,"amount":9999}'   (422, không đủ tiền)
//!   curl -i -X POST localhost:3000/transfer -H 'content-type: application/json' -d '{"from":1,"to":99,"amount":10}'    (404, và tiền của 1 KHÔNG bị trừ)
//!
//! Tắt server rồi chạy lại: dữ liệu vẫn còn, khác với Todo API lưu trong bộ nhớ.

use std::time::Duration;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgPool, postgres::PgPoolOptions};

const DEFAULT_DATABASE_URL: &str = "postgres://app:app@localhost:55432/lessons";

// ---------- Model ----------

/// FromRow: SQLx tự ghép cột cùng tên vào field
#[derive(Serialize, FromRow)]
struct Account {
    id: i64, // BIGINT của Postgres ↔ i64 của Rust
    owner: String,
    balance: i64,
    created_at: DateTime<Utc>, // TIMESTAMPTZ ↔ DateTime<Utc>
}

#[derive(Deserialize)]
struct CreateAccount {
    owner: String,
    balance: i64,
}

#[derive(Deserialize)]
struct Transfer {
    from: i64,
    to: i64,
    amount: i64,
}

// ---------- Lỗi ----------

#[derive(Debug, thiserror::Error)]
enum AppError {
    #[error("Không tìm thấy tài khoản {0}")]
    NotFound(i64),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            Self::NotFound(_) => (StatusCode::NOT_FOUND, self.to_string()),
            Self::Conflict(_) => (StatusCode::CONFLICT, self.to_string()),
            Self::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, self.to_string()),
            Self::Database(e) => {
                tracing::error!("lỗi database: {e:?}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Lỗi hệ thống".into())
            }
        };
        (status, Json(json!({ "error": { "message": message } }))).into_response()
    }
}

type AppResult<T> = Result<T, AppError>;

// ---------- Handler ----------

/// fetch_all → Vec<T>
async fn list(State(db): State<PgPool>) -> AppResult<Json<Vec<Account>>> {
    let accounts = sqlx::query_as::<_, Account>("SELECT * FROM accounts ORDER BY id")
        .fetch_all(&db)
        .await?; // sqlx::Error → AppError::Database nhờ #[from]
    Ok(Json(accounts))
}

/// fetch_optional → Option<T>: không có dòng nào thì None, không phải lỗi
async fn get_one(State(db): State<PgPool>, Path(id): Path<i64>) -> AppResult<Json<Account>> {
    sqlx::query_as::<_, Account>("SELECT * FROM accounts WHERE id = $1")
        // Luôn truyền giá trị qua bind(). ĐỪNG ghép chuỗi bằng format! → SQL injection
        .bind(id)
        .fetch_optional(&db)
        .await?
        .map(Json)
        .ok_or(AppError::NotFound(id))
}

/// INSERT ... RETURNING: vừa thêm vừa lấy lại dòng mới trong một câu SQL
async fn create(
    State(db): State<PgPool>,
    Json(input): Json<CreateAccount>,
) -> AppResult<(StatusCode, Json<Account>)> {
    if input.owner.trim().is_empty() || input.balance < 0 {
        return Err(AppError::Invalid(
            "owner không được trống, balance không được âm".into(),
        ));
    }

    let account = sqlx::query_as::<_, Account>(
        "INSERT INTO accounts (owner, balance) VALUES ($1, $2) RETURNING *",
    )
    .bind(input.owner.trim())
    .bind(input.balance)
    .fetch_one(&db)
    .await
    .map_err(|e| match &e {
        // Để DB phát hiện trùng thay vì tự SELECT kiểm tra trước: hai request
        // cùng lúc có thể cùng thấy "chưa tồn tại", nhưng UNIQUE thì không sót.
        sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
            AppError::Conflict(format!("Tài khoản {} đã tồn tại", input.owner.trim()))
        }
        _ => AppError::Database(e),
    })?;
    Ok((StatusCode::CREATED, Json(account)))
}

/// Transaction: hoặc CẢ HAI lệnh UPDATE thành công, hoặc KHÔNG lệnh nào.
async fn transfer(State(db): State<PgPool>, Json(t): Json<Transfer>) -> AppResult<StatusCode> {
    if t.amount <= 0 {
        return Err(AppError::Invalid("Số tiền phải lớn hơn 0".into()));
    }
    if t.from == t.to {
        return Err(AppError::Invalid("Không thể chuyển cho chính mình".into()));
    }

    let mut tx = db.begin().await?;

    // Khoá cả hai dòng (FOR UPDATE), luôn theo thứ tự id.
    // Nếu mỗi request khoá theo thứ tự khác nhau thì A→B và B→A
    // chạy cùng lúc sẽ chờ nhau mãi (deadlock).
    let accounts = sqlx::query_as::<_, Account>(
        "SELECT * FROM accounts WHERE id = $1 OR id = $2 ORDER BY id FOR UPDATE",
    )
    .bind(t.from)
    .bind(t.to)
    .fetch_all(&mut *tx) // trong transaction thì dùng &mut *tx thay cho &db
    .await?;

    let find = |id| {
        accounts
            .iter()
            .find(|a| a.id == id)
            .ok_or(AppError::NotFound(id))
    };
    let from = find(t.from)?; // return sớm → tx bị drop → tự ROLLBACK
    find(t.to)?;

    if from.balance < t.amount {
        return Err(AppError::Invalid("Số dư không đủ".into()));
    }

    sqlx::query("UPDATE accounts SET balance = balance - $1 WHERE id = $2")
        .bind(t.amount)
        .bind(t.from)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE accounts SET balance = balance + $1 WHERE id = $2")
        .bind(t.amount)
        .bind(t.to)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?; // chỉ từ đây thay đổi mới có hiệu lực
    Ok(StatusCode::NO_CONTENT)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.into());

    // Pool giữ sẵn một số kết nối để dùng lại, vì mở kết nối mới rất tốn thời gian.
    // PgPool clone rẻ (bên trong là Arc) nên đặt thẳng vào state.
    let db = PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(3))
        .connect(&url)
        .await
        .map_err(|e| {
            anyhow::anyhow!("không kết nối được Postgres, đã `docker compose up -d` chưa? ({e})")
        })?;

    // Nhúng các file trong ./migrations vào binary lúc compile, chạy file nào chưa chạy
    sqlx::migrate!().run(&db).await?;

    let app = Router::new()
        .route("/accounts", get(list).post(create))
        .route("/accounts/{id}", get(get_one))
        .route("/transfer", post(transfer))
        .with_state(db);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    println!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app).await?;
    Ok(())
}

// BÀI TẬP:
// 1. Thêm DELETE /accounts/{id}: dùng `.execute()` và `rows_affected()` để biết có xoá được không.
// 2. Thêm migration 0002 tạo bảng `transfers` (from_id, to_id, amount, created_at),
//    ghi lại lịch sử trong CÙNG transaction với hai lệnh UPDATE.
// 3. Ngay sau lệnh UPDATE đầu tiên, thêm một lỗi giả (`return Err(...)`) rồi xem số dư
//    có bị trừ không. Sau đó thử lại khi không dùng transaction.
