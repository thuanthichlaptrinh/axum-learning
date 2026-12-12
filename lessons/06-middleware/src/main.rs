//! Bài 06: Middleware. Xem docs/axum-docs/06-middleware.md
//!
//! Chạy:  cargo run -p lesson-06-middleware
//! Thử:
//!   curl -i localhost:3000/                 (xem header x-response-time và x-request-id)
//!   curl -i localhost:3000/slow             (408 sau 2 giây: TimeoutLayer cắt request)
//!   curl -i localhost:3000/admin            (401: thiếu API key)
//!   curl -i localhost:3000/admin -H 'x-api-key: secret'     (200)
//!   curl -i localhost:3000/khong-co         (404, không phải 401: nhờ route_layer)
//!   curl -i localhost:3000/ -H 'origin: http://localhost:5173'    (có header CORS)

use std::time::{Duration, Instant};

use axum::{
    Extension, Router,
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::Response,
    routing::get,
};
use tower::ServiceBuilder;
use tower_http::{
    cors::CorsLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

#[derive(Clone)]
struct AppState {
    api_key: &'static str,
}

/// Dữ liệu middleware gắn vào request để handler dùng
#[derive(Clone)]
struct Admin {
    name: &'static str,
}

// ---------- Middleware tự viết ----------

/// Đo thời gian xử lý. Code trước `next.run` chạy lúc request ĐI VÀO,
/// code sau `next.run` chạy lúc response ĐI RA.
async fn response_time(req: Request, next: Next) -> Response {
    let start = Instant::now();

    let mut res = next.run(req).await; // gọi lớp bên trong (layer kế tiếp hoặc handler)

    let ms = format!("{}ms", start.elapsed().as_millis());
    if let Ok(value) = HeaderValue::from_str(&ms) {
        res.headers_mut().insert("x-response-time", value);
    }
    res
}

/// Chặn request không có API key. Không gọi `next.run` nghĩa là handler không chạy.
async fn require_api_key(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let key = headers.get("x-api-key").and_then(|v| v.to_str().ok());
    if key != Some(state.api_key) {
        return Err(StatusCode::UNAUTHORIZED);
    }

    // Truyền dữ liệu xuống handler, lấy ra bằng Extension<Admin>
    req.extensions_mut().insert(Admin { name: "Sếp" });
    Ok(next.run(req).await)
}

// ---------- Handler ----------

async fn index() -> &'static str {
    "Xin chào"
}

async fn slow() -> &'static str {
    tokio::time::sleep(Duration::from_secs(10)).await;
    "xong" // không bao giờ tới đây vì timeout là 2 giây
}

async fn admin(Extension(admin): Extension<Admin>) -> String {
    format!("Chào {}", admin.name)
}

#[tokio::main]
async fn main() {
    // Mặc định hiện log debug của tower_http để thấy TraceLayer hoạt động
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,tower_http=debug".into()),
        )
        .init();

    let state = AppState { api_key: "secret" };

    let admin_routes = Router::new()
        .route("/admin", get(admin))
        // route_layer: chỉ bọc các route khai báo phía trên
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_api_key,
        ));

    // ServiceBuilder: đọc từ trên xuống, trên cùng chạy TRƯỚC
    let middleware_stack = ServiceBuilder::new()
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid)) // 1. sinh x-request-id
        .layer(PropagateRequestIdLayer::x_request_id()) //          2. chép id sang response
        .layer(TraceLayer::new_for_http()) //                       3. log request/response
        .layer(middleware::from_fn(response_time)) //               4. đo thời gian
        .layer(CorsLayer::new().allow_origin(HeaderValue::from_static("http://localhost:5173"))) //                                                        5. CORS cho frontend
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(2),
        )); //                                                      6. quá 2 giây thì trả 408

    let app = Router::new()
        .route("/", get(index))
        .route("/slow", get(slow))
        .merge(admin_routes)
        .layer(middleware_stack)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app).await.unwrap();
}

// BÀI TẬP:
// 1. Đổi `route_layer` thành `layer` rồi gọi lại /khong-co. Vì sao kết quả khác?
// 2. Chuyển `response_time` xuống dưới TimeoutLayer, gọi /slow.
//    Header x-response-time còn xuất hiện không? Vì sao?
// 3. Viết middleware chặn mọi request có header `user-agent` chứa "curl" (trả 403).
