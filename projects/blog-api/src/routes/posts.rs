use axum::{
    Json, Router,
    extract::State,
    http::{StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use sqlx::PgPool;

use crate::{
    error::{AppResult, ErrorBody},
    extract::{AppPath, AppQuery, CurrentUser, Pagination, ValidatedJson},
    models::{
        Page,
        post::{CreatePost, Post, PostFilter, UpdatePost},
    },
    services,
    state::AppState,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/posts", get(list).post(create))
        .route("/posts/{slug}", get(get_one).patch(update).delete(remove))
}

/// Danh sách bài viết, mới nhất trước
#[utoipa::path(get, path = "/posts", tag = "posts",
    params(
        PostFilter,
        ("page" = Option<u32>, Query, description = "Mặc định 1"),
        ("limit" = Option<u32>, Query, description = "Mặc định 10, tối đa 100"),
    ),
    responses((status = 200, body = Page<Post>)),
)]
pub async fn list(
    State(db): State<PgPool>,
    pagination: Pagination,
    AppQuery(filter): AppQuery<PostFilter>,
) -> AppResult<Json<Page<Post>>> {
    Ok(Json(
        services::posts::list(&db, filter.author_id, pagination).await?,
    ))
}

/// Viết bài mới
#[utoipa::path(post, path = "/posts", tag = "posts", security(("bearer" = [])), request_body = CreatePost, responses(
    (status = 201, body = Post, headers(("location" = String, description = "Đường dẫn của bài mới"))),
    (status = 401, body = ErrorBody),
    (status = 422, body = ErrorBody),
))]
pub async fn create(
    State(db): State<PgPool>,
    user: CurrentUser,
    ValidatedJson(input): ValidatedJson<CreatePost>,
) -> AppResult<impl IntoResponse> {
    let post = services::posts::create(&db, user.id, input).await?;
    let location = format!("/posts/{}", post.slug);
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(post),
    ))
}

/// Xem một bài
#[utoipa::path(get, path = "/posts/{slug}", tag = "posts", params(("slug" = String, Path)), responses(
    (status = 200, body = Post),
    (status = 404, body = ErrorBody),
))]
pub async fn get_one(
    State(db): State<PgPool>,
    AppPath(slug): AppPath<String>,
) -> AppResult<Json<Post>> {
    Ok(Json(services::posts::get(&db, &slug).await?))
}

/// Sửa bài (chỉ tác giả)
#[utoipa::path(patch, path = "/posts/{slug}", tag = "posts", security(("bearer" = [])),
    params(("slug" = String, Path)), request_body = UpdatePost, responses(
    (status = 200, body = Post),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
    (status = 404, body = ErrorBody),
    (status = 422, body = ErrorBody),
))]
pub async fn update(
    State(db): State<PgPool>,
    user: CurrentUser,
    AppPath(slug): AppPath<String>,
    ValidatedJson(input): ValidatedJson<UpdatePost>,
) -> AppResult<Json<Post>> {
    Ok(Json(
        services::posts::update(&db, user.id, &slug, input).await?,
    ))
}

/// Xoá bài (chỉ tác giả), xoá luôn bình luận của bài
#[utoipa::path(delete, path = "/posts/{slug}", tag = "posts", security(("bearer" = [])),
    params(("slug" = String, Path)), responses(
    (status = 204),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
    (status = 404, body = ErrorBody),
))]
pub async fn remove(
    State(db): State<PgPool>,
    user: CurrentUser,
    AppPath(slug): AppPath<String>,
) -> AppResult<StatusCode> {
    services::posts::delete(&db, user.id, &slug).await?;
    Ok(StatusCode::NO_CONTENT)
}
