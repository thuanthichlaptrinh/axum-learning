use sqlx::PgPool;

use crate::models::user::User;

pub async fn insert(
    db: &PgPool,
    email: &str,
    name: &str,
    password_hash: &str,
) -> sqlx::Result<User> {
    sqlx::query_as("INSERT INTO users (email, name, password_hash) VALUES ($1, $2, $3) RETURNING *")
        .bind(email)
        .bind(name)
        .bind(password_hash)
        .fetch_one(db)
        .await
}

pub async fn find_by_id(db: &PgPool, id: i64) -> sqlx::Result<Option<User>> {
    sqlx::query_as("SELECT * FROM users WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn find_by_email(db: &PgPool, email: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as("SELECT * FROM users WHERE email = $1")
        .bind(email)
        .fetch_optional(db)
        .await
}

pub async fn update_name(db: &PgPool, id: i64, name: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as("UPDATE users SET name = $2 WHERE id = $1 RETURNING *")
        .bind(id)
        .bind(name)
        .fetch_optional(db)
        .await
}
