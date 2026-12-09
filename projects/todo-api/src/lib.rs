//! Todo API: Project 1 (giai đoạn Intern).
//!
//! Tách `app()` ra lib để test gọi được mà không cần mở cổng mạng.

pub mod error;
pub mod extract;
pub mod models;
pub mod routes;
pub mod state;

use axum::{Router, routing::get};
use tower_http::trace::TraceLayer;

use crate::error::AppError;
pub use crate::state::AppState;

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .nest("/todos", routes::todos::routes())
        .fallback(fallback)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn health() -> &'static str {
    "OK"
}

async fn fallback() -> AppError {
    AppError::RouteNotFound
}
