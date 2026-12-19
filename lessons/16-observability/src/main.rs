//! Bài 16: Observability. Nhìn vào bên trong server đang chạy bằng log, metric và trace.
//! Xem docs/axum-docs/13-observability.md
//!
//! Chạy:
//!   docker compose --profile obs up -d            (bật Jaeger và Prometheus)
//!   OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:54317 cargo run -p lesson-16-observability
//! Không có Jaeger vẫn chạy được, chỉ là trace không gửi đi đâu: cargo run -p lesson-16-observability
//! Thử:
//!   for i in $(seq 20); do curl -s localhost:3000/cart; echo; done
//!   curl -s localhost:3000/metrics | grep http_      (số request, thời gian xử lý)
//!   Mở http://localhost:16686, chọn service "lesson-16", bấm Find Traces.
//!   Mỗi trace có 2 request HTTP nối với nhau: /cart gọi sang /price.
//! Test:  cargo test -p lesson-16-observability

use std::{collections::HashMap, time::Duration};

use axum::{
    Router,
    extract::{MatchedPath, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::Response,
    routing::get,
};
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use opentelemetry::{global, trace::TracerProvider};
use opentelemetry_sdk::{Resource, propagation::TraceContextPropagator, trace::SdkTracerProvider};
use tokio::time::{Instant, sleep};
use tower_http::trace::TraceLayer;
use tracing::{Span, instrument};
use tracing_opentelemetry::OpenTelemetrySpanExt;
use tracing_subscriber::{EnvFilter, Layer, layer::SubscriberExt, util::SubscriberInitExt};

// ============================================================
// Phần 1: khởi tạo. Một macro tracing::info!, hai nơi nhận
// ============================================================

/// `tracing` là nơi PHÁT ra sự kiện. Registry chia chúng cho nhiều layer NHẬN:
/// một layer in ra màn hình, một layer gửi span sang Jaeger.
fn init_tracing() -> anyhow::Result<Option<SdkTracerProvider>> {
    // Dạy thư viện cách đọc/ghi header `traceparent` (chuẩn W3C)
    global::set_text_map_propagator(TraceContextPropagator::new());

    let provider = if std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT").is_ok() {
        // Địa chỉ lấy từ chính biến môi trường đó, đây là tên chuẩn của OpenTelemetry
        let exporter = opentelemetry_otlp::SpanExporter::builder()
            .with_tonic()
            .build()?;
        Some(
            SdkTracerProvider::builder()
                .with_batch_exporter(exporter) // gom lại gửi theo lô, không làm chậm request
                .with_resource(Resource::builder().with_service_name("lesson-16").build())
                .build(),
        )
    } else {
        None
    };
    let otel = provider
        .as_ref()
        .map(|p| tracing_opentelemetry::layer().with_tracer(p.tracer("app")));

    tracing_subscriber::registry()
        .with(otel.with_filter(EnvFilter::new("info"))) // Option<Layer> cũng là một Layer
        .with(tracing_subscriber::fmt::layer().with_filter(EnvFilter::new("info")))
        .init();
    Ok(provider)
}

// ============================================================
// Phần 2: trace. Nối các request ở nhiều service thành một cây
// ============================================================

/// Bên NHẬN: tạo span cho request. Nếu người gọi gửi kèm `traceparent`, span này là con của họ.
fn request_span(req: &Request) -> Span {
    let span = tracing::info_span!(
        "request",
        // Tên hiện trong Jaeger. Dùng mẫu route, không dùng path thật
        otel.name = format!("{} {}", req.method(), route_of(req)),
    );
    let headers: HashMap<String, String> = req
        .headers()
        .iter()
        .filter_map(|(k, v)| Some((k.to_string(), v.to_str().ok()?.to_owned())))
        .collect();
    let parent = global::get_text_map_propagator(|p| p.extract(&headers));
    // Chỉ lỗi khi tính năng trace đang tắt, lúc đó không có gì để nối
    let _ = span.set_parent(parent);
    span
}

/// Bên GỌI: ghi trace hiện tại vào header để service kia nối tiếp.
fn trace_headers() -> HeaderMap {
    let mut carrier = HashMap::<String, String>::new();
    let context = Span::current().context();
    global::get_text_map_propagator(|p| p.inject_context(&context, &mut carrier));
    carrier
        .iter()
        .filter_map(|(k, v)| Some((k.parse::<axum::http::HeaderName>().ok()?, v.parse().ok()?)))
        .collect()
}

// ============================================================
// Phần 3: metric. Con số gộp lại, rẻ, dùng để vẽ biểu đồ và báo động
// ============================================================

fn route_of(req: &Request) -> String {
    req.extensions()
        .get::<MatchedPath>()
        .map_or("(không khớp)", MatchedPath::as_str)
        .to_owned()
}

/// BẪY "cardinality": mỗi tổ hợp nhãn khác nhau là một chuỗi số riêng trong bộ nhớ.
/// Nhãn phải là thứ có ÍT giá trị (mẫu route, status). Không bao giờ dùng user_id hay path thật.
async fn measure(req: Request, next: Next) -> Response {
    let labels = [
        ("method", req.method().to_string()),
        ("route", route_of(&req)),
    ];
    let start = Instant::now();
    let response = next.run(req).await;

    metrics::histogram!("http_request_duration_seconds", &labels)
        .record(start.elapsed().as_secs_f64());
    metrics::counter!("http_requests_total",
        "route" => labels[1].1.clone(),
        "status" => response.status().as_u16().to_string())
    .increment(1);
    response
}

// ============================================================
// Phần 4: app. /cart gọi sang /price qua HTTP, như thể là hai service
// ============================================================

#[derive(Clone)]
struct AppState {
    http: reqwest::Client,
    price_url: String,
    prometheus: PrometheusHandle,
}

async fn cart(State(state): State<AppState>) -> Result<String, StatusCode> {
    load_items().await;
    let price = state
        .http
        .get(&state.price_url)
        .headers(trace_headers()) // quên dòng này thì Jaeger hiện hai trace rời rạc
        .timeout(Duration::from_secs(2))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| {
            tracing::error!(error = %e, "không lấy được giá");
            StatusCode::BAD_GATEWAY
        })?
        .text()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    Ok(format!("giỏ hàng: {price} đ"))
}

/// #[instrument] tạo một span con bao quanh cả hàm, nhờ vậy thấy được hàm này tốn bao lâu
#[instrument]
async fn load_items() {
    sleep(Duration::from_millis(fastrand::u64(5..30))).await;
    tracing::info!(count = 3, "đã đọc giỏ hàng"); // nằm trong span load_items
}

async fn price() -> Result<&'static str, StatusCode> {
    sleep(Duration::from_millis(fastrand::u64(10..100))).await;
    if fastrand::u8(0..10) == 0 {
        tracing::warn!("bảng giá đang bận"); // thỉnh thoảng lỗi, để có cái mà tìm trong Jaeger
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    Ok("99000")
}

fn app(state: AppState) -> Router {
    Router::new()
        .route("/cart", get(cart))
        .route("/price", get(price))
        .layer(middleware::from_fn(measure))
        .layer(TraceLayer::new_for_http().make_span_with(request_span))
        // Khai báo SAU các layer: Prometheus đọc /metrics liên tục, không cần trace việc đó
        .route(
            "/metrics",
            get(async |State(s): State<AppState>| s.prometheus.render()),
        )
        .with_state(state)
}

fn prometheus() -> anyhow::Result<PrometheusBuilder> {
    // Mỗi bucket đếm số request nhanh hơn mốc đó. Prometheus tính p95, p99 từ các bucket này.
    Ok(PrometheusBuilder::new()
        .set_buckets(&[0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5])?)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let tracer = init_tracing()?;
    let state = AppState {
        http: reqwest::Client::new(),
        price_url: "http://localhost:3000/price".into(),
        prometheus: prometheus()?.install_recorder()?,
    };

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    tracing::info!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app(state))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;

    // Trace được gom theo lô: không gọi shutdown thì lô cuối cùng sẽ mất
    if let Some(tracer) = tracer {
        tokio::task::spawn_blocking(move || tracer.shutdown()).await??;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use tower::ServiceExt;

    #[tokio::test]
    async fn counts_requests_by_route_pattern() {
        let recorder = prometheus().unwrap().build_recorder();
        let handle = recorder.handle();
        // Chỉ dùng recorder này trong luồng của test, không đụng tới recorder toàn cục
        let _guard = metrics::set_default_local_recorder(&recorder);

        let app = Router::new()
            .route("/items/{id}", get(async || "ok"))
            .layer(middleware::from_fn(measure));
        for uri in ["/items/1", "/items/2"] {
            let req = Request::builder().uri(uri).body(Body::empty()).unwrap();
            app.clone().oneshot(req).await.unwrap();
        }

        let text = handle.render();
        assert!(
            text.contains(r#"http_requests_total{route="/items/{id}",status="200"} 2"#),
            "{text}"
        );
    }

    #[tokio::test]
    async fn trace_id_travels_through_headers() {
        global::set_text_map_propagator(TraceContextPropagator::new());
        let provider = SdkTracerProvider::builder().build();
        let layer = tracing_opentelemetry::layer().with_tracer(provider.tracer("test"));
        let _guard = tracing::subscriber::set_default(tracing_subscriber::registry().with(layer));

        let trace_id = "0af7651916cd43dd8448eb211c80319c";
        let incoming = Request::builder()
            .uri("/cart")
            .header("traceparent", format!("00-{trace_id}-b7ad6b7169203331-01"))
            .body(Body::empty())
            .unwrap();

        // Nhận request có traceparent, rồi gọi tiếp: trace id phải giữ nguyên
        let outgoing = request_span(&incoming).in_scope(trace_headers);
        assert!(outgoing["traceparent"].to_str().unwrap().contains(trace_id));
    }
}

// BÀI TẬP:
// 1. Thêm gauge "đang xử lý bao nhiêu request": metrics::gauge!(...).increment(1.0) rồi decrement.
//    Client ngắt giữa chừng thì future bị huỷ và dòng decrement không chạy! Sửa bằng Drop guard.
// 2. Bỏ .headers(trace_headers()) trong cart, xem Jaeger khác đi thế nào.
// 3. Dùng #[instrument(skip(...), fields(...))] để ghi thêm số lượng hàng vào span load_items.
