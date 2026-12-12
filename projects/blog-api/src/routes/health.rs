use axum::{Router, extract::State, http::StatusCode, routing::get};
use sqlx::PgPool;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
}

/// Process còn sống không?
#[utoipa::path(get, path = "/health", tag = "health", responses((status = 200, description = "Server còn sống")))]
pub async fn health() -> &'static str {
    "OK"
}

/// Sẵn sàng nhận request chưa? (kết nối được DB)
#[utoipa::path(get, path = "/ready", tag = "health", responses(
    (status = 200, description = "Sẵn sàng"),
    (status = 503, description = "Không kết nối được database"),
))]
pub async fn ready(State(db): State<PgPool>) -> StatusCode {
    match sqlx::query("SELECT 1").execute(&db).await {
        Ok(_) => StatusCode::OK,
        Err(e) => {
            tracing::warn!(error = ?e, "database chưa sẵn sàng");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}
