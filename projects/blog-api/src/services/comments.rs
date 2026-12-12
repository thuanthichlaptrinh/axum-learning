use sqlx::PgPool;

use crate::{
    error::{AppError, AppResult},
    extract::Pagination,
    models::{
        Page,
        comment::{Comment, CreateComment},
    },
    repositories::comments,
    services::posts,
};

pub async fn create(
    db: &PgPool,
    author_id: i64,
    slug: &str,
    input: CreateComment,
) -> AppResult<Comment> {
    let post = posts::get(db, slug).await?; // 404 nếu bài không tồn tại
    Ok(comments::insert(db, post.id, author_id, input.body.trim()).await?)
}

pub async fn list(db: &PgPool, slug: &str, pagination: Pagination) -> AppResult<Page<Comment>> {
    let post = posts::get(db, slug).await?;
    let items = comments::list(db, post.id, pagination).await?;
    let total = comments::count(db, post.id).await?;
    Ok(Page::new(items, total, pagination))
}

/// Quy tắc: người viết bình luận hoặc tác giả bài viết được xoá
pub async fn delete(db: &PgPool, user_id: i64, id: i64) -> AppResult<()> {
    let owners = comments::find_owners(db, id)
        .await?
        .ok_or(AppError::NotFound("bình luận"))?;

    if user_id != owners.comment_author_id && user_id != owners.post_author_id {
        return Err(AppError::Forbidden);
    }
    comments::delete(db, id).await?;
    Ok(())
}
