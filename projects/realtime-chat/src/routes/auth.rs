use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::{Validate, ValidationError};

use crate::{
    AppState,
    auth::{CurrentUser, UserRef},
    error::{AppResult, ErrorBody},
    extract::ValidatedJson,
    services,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/tickets", post(issue_ticket))
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct RegisterInput {
    #[validate(custom(function = valid_username))]
    #[schema(example = "an_123")]
    pub username: String,
    #[validate(length(min = 8, max = 128, message = "Mật khẩu từ 8 đến 128 ký tự"))]
    #[schema(example = "matkhau123")]
    pub password: String,
}

fn valid_username(name: &str) -> Result<(), ValidationError> {
    let ok = (2..=20).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if ok {
        Ok(())
    } else {
        Err(ValidationError::new("username").with_message(
            "Tên đăng nhập dài 2 đến 20 ký tự, chỉ gồm a-z, 0-9 và dấu gạch dưới".into(),
        ))
    }
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct LoginInput {
    // Giới hạn vì username được dùng làm key trong Redis
    #[validate(length(max = 20, message = "Tên đăng nhập quá dài"))]
    #[schema(example = "an_123")]
    pub username: String,
    #[schema(example = "matkhau123")]
    pub password: String,
}

#[derive(Serialize, ToSchema)]
pub struct Token {
    pub access_token: String,
}

#[derive(Serialize, ToSchema)]
pub struct Ticket {
    pub ticket: String,
}

/// Đăng ký
#[utoipa::path(post, path = "/auth/register", tag = "auth", request_body = RegisterInput, responses(
    (status = 201, body = UserRef),
    (status = 409, body = ErrorBody),
    (status = 422, body = ErrorBody),
))]
pub async fn register(
    State(state): State<AppState>,
    ValidatedJson(input): ValidatedJson<RegisterInput>,
) -> AppResult<(StatusCode, Json<UserRef>)> {
    let user = services::auth::register(&state, &input.username, input.password).await?;
    Ok((StatusCode::CREATED, Json(user)))
}

/// Đăng nhập (tối đa 10 lần mỗi phút cho một tài khoản)
#[utoipa::path(post, path = "/auth/login", tag = "auth", request_body = LoginInput, responses(
    (status = 200, body = Token),
    (status = 401, body = ErrorBody),
    (status = 429, body = ErrorBody),
))]
pub async fn login(
    State(state): State<AppState>,
    ValidatedJson(input): ValidatedJson<LoginInput>,
) -> AppResult<Json<Token>> {
    let access_token = services::auth::login(&state, &input.username, input.password).await?;
    Ok(Json(Token { access_token }))
}

/// Đổi JWT lấy vé dùng một lần (30 giây) để mở WebSocket hoặc SSE
#[utoipa::path(post, path = "/tickets", tag = "realtime", security(("bearer" = [])), responses(
    (status = 200, body = Ticket),
    (status = 401, body = ErrorBody),
))]
pub async fn issue_ticket(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Json<Ticket>> {
    let ticket = state.realtime.issue_ticket(&user).await?;
    Ok(Json(Ticket { ticket }))
}
