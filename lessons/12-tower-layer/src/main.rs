//! Bài 12: Tự viết middleware bằng Service + Layer, và backpressure.
//! Xem docs/axum-docs/06-middleware.md, phần "Tự viết middleware bằng Service + Layer".
//!
//! Chạy:  cargo run -p lesson-12-tower-layer
//! Thử:
//!   curl -i localhost:3000/                 (xem header x-elapsed-us)
//!   Gửi 5 request cùng lúc vào /heavy (chỉ nhận 2 request một lúc):
//!   for i in 1 2 3 4 5; do curl -s -w ' [%{http_code}]\n' localhost:3000/heavy & done; wait
//!   → 2 request được 200, 3 request bị 503 NGAY LẬP TỨC thay vì xếp hàng chờ
//! Test:  cargo test -p lesson-12-tower-layer

use std::{
    pin::Pin,
    task::{Context, Poll, ready},
    time::{Duration, Instant},
};

use axum::{
    BoxError, Router,
    error_handling::HandleErrorLayer,
    extract::Request,
    http::{HeaderValue, StatusCode},
    response::Response,
    routing::get,
};
use pin_project_lite::pin_project;
use tower::{Layer, Service, ServiceBuilder, limit::GlobalConcurrencyLimitLayer};

// ============================================================
// Phần 1: middleware viết tay. Gồm 3 mảnh: Layer → Service → Future
// ============================================================

/// Mảnh 1. Layer là "nhà máy": nhận service bên trong, trả về service đã được bọc.
#[derive(Clone)]
struct ElapsedLayer;

impl<S> Layer<S> for ElapsedLayer {
    type Service = ElapsedService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        ElapsedService { inner }
    }
}

/// Mảnh 2. Service: thứ thực sự nhận request.
#[derive(Clone)]
struct ElapsedService<S> {
    inner: S,
}

impl<S> Service<Request> for ElapsedService<S>
where
    S: Service<Request, Response = Response>, // bên trong phải nhận Request và trả Response
{
    type Response = Response;
    type Error = S::Error;
    type Future = ElapsedFuture<S::Future>;

    /// "Bạn sẵn sàng nhận request chưa?" Ta không có giới hạn riêng nên hỏi bên trong.
    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    /// Không phải async fn: hàm này chỉ TẠO ra future, việc thật chạy khi future được poll.
    fn call(&mut self, req: Request) -> Self::Future {
        ElapsedFuture {
            start: Instant::now(),
            inner: self.inner.call(req),
        }
    }
}

// Mảnh 3. Future: "đang chờ response". `.await` thực chất là compiler viết hộ ta phần này.
//
// Future bên trong không được di chuyển trong bộ nhớ sau khi đã poll (gọi là "pin").
// pin_project! sinh ra hàm project() để mượn từng field mà vẫn giữ đúng quy tắc đó.
pin_project! {
    struct ElapsedFuture<F> {
        start: Instant,
        #[pin]
        inner: F,
    }
}

impl<F, E> Future for ElapsedFuture<F>
where
    F: Future<Output = Result<Response, E>>,
{
    type Output = Result<Response, E>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.project();

        // ready!: nếu bên trong chưa xong thì return Pending luôn. Tokio sẽ gọi lại sau.
        let mut response = ready!(this.inner.poll(cx))?;

        let micros = this.start.elapsed().as_micros();
        if let Ok(value) = HeaderValue::from_str(&micros.to_string()) {
            response.headers_mut().insert("x-elapsed-us", value);
        }
        Poll::Ready(Ok(response))
    }
}

// Bản from_fn tương đương chỉ dài 5 dòng (bài 06). Vậy viết tay để làm gì?
// - Để đọc hiểu source của tower-http, nơi mọi thứ đều viết kiểu này.
// - Khi viết thư viện: không cấp phát bộ nhớ thêm, dùng được ngoài Axum (ví dụ tonic).

// ============================================================
// Phần 2: backpressure. Quá tải thì từ chối sớm, đừng nhận hết rồi chết
// ============================================================

async fn heavy() -> &'static str {
    tokio::time::sleep(Duration::from_secs(1)).await;
    "xong việc nặng"
}

/// ConcurrencyLimit và LoadShed có thể trả LỖI (không phải response),
/// mà Axum bắt buộc mọi lỗi phải thành response, nên cần HandleErrorLayer.
async fn overloaded(_: BoxError) -> (StatusCode, &'static str) {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        "server đang bận, thử lại sau",
    )
}

fn app() -> Router {
    let limit = ServiceBuilder::new()
        .layer(HandleErrorLayer::new(overloaded))
        // Bên trong báo "chưa sẵn sàng" (poll_ready = Pending) → trả lỗi ngay thay vì chờ
        .load_shed()
        // Tối đa 2 request chạy cùng lúc. Bỏ load_shed() thì request thứ 3 sẽ XẾP HÀNG.
        //
        // BẪY: đừng dùng .concurrency_limit(2) ở đây. Nó tạo bộ đếm MỚI mỗi lần layer được áp,
        // mà axum::serve(listener, app) áp lại layer cho MỖI kết nối: 100 client là 100 bộ đếm,
        // coi như không giới hạn gì. Bản Global giữ một bộ đếm duy nhất trong Arc.
        .layer(GlobalConcurrencyLimitLayer::new(2));

    Router::new()
        .route("/heavy", get(heavy))
        .layer(limit) // chỉ áp dụng cho route khai báo phía trên
        .route("/", get(async || "Xin chào"))
        .layer(ElapsedLayer)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().with_env_filter("info").init();
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    tracing::info!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app()).await.unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use tower::ServiceExt;

    fn get_req(uri: &str) -> Request {
        Request::builder().uri(uri).body(Body::empty()).unwrap()
    }

    #[tokio::test]
    async fn adds_elapsed_header() {
        let res = app().oneshot(get_req("/")).await.unwrap();
        let micros = res.headers()["x-elapsed-us"].to_str().unwrap();
        assert!(micros.parse::<u64>().is_ok());
    }

    // start_paused: đồng hồ của Tokio tự tua nhanh, sleep(1s) không tốn giây nào
    #[tokio::test(start_paused = true)]
    async fn sheds_load_above_the_limit() {
        let app = app();
        let call = || app.clone().oneshot(get_req("/heavy"));

        let (a, b, c) = tokio::join!(call(), call(), call());
        let mut statuses = [a, b, c].map(|r| r.unwrap().status().as_u16());
        statuses.sort();
        assert_eq!(statuses, [200, 200, 503]);
    }
}

// BÀI TẬP:
// 1. Cho ElapsedLayer nhận tên header: ElapsedLayer::new("x-took").
// 2. Bỏ .load_shed(), chạy lại 5 lệnh curl cùng lúc. Request cuối mất mấy giây?
// 3. Đổi sang .concurrency_limit(2) rồi chạy cargo test: test nào đỏ, vì sao?
// 4. Viết layer RejectLayer chặn request có header x-blocked, trả 403 mà KHÔNG gọi inner.
//    Khó ở chỗ Future có hai khả năng: gợi ý dùng enum, hoặc futures_util::future::Either.
