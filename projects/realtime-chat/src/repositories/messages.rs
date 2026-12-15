use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};

use crate::{auth::UserRef, realtime::events::Message};

#[derive(FromRow)]
struct Row {
    id: i64,
    room_id: i64,
    user_id: i64,
    username: String,
    body: String,
    image_url: Option<String>,
    created_at: DateTime<Utc>,
}

impl From<Row> for Message {
    fn from(r: Row) -> Self {
        Self {
            id: r.id,
            room_id: r.room_id,
            user: UserRef {
                id: r.user_id,
                username: r.username,
            },
            body: r.body,
            image_url: r.image_url,
            created_at: r.created_at,
        }
    }
}

/// INSERT ... SELECT từ room_members: kiểm tra "còn ở trong phòng" và ghi tin trong CÙNG
/// một câu lệnh, nên không lọt tin của người vừa rời phòng. Không phải thành viên → None.
pub async fn insert(
    db: &PgPool,
    room_id: i64,
    user: &UserRef,
    body: &str,
    image_url: Option<&str>,
) -> sqlx::Result<Option<Message>> {
    let row: Option<Row> = sqlx::query_as(
        "INSERT INTO messages (room_id, user_id, body, image_url)
         SELECT room_id, user_id, $3, $4
         FROM room_members
         WHERE room_id = $1 AND user_id = $2
         RETURNING *, $5::text AS username",
    )
    .bind(room_id)
    .bind(user.id)
    .bind(body)
    .bind(image_url)
    .bind(&user.username)
    .fetch_optional(db)
    .await?;
    Ok(row.map(Into::into))
}

/// Keyset pagination: "cho tôi N tin cũ hơn tin có id X".
/// Khác với OFFSET: nhanh như nhau ở mọi độ sâu (nhảy thẳng tới X nhờ index), và không bị
/// lệch trang khi có tin mới chen vào đầu danh sách.
pub async fn before(
    db: &PgPool,
    room_id: i64,
    before: Option<i64>,
    limit: i64,
) -> sqlx::Result<Vec<Message>> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT m.*, u.username
         FROM messages m JOIN users u ON u.id = m.user_id
         WHERE m.room_id = $1 AND ($2::bigint IS NULL OR m.id < $2)
         ORDER BY m.id DESC
         LIMIT $3",
    )
    .bind(room_id)
    .bind(before)
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}
