# 06. Middleware và Tower

> **Code chạy được của bài này:** [lessons/06-middleware](../../lessons/06-middleware/src/main.rs), chạy bằng `cargo run -p lesson-06-middleware`. Phần nâng cao (tự viết `Service` + `Layer`, backpressure): [lessons/12-tower-layer](../../lessons/12-tower-layer/src/main.rs).

Middleware là code chạy **trước và/hoặc sau** handler: log, xác thực, CORS, timeout, nén... Axum không có hệ thống middleware riêng mà dùng luôn **Tower**.

## Tower trong 2 phút

```rust
// Đơn giản hoá
pub trait Service<Request> {
    type Response;
    type Error;
    type Future: Future<Output = Result<Self::Response, Self::Error>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>>;
    fn call(&mut self, req: Request) -> Self::Future;
}

pub trait Layer<S> {
    type Service;
    fn layer(&self, inner: S) -> Self::Service;
}
```

- **`Service`**: thứ nhận request và trả về (tương lai) response. Handler, router, cả ứng dụng đều là `Service`.
- **`Layer`**: hàm bọc một `Service` thành `Service` mới, giống decorator.

Middleware = một `Layer` bọc quanh router hoặc handler.

## Dùng middleware có sẵn của `tower-http`

```rust
use std::time::Duration;
use axum::http::StatusCode;
use tower::ServiceBuilder;
use tower_http::{
    cors::{Any, CorsLayer},
    compression::CompressionLayer,
    timeout::TimeoutLayer,
    trace::TraceLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    limit::RequestBodyLimitLayer,
};

let app = Router::new()
    .route("/", get(root))
    .layer(
        ServiceBuilder::new()
            .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
            .layer(TraceLayer::new_for_http())
            .layer(TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, Duration::from_secs(30)))
            .layer(CorsLayer::new().allow_origin(Any).allow_methods(Any))
            .layer(CompressionLayer::new())
            .layer(RequestBodyLimitLayer::new(10 * 1024 * 1024))
            .layer(PropagateRequestIdLayer::x_request_id()),
    );
```

(Bật các feature tương ứng của `tower-http`: `trace`, `cors`, `timeout`, `compression-gzip`, `request-id`, `limit`, `util`.)

| Layer | Tác dụng |
| --- | --- |
| `TraceLayer` | Log mỗi request/response qua `tracing` |
| `CorsLayer` | Xử lý CORS cho frontend khác domain |
| `TimeoutLayer` | Huỷ request chạy quá lâu, trả 408 |
| `CompressionLayer` | Nén gzip/br response |
| `RequestBodyLimitLayer` | Giới hạn kích thước body |
| `SetRequestIdLayer` | Gắn `x-request-id` để truy vết |
| `CatchPanicLayer` | Panic → 500 |
| `SetSensitiveHeadersLayer` | Ẩn header nhạy cảm (`Authorization`) khỏi log |

## Thứ tự layer: điểm dễ nhầm nhất

### Với `Router::layer` gọi nhiều lần: **dưới cùng chạy trước**

```rust
Router::new()
    .route("/", get(h))
    .layer(a)   // bọc trong
    .layer(b)
    .layer(c);  // bọc ngoài cùng → chạy đầu tiên
```

```
request →  c → b → a → handler
response ← c ← b ← a ← handler
```

### Với `ServiceBuilder`: **trên cùng chạy trước**

```rust
.layer(ServiceBuilder::new().layer(a).layer(b).layer(c))
// request → a → b → c → handler
```

Khuyến nghị: dùng `ServiceBuilder` để thứ tự đọc từ trên xuống, dễ hiểu hơn.

### `layer` và `route_layer`

- `.layer(x)`: áp dụng cho mọi route **và cả fallback**.
- `.route_layer(x)`: chỉ áp dụng cho các route đã khai báo **trước đó**. Request không khớp route nào vẫn ra 404 thay vì 401.

```rust
Router::new()
    .route("/admin", get(admin))
    .route_layer(middleware::from_fn(require_auth))  // chỉ bảo vệ /admin
    .route("/public", get(public));                   // không bị ảnh hưởng
```

## Tự viết middleware: `middleware::from_fn`

Cách đơn giản nhất, viết như handler bình thường:

```rust
use axum::{extract::Request, middleware::{self, Next}, response::Response};
use std::time::Instant;

async fn log_time(req: Request, next: Next) -> Response {
    let method = req.method().clone();
    let uri = req.uri().clone();
    let start = Instant::now();

    let response = next.run(req).await;   // gọi handler (hoặc layer tiếp theo)

    tracing::info!("{method} {uri} → {} trong {:?}", response.status(), start.elapsed());
    response
}

let app = Router::new()
    .route("/", get(root))
    .layer(middleware::from_fn(log_time));
```

Quy tắc chữ ký: có thể nhận thêm các extractor ở trước, sau đó **`Request` rồi đến `Next` ở cuối cùng**.

### Chặn request (ví dụ kiểm tra API key)

```rust
use axum::http::{HeaderMap, StatusCode};

async fn require_api_key(
    headers: HeaderMap,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    match headers.get("x-api-key").and_then(|v| v.to_str().ok()) {
        Some("secret") => Ok(next.run(req).await),
        _ => Err(StatusCode::UNAUTHORIZED),
    }
}
```

### Middleware cần state: `from_fn_with_state`

```rust
async fn auth(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let token = extract_bearer(req.headers()).ok_or(AppError::Unauthorized)?;
    let user = state.verify(token).await?;

    // Gắn user vào request để handler lấy ra bằng Extension
    req.extensions_mut().insert(user);
    Ok(next.run(req).await)
}

let app = Router::new()
    .route("/me", get(me))
    .route_layer(middleware::from_fn_with_state(state.clone(), auth))
    .with_state(state);

async fn me(Extension(user): Extension<CurrentUser>) -> Json<CurrentUser> {
    Json(user)
}
```

> Truyền dữ liệu từ middleware xuống handler qua `req.extensions_mut().insert(...)` và `Extension<T>` là pattern rất phổ biến.

### Sửa response

```rust
async fn add_header(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    res.headers_mut().insert("x-powered-by", "axum".parse().unwrap());
    res
}
```

### `map_request` / `map_response`

Dùng khi chỉ cần biến đổi một chiều:

```rust
use axum::middleware::map_response;

async fn set_header(mut res: Response) -> Response {
    res.headers_mut().insert("x-app", "demo".parse().unwrap());
    res
}

Router::new().route("/", get(h)).layer(map_response(set_header));
```

## Tự viết middleware bằng `Service` + `Layer` (nâng cao)

Dùng khi viết thư viện, cần cấu hình, hoặc cần hiệu năng tối đa:

```rust
use std::{future::Future, pin::Pin, task::{Context, Poll}};
use axum::{extract::Request, response::Response};
use tower::{Layer, Service};

#[derive(Clone)]
pub struct TimingLayer;

impl<S> Layer<S> for TimingLayer {
    type Service = TimingService<S>;
    fn layer(&self, inner: S) -> Self::Service {
        TimingService { inner }
    }
}

#[derive(Clone)]
pub struct TimingService<S> {
    inner: S,
}

impl<S> Service<Request> for TimingService<S>
where
    S: Service<Request, Response = Response> + Send + 'static,
    S::Future: Send + 'static,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request) -> Self::Future {
        let start = std::time::Instant::now();
        let fut = self.inner.call(req);
        Box::pin(async move {
            let res = fut.await?;
            tracing::info!("took {:?}", start.elapsed());
            Ok(res)
        })
    }
}

// Dùng: .layer(TimingLayer)
```

Điểm cần hiểu:

- `poll_ready` cho phép service báo "chưa sẵn sàng". Đây là cơ chế **backpressure** của Tower.
- `Box::pin` tiện nhưng tốn một lần cấp phát. Thư viện chuyên nghiệp thường tự viết `Future` bằng `pin-project`, xem [lesson 12](../../lessons/12-tower-layer/src/main.rs).

### Bẫy: layer có trạng thái bị áp lại nhiều lần

`axum::serve(listener, app)` áp lại các layer cho **mỗi kết nối TCP**. Layer không có trạng thái (log, đo giờ) thì không sao. Layer tự tạo trạng thái trong hàm `layer()` thì hỏng: `ServiceBuilder::concurrency_limit(2)` tạo một bộ đếm mới cho từng kết nối, nên 100 client có 100 bộ đếm và gần như không giới hạn gì.

```rust
use tower::limit::GlobalConcurrencyLimitLayer;

ServiceBuilder::new()
    .layer(HandleErrorLayer::new(overloaded))
    .load_shed()                                  // đầy thì trả lỗi ngay, không xếp hàng
    .layer(GlobalConcurrencyLimitLayer::new(100)) // một bộ đếm chung cho cả server
```

Khi tự viết layer, hãy tạo trạng thái **một lần** trong `new()`, cất trong `Arc`, và chỉ `clone()` nó trong `layer()`.

## Nên chọn cách nào?

| Cách | Khi nào |
| --- | --- |
| Layer có sẵn của `tower-http` | Luôn kiểm tra trước, đừng tự viết lại |
| `from_fn` / `from_fn_with_state` | 90% middleware trong ứng dụng |
| `map_request` / `map_response` | Biến đổi đơn giản một chiều |
| Tự implement `Service` + `Layer` | Viết thư viện, cần cấu hình phức tạp, hiệu năng cao |

## Bài tập

1. Thêm `TraceLayer`, `CorsLayer`, `TimeoutLayer` vào Todo API.
2. Viết middleware đo thời gian xử lý và thêm header `x-response-time`.
3. Viết middleware kiểm tra `x-api-key` từ state, chỉ áp dụng cho route `POST`/`DELETE`.
4. Viết lại bài 2 bằng `Service` + `Layer` thủ công.
