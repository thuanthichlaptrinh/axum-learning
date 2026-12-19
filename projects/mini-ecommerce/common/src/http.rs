//! Những thứ mọi server HTTP đều cần: middleware, cổng vận hành, tắt êm.

use std::time::Duration;

use anyhow::Context;
use axum::{
    Router,
    extract::{DefaultBodyLimit, MatchedPath, Request},
    http::StatusCode,
    middleware::{self, Next},
    response::Response,
    routing::get,
};
use metrics_exporter_prometheus::PrometheusHandle;
use tokio::{net::TcpListener, time::Instant};
use tokio_util::sync::CancellationToken;
use tower::ServiceBuilder;
use tower_http::{catch_panic::CatchPanicLayer, timeout::TimeoutLayer, trace::TraceLayer};

use crate::telemetry;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_BODY: usize = 64 * 1024;

pub fn with_middleware(app: Router) -> Router {
    app.layer(
        ServiceBuilder::new()
            .layer(TraceLayer::new_for_http().make_span_with(telemetry::request_span))
            .layer(middleware::from_fn(measure))
            .layer(CatchPanicLayer::new())
            .layer(TimeoutLayer::with_status_code(
                StatusCode::GATEWAY_TIMEOUT,
                REQUEST_TIMEOUT,
            ))
            .layer(DefaultBodyLimit::max(MAX_BODY)),
    )
}

pub(crate) fn route_of<B>(req: &axum::http::Request<B>) -> &str {
    req.extensions()
        .get::<MatchedPath>()
        .map_or("(không khớp)", MatchedPath::as_str)
}

async fn measure(req: Request, next: Next) -> Response {
    let route = route_of(&req).to_owned();
    let method = req.method().to_string();
    let start = Instant::now();
    let response = next.run(req).await;
    metrics::histogram!("http_request_duration_seconds",
        "method" => method,
        "route" => route,
        "status" => response.status().as_u16().to_string())
    .record(start.elapsed());
    response
}

/// Cổng vận hành, tách khỏi cổng phục vụ khách. Nhờ vậy /metrics không bao giờ lộ ra ngoài,
/// dù người cấu hình gateway có quên chặn.
///
/// - /health: tiến trình còn sống. Sai → Kubernetes KHỞI ĐỘNG LẠI. Vì thế không kiểm tra database:
///   database chết mà khởi động lại app thì chỉ làm tình hình tệ hơn.
/// - /ready: nhận được việc chưa. Sai → Kubernetes NGỪNG GỬI request tới, chờ cho khoẻ lại.
pub fn ops<F>(
    prometheus: PrometheusHandle,
    shutdown: CancellationToken,
    is_ready: impl Fn() -> F + Clone + Send + Sync + 'static,
) -> Router
where
    F: Future<Output = bool> + Send + 'static,
{
    let ready = async move || {
        if !shutdown.is_cancelled() && is_ready().await {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        }
    };
    Router::new()
        .route("/health", get(async || "OK"))
        .route("/ready", get(ready))
        .route("/metrics", get(async move || prometheus.render()))
}

pub async fn serve(port: u16, app: Router, shutdown: CancellationToken) -> anyhow::Result<()> {
    let listener = TcpListener::bind(("0.0.0.0", port))
        .await
        .with_context(|| format!("không mở được cổng {port}"))?;
    tracing::info!("đang nghe cổng {port}");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown.cancelled_owned())
        .await?;
    Ok(())
}
