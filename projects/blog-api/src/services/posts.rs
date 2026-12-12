use sqlx::PgPool;

use crate::{
    error::{AppError, AppResult},
    extract::Pagination,
    models::{
        Page,
        post::{CreatePost, Post, UpdatePost},
    },
    repositories::posts,
};

pub async fn create(db: &PgPool, author_id: i64, input: CreatePost) -> AppResult<Post> {
    let title = input.title.trim();
    let slug = slugify(title);

    match posts::insert(db, author_id, &slug, title, &input.body).await {
        // Trùng slug: thêm đuôi ngẫu nhiên rồi thử lại một lần
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            let slug = format!("{slug}-{}", random_suffix());
            Ok(posts::insert(db, author_id, &slug, title, &input.body).await?)
        }
        result => Ok(result?),
    }
}

pub async fn get(db: &PgPool, slug: &str) -> AppResult<Post> {
    posts::find_by_slug(db, slug)
        .await?
        .ok_or(AppError::NotFound("bài viết"))
}

pub async fn list(
    db: &PgPool,
    author_id: Option<i64>,
    pagination: Pagination,
) -> AppResult<Page<Post>> {
    let items = posts::list(db, author_id, pagination).await?;
    let total = posts::count(db, author_id).await?;
    Ok(Page::new(items, total, pagination))
}

/// Slug giữ nguyên khi đổi tiêu đề, để link cũ không chết
pub async fn update(db: &PgPool, user_id: i64, slug: &str, input: UpdatePost) -> AppResult<Post> {
    let post = get_owned(db, user_id, slug).await?;
    posts::update(db, post.id, &input)
        .await?
        .ok_or(AppError::NotFound("bài viết")) // vừa bị xoá bởi request khác
}

pub async fn delete(db: &PgPool, user_id: i64, slug: &str) -> AppResult<()> {
    let post = get_owned(db, user_id, slug).await?;
    posts::delete(db, post.id).await?;
    Ok(())
}

/// Quy tắc: chỉ tác giả được sửa và xoá bài
async fn get_owned(db: &PgPool, user_id: i64, slug: &str) -> AppResult<Post> {
    let post = get(db, slug).await?;
    if post.author.id != user_id {
        return Err(AppError::Forbidden);
    }
    Ok(post)
}

/// "Học Axum từ đầu!" → "hoc-axum-tu-dau"
fn slugify(title: &str) -> String {
    let slug = slug::slugify(title);
    if slug.is_empty() {
        // Tiêu đề chỉ toàn ký hiệu, ví dụ "!!!"
        return format!("bai-viet-{}", random_suffix());
    }
    slug
}

fn random_suffix() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..8].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_handles_vietnamese() {
        assert_eq!(slugify("Học Axum từ đầu!"), "hoc-axum-tu-dau");
        assert_eq!(slugify("Đường đi"), "duong-di");
    }

    #[test]
    fn slugify_never_returns_empty() {
        assert!(slugify("!!!").starts_with("bai-viet-"));
    }
}
