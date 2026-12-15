use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use crate::auth::UserRef;

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Room {
    pub id: i64,
    pub name: String,
    pub created_at: DateTime<Utc>,
    /// Người đang hỏi có ở trong phòng này không
    pub joined: bool,
}

/// Tạo phòng và cho người tạo vào luôn. Transaction: không thể có phòng mà người tạo đứng ngoài.
pub async fn create(db: &PgPool, name: &str, user_id: i64) -> sqlx::Result<Room> {
    let mut tx = db.begin().await?;
    let room: Room =
        sqlx::query_as("INSERT INTO rooms (name) VALUES ($1) RETURNING *, true AS joined")
            .bind(name)
            .fetch_one(&mut *tx)
            .await?;
    sqlx::query("INSERT INTO room_members (room_id, user_id) VALUES ($1, $2)")
        .bind(room.id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(room)
}

pub async fn list(db: &PgPool, user_id: i64) -> sqlx::Result<Vec<Room>> {
    sqlx::query_as(
        "SELECT r.*, EXISTS (
             SELECT 1 FROM room_members m WHERE m.room_id = r.id AND m.user_id = $1
         ) AS joined
         FROM rooms r
         ORDER BY r.name
         LIMIT 200",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

pub async fn exists(db: &PgPool, room_id: i64) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM rooms WHERE id = $1)")
        .bind(room_id)
        .fetch_one(db)
        .await
}

/// ON CONFLICT DO NOTHING: vào phòng lần thứ hai cũng không sao (idempotent)
pub async fn join(db: &PgPool, room_id: i64, user_id: i64) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO room_members (room_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(room_id)
    .bind(user_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn leave(db: &PgPool, room_id: i64, user_id: i64) -> sqlx::Result<bool> {
    let result = sqlx::query("DELETE FROM room_members WHERE room_id = $1 AND user_id = $2")
        .bind(room_id)
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn is_member(db: &PgPool, room_id: i64, user_id: i64) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM room_members WHERE room_id = $1 AND user_id = $2)",
    )
    .bind(room_id)
    .bind(user_id)
    .fetch_one(db)
    .await
}

/// Trong danh sách username này, ai đang ở trong phòng?
pub async fn members_named(
    db: &PgPool,
    room_id: i64,
    usernames: &[String],
) -> sqlx::Result<Vec<UserRef>> {
    sqlx::query_as(
        "SELECT u.id, u.username
         FROM users u JOIN room_members m ON m.user_id = u.id
         WHERE m.room_id = $1 AND u.username = ANY($2)",
    )
    .bind(room_id)
    .bind(usernames)
    .fetch_all(db)
    .await
}
