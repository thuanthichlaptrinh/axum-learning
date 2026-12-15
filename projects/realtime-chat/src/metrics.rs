//! Đếm request và đo latency bằng middleware viết tay (Service + Layer + Future).
//! Từng mảnh được giải thích kỹ ở lessons/12-tower-layer.

use std::{
    collections::BTreeMap,
    fmt::Write,
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
    task::{Context, Poll, ready},
    time::{Duration, Instant},
};

use axum::{
    extract::{MatchedPath, Request},
    http::Method,
    response::Response,
};
use pin_project_lite::pin_project;
use tower::{Layer, Service};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    method: String,
    route: String,
    status: u16,
}

#[derive(Default)]
struct Stat {
    count: u64,
    total: Duration,
}

/// Clone rẻ (Arc), dùng chung giữa middleware và GET /metrics
#[derive(Clone, Default)]
pub struct Metrics(Arc<Mutex<BTreeMap<Key, Stat>>>);

impl Metrics {
    fn record(&self, key: Key, elapsed: Duration) {
        let mut stats = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let stat = stats.entry(key).or_default();
        stat.count += 1;
        stat.total += elapsed;
    }

    /// Định dạng text của Prometheus. Latency trung bình = sum / count.
    pub fn render(&self) -> String {
        let stats = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut out = String::from("# TYPE http_request_duration_seconds summary\n");
        for (k, s) in stats.iter() {
            let labels = format!(
                r#"method="{}",route="{}",status="{}""#,
                k.method, k.route, k.status
            );
            // Ghi vào String không bao giờ lỗi
            let _ = writeln!(
                out,
                "http_request_duration_seconds_sum{{{labels}}} {}",
                s.total.as_secs_f64()
            );
            let _ = writeln!(
                out,
                "http_request_duration_seconds_count{{{labels}}} {}",
                s.count
            );
        }
        out
    }
}

// ---------- Layer ----------

#[derive(Clone)]
pub struct MetricsLayer(pub Metrics);

impl<S> Layer<S> for MetricsLayer {
    type Service = MetricsService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        MetricsService {
            inner,
            metrics: self.0.clone(),
        }
    }
}

// ---------- Service ----------

#[derive(Clone)]
pub struct MetricsService<S> {
    inner: S,
    metrics: Metrics,
}

// B: kiểu body của response. Layer khác (như CatchPanic) có thể đổi kiểu body, ta không quan tâm
// nó là gì nên để generic.
impl<S, B> Service<Request> for MetricsService<S>
where
    S: Service<Request, Response = Response<B>>,
{
    type Response = Response<B>;
    type Error = S::Error;
    type Future = MetricsFuture<S::Future>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request) -> Self::Future {
        // Dùng mẫu route "/rooms/{id}" chứ không phải "/rooms/42": nếu không, mỗi id
        // sinh ra một dòng metric riêng và bộ nhớ phình mãi. Method lạ cũng gộp lại vì lý do đó.
        let route = req
            .extensions()
            .get::<MatchedPath>()
            .map_or("(không khớp)", MatchedPath::as_str)
            .to_owned();
        let method = match req.method() {
            &Method::GET | &Method::POST | &Method::DELETE => req.method().to_string(),
            _ => "OTHER".to_owned(),
        };
        MetricsFuture {
            labels: Some((method, route)),
            metrics: self.metrics.clone(),
            start: Instant::now(),
            inner: self.inner.call(req),
        }
    }
}

// ---------- Future ----------

pin_project! {
    pub struct MetricsFuture<F> {
        // Option để lấy chuỗi ra dùng mà không phải clone
        labels: Option<(String, String)>,
        metrics: Metrics,
        start: Instant,
        #[pin]
        inner: F,
    }
}

impl<F, B, E> Future for MetricsFuture<F>
where
    F: Future<Output = Result<Response<B>, E>>,
{
    type Output = Result<Response<B>, E>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.project();
        let response = ready!(this.inner.poll(cx))?;
        if let Some((method, route)) = this.labels.take() {
            let key = Key {
                method,
                route,
                status: response.status().as_u16(),
            };
            this.metrics.record(key, this.start.elapsed());
        }
        Poll::Ready(Ok(response))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, body::Body, routing::get};
    use tower::ServiceExt;

    #[tokio::test]
    async fn groups_requests_by_route_pattern() {
        let metrics = Metrics::default();
        let app = Router::new()
            .route("/rooms/{id}", get(async || "ok"))
            .layer(MetricsLayer(metrics.clone()));

        for uri in ["/rooms/1", "/rooms/2", "/khong-co"] {
            let req = Request::builder().uri(uri).body(Body::empty()).unwrap();
            app.clone().oneshot(req).await.unwrap();
        }

        let text = metrics.render();
        assert!(
            text.contains(r#"_count{method="GET",route="/rooms/{id}",status="200"} 2"#),
            "{text}"
        );
        assert!(!text.contains("/rooms/1"));
    }
}
