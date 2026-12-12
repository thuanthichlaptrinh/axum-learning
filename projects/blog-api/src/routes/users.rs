use axum::{Json, Router, extract::State, routing::get};
use sqlx::PgPool;

use crate::{
    error::{AppResult, ErrorBody},
    extract::{AppPath, CurrentUser, ValidatedJson},
    models::user::{PublicUser, UpdateMe, UserResponse},
    services,
    state::AppState,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/me", get(me).patch(update_me))
        .route("/users/{id}", get(get_one))
}

/// Thông tin của tôi
#[utoipa::path(get, path = "/me", tag = "users", security(("bearer" = [])), responses(
    (status = 200, body = UserResponse),
    (status = 401, body = ErrorBody),
))]
pub async fn me(State(db): State<PgPool>, user: CurrentUser) -> AppResult<Json<UserResponse>> {
    Ok(Json(services::users::me(&db, user.id).await?.into()))
}

/// Đổi tên
#[utoipa::path(patch, path = "/me", tag = "users", security(("bearer" = [])), request_body = UpdateMe, responses(
    (status = 200, body = UserResponse),
    (status = 401, body = ErrorBody),
    (status = 422, body = ErrorBody),
))]
pub async fn update_me(
    State(db): State<PgPool>,
    user: CurrentUser,
    ValidatedJson(input): ValidatedJson<UpdateMe>,
) -> AppResult<Json<UserResponse>> {
    let user = services::users::update_me(&db, user.id, input).await?;
    Ok(Json(user.into()))
}

/// Thông tin công khai của một người dùng
#[utoipa::path(get, path = "/users/{id}", tag = "users", params(("id" = i64, Path)), responses(
    (status = 200, body = PublicUser),
    (status = 404, body = ErrorBody),
))]
pub async fn get_one(
    State(db): State<PgPool>,
    AppPath(id): AppPath<i64>,
) -> AppResult<Json<PublicUser>> {
    Ok(Json(services::users::get(&db, id).await?.into()))
}
