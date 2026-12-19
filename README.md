# Axum Framework

Lộ trình học [Axum](https://github.com/tokio-rs/axum) một cách bài bản, có checklist để theo dõi tiến độ.

> Axum chỉ là một lớp mỏng nằm trên **Tokio + Hyper + Tower**. Muốn lên senior, cần hiểu cả hệ sinh thái này chứ không chỉ API của Axum.

## Mục lục

- [Giai đoạn 0: Nền tảng Rust](#giai-đoạn-0-nền-tảng-rust-24-tuần)
- [Giai đoạn 1: Intern, Axum cơ bản](#giai-đoạn-1-intern-axum-cơ-bản-23-tuần)
- [Giai đoạn 2: Junior, làm được app thật](#giai-đoạn-2-junior-làm-được-app-thật-12-tháng)
- [Giai đoạn 3: Mid-level, hiểu sâu bên trong](#giai-đoạn-3-mid-level-hiểu-sâu-bên-trong-23-tháng)
- [Giai đoạn 4: Senior, production và thiết kế hệ thống](#giai-đoạn-4-senior-production-và-thiết-kế-hệ-thống-liên-tục)
- [Cấu trúc repo](#cấu-trúc-repo)
- [Tài liệu tham khảo](#tài-liệu-tham-khảo)
- [Mẹo học](#mẹo-học)

---

## Giai đoạn 0: Nền tảng Rust (2–4 tuần)

Bắt buộc. Nếu chưa vững phần này, học Axum sẽ rất khổ vì lỗi compile khó đọc.

- [ ] Ownership, borrowing, lifetimes cơ bản
- [ ] `struct`, `enum`, `match`, `Option` / `Result`, toán tử `?`
- [ ] Trait, generics, `impl Trait`, trait bound
- [ ] `Arc`, `Mutex` / `RwLock`, `Send` / `Sync` (Axum dùng rất nhiều)
- [ ] Closure, iterator
- [ ] Async Rust: `async` / `await`, `Future`, `tokio::spawn`, `tokio::select!`

**Học ở đâu trong repo:** lý thuyết tại [docs/rust-docs](docs/rust-docs/README.md), bài tập tại [rust-basics](rust-basics/README.md).

**Tài liệu ngoài:** The Rust Book, Rust by Example, Tokio tutorial (nên làm hết phần mini-redis).

---

## Giai đoạn 1: Intern, Axum cơ bản (2–3 tuần)

### Kiến thức

- [ ] `Router`, `route`, `get` / `post` / `put` / `delete`, `nest`, `merge`
- [ ] Handler là gì, vì sao hàm async nào cũng có thể làm handler
- [ ] Extractor: `Path`, `Query`, `Json`, `Form`, `HeaderMap`, `State`
- [ ] Thứ tự extractor: cái tiêu thụ body (như `Json`) phải đặt **cuối cùng**
- [ ] Response: `impl IntoResponse`, `(StatusCode, Json<T>)`, `Html`, `Redirect`
- [ ] `serde`: `Serialize` / `Deserialize`, `#[serde(rename_all = "...")]`
- [ ] Chia sẻ state bằng `State<AppState>` kết hợp `Arc`
- [ ] Axum 0.8+: path dùng cú pháp `/{id}` thay cho `/:id`

### Project 1: Todo API

CRUD lưu trong bộ nhớ (`Arc<RwLock<HashMap<..>>>`).

- [ ] Hoàn thành

---

## Giai đoạn 2: Junior, làm được app thật (1–2 tháng)

### Kiến thức

- [ ] **Database:** `sqlx` với Postgres (migration, query macro kiểm tra lúc compile, `PgPool`, transaction). Có thể thử thêm SeaORM hoặc Diesel để so sánh.
- [ ] **Xử lý lỗi:** tự định nghĩa `AppError` và implement `IntoResponse`. Dùng `thiserror` cho lỗi thư viện, `anyhow` cho lỗi ứng dụng.
- [ ] **Validation:** crate `validator`, tự viết extractor `ValidatedJson<T>`
- [ ] **Config:** `dotenvy`, `config` hoặc `figment`, tách cấu hình theo môi trường
- [ ] **Logging:** `tracing`, `tracing-subscriber`, `TraceLayer` của `tower-http`
- [ ] **Middleware có sẵn** trong `tower-http`: CORS, compression, timeout, request-id, giới hạn body
- [ ] **Auth:** JWT (`jsonwebtoken`), hash password bằng `argon2`, cookie/session (`tower-sessions`)
- [ ] **Test:** gọi `Router` trực tiếp bằng `tower::ServiceExt::oneshot`, test DB với `#[sqlx::test]`

### Project 2: Blog API

User, đăng ký/đăng nhập bằng JWT, bài viết, comment, phân trang, Postgres, Docker Compose.

**Học ở đâu trong repo:** docs Axum bài 05 đến 10, [lessons](lessons/README.md) 05 đến 10, rồi [projects/blog-api](projects/blog-api/README.md) (chia thành 8 milestone).

- [ ] Hoàn thành

---

## Giai đoạn 3: Mid-level, hiểu sâu bên trong (2–3 tháng)

Chuyển từ "dùng được" sang "hiểu tại sao".

### Kiến thức

- [ ] **Tower:** trait `Service` và `Layer`. Tự viết middleware theo 3 cách:
  - [ ] `middleware::from_fn`
  - [ ] `middleware::from_fn_with_state`
  - [ ] Implement `Service` / `Layer` thủ công
- [ ] **Tự viết extractor:** `FromRequestParts` và `FromRequest` (ví dụ `CurrentUser` lấy từ JWT)
- [ ] Phân biệt `Extension` và `State`, biết khi nào dùng cái nào
- [ ] `#[debug_handler]` để đọc được lỗi compile của handler
- [ ] **Kiến trúc:** chia tầng handler → service → repository, dependency injection bằng trait (`Arc<dyn UserRepo>`) để mock khi test
- [ ] **Realtime:** WebSocket, Server-Sent Events
- [ ] Upload file bằng `Multipart`, streaming body
- [ ] Graceful shutdown (`with_graceful_shutdown`)
- [ ] OpenAPI / Swagger bằng `utoipa`
- [ ] Rate limiting (`tower_governor`), cache với Redis (`fred` hoặc `redis-rs`)
- [ ] Background job (`tokio::spawn`, channel, hoặc `apalis`)

### Project 3: Realtime Chat

WebSocket có auth, lưu lịch sử chat, Redis pub/sub, tài liệu OpenAPI.

**Học ở đâu trong repo:** docs Axum bài 06 (phần nâng cao), 07, 11, 12, [lessons](lessons/README.md) 11 đến 15, rồi [projects/realtime-chat](projects/realtime-chat/README.md) (chia thành 8 milestone).

- [ ] Hoàn thành

---

## Giai đoạn 4: Senior, production và thiết kế hệ thống (liên tục)

**Học ở đâu trong repo:** docs Axum bài 13 đến 21, [lessons](lessons/README.md) 16 đến 20, rồi [projects/mini-ecommerce](projects/mini-ecommerce/README.md) (chia thành 8 milestone).

### Observability

- [ ] OpenTelemetry (trace, metric), Prometheus
- [ ] Log có cấu trúc, propagate trace-id giữa các service

### Hiệu năng

- [ ] Benchmark: `criterion`, `oha` / `wrk`
- [ ] Profiling: `flamegraph`, `tokio-console`
- [ ] Tránh block runtime (`spawn_blocking`), cấu hình connection pool

### Độ tin cậy

- [ ] Timeout, retry, circuit breaker
- [ ] Backpressure: `ConcurrencyLimit`, `LoadShed`

### Bảo mật

- [ ] OWASP, chống SQL injection, CSRF, giới hạn kích thước request
- [ ] Quản lý secret, `cargo audit` / `cargo deny`

### Kiến trúc

- [ ] Clean / Hexagonal architecture
- [ ] Cargo workspace nhiều crate
- [ ] Microservice với gRPC (`tonic`, cũng chạy trên Tower)
- [ ] Message queue (Kafka, NATS)

### Deploy

- [ ] Docker multi-stage build (image distroless hoặc musl)
- [ ] CI/CD bằng GitHub Actions: `clippy`, `fmt`, test, coverage
- [ ] Kubernetes với health/readiness probe

### Kỹ năng senior

- [ ] Đọc source code của Axum, Tower, Hyper
- [ ] Review code, mentor người khác
- [ ] Viết tài liệu thiết kế (ADR)

### Project 4 (capstone): Mini e-commerce

Vài service (auth, order, payment giả lập) giao tiếp qua gRPC hoặc queue, có observability đầy đủ, CI/CD và load test.

- [ ] Hoàn thành

---

## Cấu trúc repo

Cả repo là một cargo workspace: mỗi bài học và mỗi project là một crate riêng, dùng chung phiên bản dependency khai báo ở `Cargo.toml` gốc.

```
axum-learning/
├── Cargo.toml              # workspace + [workspace.dependencies]
├── docker-compose.yml      # Postgres (55432), Redis (56379), NATS (54222), Jaeger, Prometheus, nginx
├── .env.example            # mẫu cấu hình, copy thành .env
├── deny.toml               # luật kiểm tra thư viện: lỗ hổng, giấy phép, nguồn tải
├── .github/workflows/      # CI (mỗi lần push) và release (khi đẩy tag v*)
├── docker/                 # cấu hình cho Postgres, nginx, Prometheus
├── docs/
│   ├── rust-docs/          # lý thuyết Rust cơ bản (giai đoạn 0)
│   ├── axum-docs/          # tài liệu Axum tiếng Việt
│   └── axum-learning-api/  # Bruno collection để gọi thử API
├── rust-basics/            # bài tập Rust cơ bản: ownership, borrowing... async
├── lessons/                # bài tập nhỏ theo từng bài docs Axum
│   ├── 00-hello/
│   ├── 01-routing/
│   ├── 02-extractors/
│   ├── 03-responses/
│   ├── 04-state/
│   ├── 05-errors/
│   ├── 06-middleware/
│   ├── 07-custom-extractor/
│   ├── 08-database/        # cần Postgres
│   ├── 09-auth/
│   ├── 10-testing/
│   ├── 11-websocket-sse/
│   ├── 12-tower-layer/
│   ├── 13-upload-streaming/
│   ├── 14-architecture/
│   ├── 15-background-jobs/
│   ├── 16-observability/
│   ├── 17-resilience/
│   ├── 18-grpc/
│   ├── 19-performance/
│   └── 20-message-queue/   # cần NATS
└── projects/
    ├── todo-api/           # Project 1 (giai đoạn 1)
    ├── blog-api/           # Project 2 (giai đoạn 2, cần Postgres)
    ├── realtime-chat/      # Project 3 (giai đoạn 3, cần Postgres và Redis)
    └── mini-ecommerce/     # Project 4 (giai đoạn 4, gồm 4 service)
```

### Chạy

```bash
cargo run -p rust-01-ownership      # demo Rust cơ bản
cargo test -p rust-01-ownership     # kiểm tra bài tập Rust cơ bản
cargo run -p lesson-01-routing      # chạy một bài Axum
cargo run -p todo-api               # chạy project
cargo test -p todo-api              # test một crate
cargo test --workspace              # test tất cả (cần Postgres, Redis, NATS và .env)
cargo test -p lesson-12-tower-layer # phần lớn lesson không cần Docker để chạy test
```

Lesson 08 và blog-api cần Postgres, realtime-chat cần thêm Redis, lesson 20 và mini-ecommerce cần thêm NATS (bật Docker Desktop trước):

```bash
docker compose up -d --wait                             # bật Postgres, Redis và NATS
cp .env.example .env                                    # chỉ làm một lần
echo "JWT_SECRET=$(openssl rand -hex 32)" >> .env       # chỉ làm một lần
docker compose down                                     # tắt, vẫn giữ dữ liệu
```

Gọi thử API bằng Bruno: mở thư mục `docs/axum-learning-api/` trong Bruno, chọn environment `local`. Xem [docs/axum-learning-api/README.md](docs/axum-learning-api/README.md).

Thêm crate mới thì nhớ khai báo đường dẫn của nó trong `members` ở `Cargo.toml` gốc.

---

## Tài liệu tham khảo

| Tài liệu | Ghi chú |
| --- | --- |
| [Axum examples](https://github.com/tokio-rs/axum/tree/main/examples) | Nguồn tốt nhất, có ví dụ cho gần như mọi tính năng |
| [docs.rs/axum](https://docs.rs/axum) | Đọc kỹ các mục `extract`, `middleware`, `error_handling` |
| [Tokio tutorial](https://tokio.rs/tokio/tutorial) | Nền tảng async |
| [Tower: Inventing the Service trait](https://tokio.rs/blog/2021-05-14-inventing-the-service-trait) | Hiểu bản chất middleware |
| *Zero To Production in Rust* (Luca Palmieri) | Dùng actix-web nhưng tư duy production rất đáng học, có thể viết lại bằng Axum |
| The Rust Book, Rust by Example | Nền tảng Rust |

---

## Mẹo học

1. **Code tay, đừng copy.** Lỗi compile chính là thầy dạy giỏi nhất.
2. Mỗi tuần làm xong một bài và viết README tóm tắt.
3. Gặp lỗi trait bound khó hiểu thì thêm `#[debug_handler]` vào handler.
4. Sau giai đoạn 2, tập đọc source code của các extractor có sẵn.
