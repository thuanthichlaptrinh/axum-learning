use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use sqlx::PgPool;

use crate::{
    auth::jwt::JwtKeys,
    error::{AppResult, ErrorBody},
    extract::ValidatedJson,
    models::user::{LoginInput, RegisterInput, TokenResponse, UserResponse},
    services,
    state::AppState,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
}

/// Đăng ký tài khoản
#[utoipa::path(post, path = "/auth/register", tag = "auth", request_body = RegisterInput, responses(
    (status = 201, body = UserResponse),
    (status = 409, description = "Email đã được đăng ký", body = ErrorBody),
    (status = 422, description = "Dữ liệu không hợp lệ", body = ErrorBody),
))]
pub async fn register(
    State(db): State<PgPool>,
    ValidatedJson(input): ValidatedJson<RegisterInput>,
) -> AppResult<(StatusCode, Json<UserResponse>)> {
    let user = services::auth::register(&db, input).await?;
    Ok((StatusCode::CREATED, Json(user.into())))
}

/// Đăng nhập, nhận access token
#[utoipa::path(post, path = "/auth/login", tag = "auth", request_body = LoginInput, responses(
    (status = 200, body = TokenResponse),
    (status = 401, description = "Sai email hoặc mật khẩu", body = ErrorBody),
))]
pub async fn login(
    State(db): State<PgPool>,
    State(jwt): State<JwtKeys>,
    ValidatedJson(input): ValidatedJson<LoginInput>,
) -> AppResult<Json<TokenResponse>> {
    let access_token = services::auth::login(&db, &jwt, input).await?;
    Ok(Json(TokenResponse {
        access_token,
        token_type: "Bearer",
    }))
}
