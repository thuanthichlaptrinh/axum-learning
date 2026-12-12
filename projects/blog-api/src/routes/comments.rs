use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{delete, get},
};
use sqlx::PgPool;

use crate::{
    error::{AppResult, ErrorBody},
    extract::{AppPath, CurrentUser, Pagination, ValidatedJson},
    models::{
        Page,
        comment::{Comment, CreateComment},
    },
    services,
    state::AppState,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/posts/{slug}/comments", get(list).post(create))
        .route("/comments/{id}", delete(remove))
}

/// Bình luận của một bài, cũ nhất trước
#[utoipa::path(get, path = "/posts/{slug}/comments", tag = "comments",
    params(
        ("slug" = String, Path),
        ("page" = Option<u32>, Query, description = "Mặc định 1"),
        ("limit" = Option<u32>, Query, description = "Mặc định 10, tối đa 100"),
    ),
    responses((status = 200, body = Page<Comment>), (status = 404, body = ErrorBody)),
)]
pub async fn list(
    State(db): State<PgPool>,
    AppPath(slug): AppPath<String>,
    pagination: Pagination,
) -> AppResult<Json<Page<Comment>>> {
    Ok(Json(
        services::comments::list(&db, &slug, pagination).await?,
    ))
}

/// Viết bình luận
#[utoipa::path(post, path = "/posts/{slug}/comments", tag = "comments", security(("bearer" = [])),
    params(("slug" = String, Path)), request_body = CreateComment, responses(
    (status = 201, body = Comment),
    (status = 401, body = ErrorBody),
    (status = 404, body = ErrorBody),
    (status = 422, body = ErrorBody),
))]
pub async fn create(
    State(db): State<PgPool>,
    user: CurrentUser,
    AppPath(slug): AppPath<String>,
    ValidatedJson(input): ValidatedJson<CreateComment>,
) -> AppResult<(StatusCode, Json<Comment>)> {
    let comment = services::comments::create(&db, user.id, &slug, input).await?;
    Ok((StatusCode::CREATED, Json(comment)))
}

/// Xoá bình luận (người viết bình luận hoặc tác giả bài viết)
#[utoipa::path(delete, path = "/comments/{id}", tag = "comments", security(("bearer" = [])),
    params(("id" = i64, Path)), responses(
    (status = 204),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
    (status = 404, body = ErrorBody),
))]
pub async fn remove(
    State(db): State<PgPool>,
    user: CurrentUser,
    AppPath(id): AppPath<i64>,
) -> AppResult<StatusCode> {
    services::comments::delete(&db, user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
