//! Log, metric, trace. Giải thích cơ bản ở lessons/16-observability.

use std::{collections::HashMap, time::Duration};

use axum::http::{HeaderMap, Request};
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use opentelemetry::{
    global,
    trace::{TraceContextExt, TracerProvider},
};
use opentelemetry_sdk::{Resource, propagation::TraceContextPropagator, trace::SdkTracerProvider};
use tracing::{Span, field};
use tracing_opentelemetry::OpenTelemetrySpanExt;
use tracing_subscriber::{EnvFilter, Layer, layer::SubscriberExt, util::SubscriberInitExt};

use crate::{config, http::route_of};

const BUCKETS: &[f64] = &[
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
];

/// Trace hiện tại ở dạng gửi đi được: header HTTP, metadata gRPC, header NATS, cột JSON trong DB
pub type TraceContext = HashMap<String, String>;

pub struct Telemetry {
    tracer: SdkTracerProvider,
    pub prometheus: PrometheusHandle,
}

impl Telemetry {
    pub fn init(service: &'static str) -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();
        global::set_text_map_propagator(TraceContextPropagator::new());

        // Không có Jaeger vẫn tạo trace id, để log của các service còn nối được với nhau
        let mut builder = SdkTracerProvider::builder()
            .with_resource(Resource::builder().with_service_name(service).build());
        if std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT").is_ok() {
            let exporter = opentelemetry_otlp::SpanExporter::builder()
                .with_tonic()
                .build()?;
            builder = builder.with_batch_exporter(exporter);
        }
        let tracer = builder.build();

        let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
        let fmt = if config::or_default("LOG_FORMAT", "pretty".to_string())? == "json" {
            tracing_subscriber::fmt::layer().json().boxed()
        } else {
            tracing_subscriber::fmt::layer().boxed()
        };
        tracing_subscriber::registry()
            .with(filter)
            .with(fmt)
            .with(tracing_opentelemetry::layer().with_tracer(tracer.tracer(service)))
            .init();

        let prometheus = PrometheusBuilder::new()
            .set_buckets(BUCKETS)?
            .install_recorder()?;
        tokio::spawn({
            let prometheus = prometheus.clone();
            async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    prometheus.run_upkeep(); // gộp số đo, để bộ nhớ không phình khi chưa ai đọc
                }
            }
        });
        Ok(Self { tracer, prometheus })
    }

    /// Gửi nốt lô trace cuối cùng. Gọi ở dòng cuối của main.
    pub async fn shutdown(self) {
        let result = tokio::task::spawn_blocking(move || {
            self.tracer.shutdown_with_timeout(Duration::from_secs(3))
        })
        .await;
        if let Ok(Err(e)) = result {
            eprintln!("không gửi được các trace cuối: {e}");
        }
    }
}

/// Lấy trace hiện tại để gửi kèm sang nơi khác
pub fn inject() -> TraceContext {
    let mut carrier = TraceContext::new();
    let context = Span::current().context();
    global::get_text_map_propagator(|p| p.inject_context(&context, &mut carrier));
    carrier
}

/// Nối span vào trace của người gọi, và ghi trace_id vào log.
/// Phải gọi ngay sau khi tạo span, trước khi bước vào nó.
pub fn set_parent(span: &Span, carrier: &TraceContext) {
    let parent = global::get_text_map_propagator(|p| p.extract(carrier));
    let _ = span.set_parent(parent); // chỉ lỗi khi trace đang tắt
    let trace_id = span.context().span().span_context().trace_id();
    span.record("trace_id", field::display(trace_id));
}

fn from_headers(headers: &HeaderMap) -> TraceContext {
    headers
        .iter()
        .filter_map(|(k, v)| Some((k.to_string(), v.to_str().ok()?.to_owned())))
        .collect()
}

/// Dùng cho `TraceLayer` của cả HTTP lẫn gRPC (gRPC cũng chạy trên HTTP/2)
pub fn request_span<B>(req: &Request<B>) -> Span {
    let is_grpc = req
        .headers()
        .get("content-type")
        .is_some_and(|v| v.as_bytes().starts_with(b"application/grpc"));
    let name = if is_grpc {
        req.uri().path().trim_start_matches('/').to_owned()
    } else {
        format!("{} {}", req.method(), route_of(req))
    };
    let span = tracing::info_span!(
        "request",
        otel.name = name,
        otel.kind = "server",
        path = req.uri().path(),
        trace_id = field::Empty,
    );
    set_parent(&span, &from_headers(req.headers()));
    span
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trace_survives_the_round_trip() {
        global::set_text_map_propagator(TraceContextPropagator::new());
        let provider = SdkTracerProvider::builder().build();
        let layer = tracing_opentelemetry::layer().with_tracer(provider.tracer("test"));
        let _guard = tracing::subscriber::set_default(tracing_subscriber::registry().with(layer));

        let trace_id = "0af7651916cd43dd8448eb211c80319c";
        let incoming = Request::builder()
            .header("traceparent", format!("00-{trace_id}-b7ad6b7169203331-01"))
            .body(())
            .unwrap();
        let outgoing = request_span(&incoming).in_scope(inject);
        assert!(outgoing["traceparent"].contains(trace_id));
    }
}
