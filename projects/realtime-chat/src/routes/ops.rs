//! Phục vụ vận hành: health check và metric.

use axum::{Router, extract::State, http::StatusCode, routing::get};

use crate::{AppState, metrics::Metrics};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/health", get(async || "OK"))
        .route("/ready", get(ready))
        .route("/metrics", get(metrics))
}

/// Nhận được request mới chưa? Cần cả Postgres lẫn Redis, và server không đang tắt.
async fn ready(State(state): State<AppState>) -> StatusCode {
    let (db, redis) = tokio::join!(
        sqlx::query("SELECT 1").execute(&state.db),
        state.realtime.ping(),
    );
    if db.is_ok() && redis.is_ok() && !state.lifecycle.shutdown.is_cancelled() {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    }
}

/// Chỉ dành cho nội bộ: nginx chặn đường dẫn này (xem docker/nginx.conf)
async fn metrics(State(metrics): State<Metrics>) -> String {
    metrics.render()
}
