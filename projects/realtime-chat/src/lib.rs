//! Realtime Chat: Project 3 (giai đoạn Mid-level).
//! Đọc `realtime/mod.rs` trước để thấy một tin nhắn đi qua những đâu.

pub mod auth;
pub mod config;
pub mod error;
pub mod extract;
pub mod metrics;
pub mod openapi;
pub mod realtime;
pub mod repositories;
pub mod routes;
pub mod services;
pub mod state;

use std::{iter, time::Duration};

use axum::{
    Router,
    extract::{DefaultBodyLimit, Request},
    http::{HeaderValue, StatusCode, header},
    response::Html,
    routing::get,
};
use tower::ServiceBuilder;
use tower_http::{
    catch_panic::CatchPanicLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    sensitive_headers::SetSensitiveRequestHeadersLayer,
    services::ServeDir,
    set_header::SetResponseHeaderLayer,
    timeout::TimeoutLayer,
    trace::TraceLayer,
};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

pub use crate::state::{AppState, Lifecycle, Settings};
use crate::{error::AppError, metrics::MetricsLayer};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30); // đủ để upload 5 MB qua mạng chậm
const MAX_BODY_BYTES: usize = 64 * 1024;

pub fn app(state: AppState) -> Router {
    let middleware = ServiceBuilder::new()
        .layer(SetSensitiveRequestHeadersLayer::new(iter::once(
            header::AUTHORIZATION,
        )))
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(TraceLayer::new_for_http().make_span_with(request_span))
        .layer(MetricsLayer(state.metrics.clone()))
        .layer(CatchPanicLayer::new())
        // Trình duyệt phải tin Content-Type của ta, không tự đoán (file ảnh giả chứa HTML → XSS)
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ));

    // Request thường: có giới hạn thời gian
    let short = Router::new()
        .merge(routes::auth::routes())
        .merge(routes::rooms::routes())
        .merge(routes::ops::routes())
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            REQUEST_TIMEOUT,
        ));

    Router::new()
        .route(
            "/",
            get(async || Html(include_str!("../static/index.html"))),
        )
        .merge(short)
        .merge(routes::live::routes()) // WebSocket và SSE: không timeout
        .nest_service("/uploads", ServeDir::new(&state.settings.upload_dir))
        .merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", openapi::ApiDoc::openapi()))
        .fallback(async || AppError::NotFound("đường dẫn"))
        .layer(middleware)
        .with_state(state)
}

/// Chỉ ghi path, KHÔNG ghi query: query chứa vé kết nối
fn request_span(req: &Request) -> tracing::Span {
    let request_id = req
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    tracing::info_span!(
        "request",
        method = %req.method(),
        path = req.uri().path(),
        request_id,
    )
}
