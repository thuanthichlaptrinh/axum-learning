use sqlx::PgPool;

use crate::{extract::Pagination, models::comment::Comment};

pub async fn insert(
    db: &PgPool,
    post_id: i64,
    author_id: i64,
    body: &str,
) -> sqlx::Result<Comment> {
    sqlx::query_as(
        "WITH c AS (
             INSERT INTO comments (post_id, author_id, body)
             VALUES ($1, $2, $3)
             RETURNING *
         )
         SELECT c.*, u.name AS author_name
         FROM c JOIN users u ON u.id = c.author_id",
    )
    .bind(post_id)
    .bind(author_id)
    .bind(body)
    .fetch_one(db)
    .await
}

/// Bình luận cũ nhất trước
pub async fn list(db: &PgPool, post_id: i64, pagination: Pagination) -> sqlx::Result<Vec<Comment>> {
    sqlx::query_as(
        "SELECT c.*, u.name AS author_name
         FROM comments c JOIN users u ON u.id = c.author_id
         WHERE c.post_id = $1
         ORDER BY c.id
         LIMIT $2 OFFSET $3",
    )
    .bind(post_id)
    .bind(i64::from(pagination.limit))
    .bind(pagination.offset())
    .fetch_all(db)
    .await
}

pub async fn count(db: &PgPool, post_id: i64) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM comments WHERE post_id = $1")
        .bind(post_id)
        .fetch_one(db)
        .await
}

/// Những ai liên quan tới bình luận, dùng để kiểm tra quyền xoá
#[derive(sqlx::FromRow)]
pub struct CommentOwners {
    pub comment_author_id: i64,
    pub post_author_id: i64,
}

pub async fn find_owners(db: &PgPool, id: i64) -> sqlx::Result<Option<CommentOwners>> {
    sqlx::query_as(
        "SELECT c.author_id AS comment_author_id, p.author_id AS post_author_id
         FROM comments c JOIN posts p ON p.id = c.post_id
         WHERE c.id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn delete(db: &PgPool, id: i64) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM comments WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}
