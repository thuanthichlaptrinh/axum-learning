use sqlx::PgPool;

use crate::{
    extract::Pagination,
    models::post::{Post, UpdatePost},
};

/// `WITH ... AS (INSERT ... RETURNING *)` (gọi là CTE): chèn xong, lấy ngay dòng vừa chèn
/// để JOIN với users, tất cả trong một câu SQL.
pub async fn insert(
    db: &PgPool,
    author_id: i64,
    slug: &str,
    title: &str,
    body: &str,
) -> sqlx::Result<Post> {
    sqlx::query_as(
        "WITH p AS (
             INSERT INTO posts (author_id, slug, title, body)
             VALUES ($1, $2, $3, $4)
             RETURNING *
         )
         SELECT p.*, u.name AS author_name
         FROM p JOIN users u ON u.id = p.author_id",
    )
    .bind(author_id)
    .bind(slug)
    .bind(title)
    .bind(body)
    .fetch_one(db)
    .await
}

pub async fn find_by_slug(db: &PgPool, slug: &str) -> sqlx::Result<Option<Post>> {
    sqlx::query_as(
        "SELECT p.*, u.name AS author_name
         FROM posts p JOIN users u ON u.id = p.author_id
         WHERE p.slug = $1",
    )
    .bind(slug)
    .fetch_optional(db)
    .await
}

/// JOIN lấy luôn tên tác giả. Nếu lấy 10 bài rồi query tên cho từng bài
/// thì tốn 1 + 10 câu SQL, đó là lỗi "N+1 query" kinh điển.
pub async fn list(
    db: &PgPool,
    author_id: Option<i64>,
    pagination: Pagination,
) -> sqlx::Result<Vec<Post>> {
    sqlx::query_as(
        "SELECT p.*, u.name AS author_name
         FROM posts p JOIN users u ON u.id = p.author_id
         -- $1 là NULL (không lọc) thì điều kiện luôn đúng
         WHERE ($1::bigint IS NULL OR p.author_id = $1)
         -- thêm id để thứ tự luôn cố định khi hai bài trùng created_at
         ORDER BY p.created_at DESC, p.id DESC
         LIMIT $2 OFFSET $3",
    )
    .bind(author_id)
    .bind(i64::from(pagination.limit))
    .bind(pagination.offset())
    .fetch_all(db)
    .await
}

pub async fn count(db: &PgPool, author_id: Option<i64>) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM posts WHERE ($1::bigint IS NULL OR author_id = $1)")
        .bind(author_id)
        .fetch_one(db)
        .await
}

/// COALESCE($2, title): có giá trị mới thì dùng, NULL thì giữ nguyên
pub async fn update(db: &PgPool, id: i64, input: &UpdatePost) -> sqlx::Result<Option<Post>> {
    sqlx::query_as(
        "WITH p AS (
             UPDATE posts
             SET title = COALESCE($2, title),
                 body = COALESCE($3, body),
                 updated_at = now()
             WHERE id = $1
             RETURNING *
         )
         SELECT p.*, u.name AS author_name
         FROM p JOIN users u ON u.id = p.author_id",
    )
    .bind(id)
    .bind(input.title.as_deref().map(str::trim))
    .bind(input.body.as_deref())
    .fetch_optional(db)
    .await
}

pub async fn delete(db: &PgPool, id: i64) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM posts WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}
