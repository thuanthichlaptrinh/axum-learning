use sqlx::PgPool;

use crate::auth::UserRef;

pub async fn insert(db: &PgPool, username: &str, password_hash: &str) -> sqlx::Result<UserRef> {
    sqlx::query_as(
        "INSERT INTO users (username, password_hash) VALUES ($1, $2) RETURNING id, username",
    )
    .bind(username)
    .bind(password_hash)
    .fetch_one(db)
    .await
}

/// (user, password_hash)
pub async fn find_credentials(
    db: &PgPool,
    username: &str,
) -> sqlx::Result<Option<(UserRef, String)>> {
    let row: Option<(i64, String, String)> =
        sqlx::query_as("SELECT id, username, password_hash FROM users WHERE username = $1")
            .bind(username)
            .fetch_optional(db)
            .await?;
    Ok(row.map(|(id, username, hash)| (UserRef { id, username }, hash)))
}

pub async fn find_many(db: &PgPool, ids: &[i64]) -> sqlx::Result<Vec<UserRef>> {
    sqlx::query_as("SELECT id, username FROM users WHERE id = ANY($1) ORDER BY username")
        .bind(ids)
        .fetch_all(db)
        .await
}
