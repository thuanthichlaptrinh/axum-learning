# 12. Production

Những thứ cần có để app Axum chạy ổn định ngoài môi trường thật.

## 1. Cấu hình

Đọc cấu hình từ biến môi trường, có kiểu rõ ràng và báo lỗi sớm ngay khi khởi động:

```rust
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub jwt_secret: String,
    #[serde(default = "default_log")]
    pub rust_log: String,
}
fn default_log() -> String { "info".into() }

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();
        Ok(envy::from_env::<Config>()?)   // crate envy: PORT → port, DATABASE_URL → database_url
    }
}
```

Cấu hình phức tạp hơn (file + env, nhiều môi trường) thì dùng `config` hoặc `figment`.

## 2. Logging với `tracing`

```rust
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

fn init_tracing() {
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,tower_http=debug".into()))
        .with(tracing_subscriber::fmt::layer().json())   // JSON khi chạy production
        .init();
}
```

```rust
#[tracing::instrument(skip(db))]          // tự tạo span chứa tham số của hàm
async fn get_user(db: &PgPool, id: i64) -> sqlx::Result<User> {
    tracing::debug!("querying user");
    // ...
}
```

- Điều chỉnh mức log bằng `RUST_LOG=debug cargo run` hoặc `RUST_LOG=my_app=debug,sqlx=warn`.
- Dùng `TraceLayer` (bài 06) để log mọi request, kèm `x-request-id` để truy vết.
- `skip(...)` các tham số lớn hoặc nhạy cảm (password, token).

## 3. Graceful shutdown

> Code chạy được của mục 3 và mục 7: [lessons/15-background-jobs](../../lessons/15-background-jobs/src/main.rs).

Khi nhận tín hiệu tắt (Ctrl+C, hoặc SIGTERM từ Docker/Kubernetes), server ngừng nhận kết nối mới nhưng **chờ các request đang chạy xong**:

```rust
use tokio::signal;

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c().await.expect("không cài được handler Ctrl+C");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("không cài được handler SIGTERM")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("đang tắt server...");
}

axum::serve(listener, app)
    .with_graceful_shutdown(shutdown_signal())
    .await?;
```

Kết hợp với `TimeoutLayer` để request không treo mãi khiến server không tắt được.

## 4. Health check

```rust
async fn health() -> StatusCode { StatusCode::OK }                // liveness: process còn sống

async fn ready(State(db): State<PgPool>) -> StatusCode {          // readiness: sẵn sàng nhận traffic
    match sqlx::query("SELECT 1").execute(&db).await {
        Ok(_) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}

Router::new()
    .route("/health", get(health))
    .route("/ready", get(ready))
```

## 5. Rate limiting

```toml
tower_governor = "0.7"
```

```rust
use std::sync::Arc;
use tower_governor::{governor::GovernorConfigBuilder, GovernorLayer};

let conf = Arc::new(
    GovernorConfigBuilder::default()
        .per_second(2)      // nạp lại 1 lượt mỗi 2 giây
        .burst_size(5)      // tối đa 5 request liên tiếp
        .finish()
        .unwrap(),
);

let auth_routes = Router::new()
    .route("/login", post(login))
    .layer(GovernorLayer::new(conf));
```

Mặc định giới hạn theo IP, nên cần `into_make_service_with_connect_info::<SocketAddr>()`. Đứng sau proxy thì dùng key extractor đọc `X-Forwarded-For`. Chạy nhiều instance thì cần rate limit chung qua Redis hoặc ở tầng API gateway.

## 6. Không chặn runtime

Tokio chạy nhiều task trên ít thread. Một task làm việc nặng **không có `.await`** sẽ chặn mọi task khác trên thread đó.

| Việc | Cách xử lý |
| --- | --- |
| Hash password, nén ảnh, tính toán nặng | `tokio::task::spawn_blocking` |
| Đọc/ghi file | `tokio::fs` (bên trong dùng `spawn_blocking`) |
| Gọi thư viện sync (driver cũ) | `spawn_blocking` |
| `std::thread::sleep` | ❌ Dùng `tokio::time::sleep` |

Dùng `tokio-console` để phát hiện task bị chặn lâu.

## 7. Background job

```rust
// Job định kỳ, chạy cùng tiến trình
tokio::spawn({
    let db = pool.clone();
    async move {
        let mut interval = tokio::time::interval(Duration::from_secs(3600));
        loop {
            interval.tick().await;
            if let Err(e) = cleanup_expired_tokens(&db).await {
                tracing::error!(?e, "cleanup failed");
            }
        }
    }
});
```

Job quan trọng (gửi email, xử lý thanh toán) cần có hàng đợi bền vững để không mất khi restart: dùng `apalis`, hoặc tự làm bảng job trong Postgres (`SELECT ... FOR UPDATE SKIP LOCKED`).

## 8. OpenAPI / Swagger

```toml
utoipa = { version = "6", features = ["axum_extras", "chrono"] }
utoipa-swagger-ui = { version = "10", features = ["axum", "vendored"] }   # vendored: không tải file từ mạng lúc build
```

```rust
use utoipa::{OpenApi, ToSchema};
use utoipa_swagger_ui::SwaggerUi;

#[derive(Serialize, ToSchema)]
struct User { id: i64, name: String }

#[utoipa::path(get, path = "/users/{id}", responses((status = 200, body = User)))]
async fn get_user(Path(id): Path<i64>) -> Json<User> { /* ... */ }

#[derive(OpenApi)]
#[openapi(paths(get_user), components(schemas(User)))]
struct ApiDoc;

let app = Router::new()
    .route("/users/{id}", get(get_user))
    .merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", ApiDoc::openapi()));
```

Mở `http://localhost:3000/docs` để xem. Hãy kiểm tra phiên bản tương thích giữa `utoipa`, `utoipa-swagger-ui` và `axum` trên crates.io.

## 9. Kiến trúc phân tầng

> Code chạy được: [lessons/14-architecture](../../lessons/14-architecture/src/lib.rs).

```
src/
├── main.rs            // đọc config, khởi tạo, chạy server
├── lib.rs             // pub fn app(state) -> Router
├── config.rs
├── error.rs           // AppError
├── state.rs           // AppState
├── routes/            // handler: chỉ parse input, gọi service, trả response
├── services/          // logic nghiệp vụ
├── repositories/      // truy cập DB
├── models/            // struct dữ liệu
└── extractors/        // CurrentUser, ValidatedJson, Pagination
```

Nguyên tắc:

- **Handler mỏng**: không chứa SQL hay logic nghiệp vụ.
- **Service** không biết gì về HTTP (không dùng `StatusCode`, `Json`).
- **Repository** chỉ làm việc với DB.
- Phụ thuộc vào **trait** để dễ thay thế và test (bài 10).

Dự án lớn có thể tách thành cargo workspace: `crates/api`, `crates/domain`, `crates/infra`.

## 10. Docker

```dockerfile
# Dockerfile
FROM rust:1-slim AS builder
WORKDIR /app

# Cache dependencies
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs && cargo build --release && rm -rf src

COPY . .
ENV SQLX_OFFLINE=true
RUN touch src/main.rs && cargo build --release

FROM gcr.io/distroless/cc-debian12
COPY --from=builder /app/target/release/my-app /usr/local/bin/my-app
COPY --from=builder /app/migrations /migrations
EXPOSE 3000
CMD ["my-app"]
```

Có thể dùng `cargo-chef` để cache dependency tốt hơn.

## 11. CI (GitHub Actions)

```yaml
# .github/workflows/ci.yml
name: CI
on: [push, pull_request]

jobs:
  test:
    runs-on: ubuntu-latest
    services:
      postgres:
        image: postgres:17
        env: { POSTGRES_USER: app, POSTGRES_PASSWORD: app, POSTGRES_DB: app }
        ports: ["5432:5432"]
        options: --health-cmd pg_isready --health-interval 5s --health-retries 10
    env:
      DATABASE_URL: postgres://app:app@localhost:5432/app
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with: { components: "clippy, rustfmt" }
      - uses: Swatinem/rust-cache@v2
      - run: cargo fmt --check
      - run: cargo clippy --all-targets -- -D warnings
      - run: cargo test
```

Thêm `cargo audit` hoặc `cargo deny check` để quét lỗ hổng bảo mật trong dependency.

## 12. Hiệu năng

- Build release: `cargo build --release`. Có thể bật thêm `lto = true` và `codegen-units = 1` trong `[profile.release]`.
- Load test: `oha -z 30s -c 100 http://localhost:3000/health`.
- Profiling: `cargo flamegraph`, `tokio-console`.
- Connection pool: `max_connections` vừa đủ, không vượt giới hạn kết nối của Postgres khi nhân với số instance.
- Allocator: thử `mimalloc` nếu cấp phát bộ nhớ là nút cổ chai.

## 13. Observability nâng cao

> Học kỹ ở [bài 13](13-observability.md).

- **OpenTelemetry** (`opentelemetry`, `tracing-opentelemetry`) để gửi trace sang Jaeger/Tempo.
- **Metrics** cho Prometheus (`metrics`, `metrics-exporter-prometheus`): số request, latency p50/p95/p99, số lỗi.
- Truyền `traceparent` giữa các service để theo dõi một request đi qua nhiều service.

## Checklist trước khi lên production

- [ ] Cấu hình qua env, không hard-code secret
- [ ] Log JSON có request-id, không log dữ liệu nhạy cảm
- [ ] Graceful shutdown
- [ ] `/health` và `/ready`
- [ ] Timeout, giới hạn body, CORS chặt chẽ (không `Any` ở production)
- [ ] Rate limit endpoint nhạy cảm
- [ ] Không có tác vụ nặng chặn runtime
- [ ] Chạy migration tự động hoặc qua pipeline
- [ ] CI gồm fmt, clippy, test, audit
- [ ] Docker image nhỏ, chạy bằng user không phải root
