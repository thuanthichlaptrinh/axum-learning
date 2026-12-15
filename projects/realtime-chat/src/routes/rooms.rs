use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use validator::Validate;

use crate::{
    AppState,
    auth::{CurrentUser, UserRef},
    error::{AppError, AppResult, ErrorBody},
    extract::{AppMultipart, AppPath, AppQuery, ValidatedJson},
    realtime::events::Message,
    repositories::rooms::{self, Room},
    services,
};

const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/rooms", get(list).post(create))
        .route("/rooms/{id}/members/me", post(join).delete(leave))
        .route("/rooms/{id}/messages", get(history))
        .route("/rooms/{id}/online", get(online))
        .route(
            "/rooms/{id}/images",
            post(upload_image).layer(DefaultBodyLimit::max(MAX_IMAGE_BYTES)),
        )
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct CreateRoom {
    #[validate(
        length(max = 50, message = "Tên phòng tối đa 50 ký tự"),
        custom(function = not_blank)
    )]
    #[schema(example = "Học Rust")]
    pub name: String,
}

fn not_blank(value: &str) -> Result<(), validator::ValidationError> {
    if value.trim().is_empty() {
        return Err(validator::ValidationError::new("blank")
            .with_message("Tên phòng không được để trống".into()));
    }
    Ok(())
}

/// Danh sách phòng
#[utoipa::path(get, path = "/rooms", tag = "rooms", security(("bearer" = [])), responses((status = 200, body = Vec<Room>)))]
pub async fn list(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Json<Vec<Room>>> {
    Ok(Json(rooms::list(&state.db, user.id).await?))
}

/// Tạo phòng, người tạo tự động vào phòng
#[utoipa::path(post, path = "/rooms", tag = "rooms", security(("bearer" = [])), request_body = CreateRoom, responses(
    (status = 201, body = Room),
    (status = 409, body = ErrorBody),
))]
pub async fn create(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    ValidatedJson(input): ValidatedJson<CreateRoom>,
) -> AppResult<(StatusCode, Json<Room>)> {
    let room = services::rooms::create(&state, &input.name, &user).await?;
    Ok((StatusCode::CREATED, Json(room)))
}

/// Vào phòng
#[utoipa::path(post, path = "/rooms/{id}/members/me", tag = "rooms", security(("bearer" = [])), params(("id" = i64, Path)), responses(
    (status = 204),
    (status = 404, body = ErrorBody),
))]
pub async fn join(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    AppPath(id): AppPath<i64>,
) -> AppResult<StatusCode> {
    services::rooms::join(&state, id, &user).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Rời phòng, mọi WebSocket của bạn trong phòng bị đóng
#[utoipa::path(delete, path = "/rooms/{id}/members/me", tag = "rooms", security(("bearer" = [])), params(("id" = i64, Path)), responses(
    (status = 204),
    (status = 403, body = ErrorBody),
))]
pub async fn leave(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    AppPath(id): AppPath<i64>,
) -> AppResult<StatusCode> {
    services::rooms::leave(&state, id, &user).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct HistoryQuery {
    /// Chỉ lấy tin cũ hơn tin có id này
    pub before: Option<i64>,
    /// Mặc định 50, tối đa 100
    pub limit: Option<i64>,
}

/// Lịch sử chat, tin mới nhất đứng đầu
#[utoipa::path(get, path = "/rooms/{id}/messages", tag = "rooms", security(("bearer" = [])),
    params(("id" = i64, Path), HistoryQuery), responses(
    (status = 200, body = Vec<Message>),
    (status = 403, body = ErrorBody),
))]
pub async fn history(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    AppPath(id): AppPath<i64>,
    AppQuery(q): AppQuery<HistoryQuery>,
) -> AppResult<Json<Vec<Message>>> {
    let limit = q.limit.unwrap_or(50);
    Ok(Json(
        services::messages::history(&state, id, &user, q.before, limit).await?,
    ))
}

/// Ai đang online trong phòng
#[utoipa::path(get, path = "/rooms/{id}/online", tag = "rooms", security(("bearer" = [])), params(("id" = i64, Path)), responses(
    (status = 200, body = Vec<UserRef>),
    (status = 403, body = ErrorBody),
))]
pub async fn online(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    AppPath(id): AppPath<i64>,
) -> AppResult<Json<Vec<UserRef>>> {
    Ok(Json(services::rooms::online(&state, id, &user).await?))
}

#[derive(ToSchema)]
#[allow(dead_code)] // chỉ để mô tả form trong Swagger
pub struct ImageForm {
    #[schema(value_type = String, format = Binary)]
    pub file: Vec<u8>,
}

/// Gửi ảnh vào phòng (tối đa 5 MB)
#[utoipa::path(post, path = "/rooms/{id}/images", tag = "rooms", security(("bearer" = [])), params(("id" = i64, Path)),
    request_body(content = ImageForm, content_type = "multipart/form-data"), responses(
    (status = 201, body = Message),
    (status = 403, body = ErrorBody),
    (status = 413, body = ErrorBody),
    (status = 415, body = ErrorBody),
))]
pub async fn upload_image(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    AppPath(id): AppPath<i64>,
    AppMultipart(mut form): AppMultipart,
) -> AppResult<(StatusCode, Json<Message>)> {
    // Kiểm tra quyền trước khi đọc 5 MB từ một người lạ
    services::rooms::ensure_member(&state, id, &user).await?;

    while let Some(field) = form.next_field().await? {
        if field.name() != Some("file") {
            continue;
        }
        let bytes = field.bytes().await?;
        let message = services::images::send(&state, id, &user, &bytes).await?;
        return Ok((StatusCode::CREATED, Json(message)));
    }
    Err(AppError::Invalid("Thiếu field `file`".into()))
}
