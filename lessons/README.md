# Lessons: bài tập nhỏ theo từng bài docs

Mỗi thư mục là một crate chạy được, ứng với một bài (hoặc một phần của bài) trong [docs/axum-docs](../docs/axum-docs/README.md). Đầu mỗi `main.rs` có danh sách lệnh `curl` để thử, cuối file có bài tập.

| Crate | Docs | Chạy |
| --- | --- | --- |
| `00-hello` | [00](../docs/axum-docs/00-gioi-thieu.md) | `cargo run -p lesson-00-hello` |
| `01-routing` | [01](../docs/axum-docs/01-routing.md) | `cargo run -p lesson-01-routing` |
| `02-extractors` | [02](../docs/axum-docs/02-handler-extractor.md) | `cargo run -p lesson-02-extractors` |
| `03-responses` | [03](../docs/axum-docs/03-response.md) | `cargo run -p lesson-03-responses` |
| `04-state` | [04](../docs/axum-docs/04-state.md) | `cargo run -p lesson-04-state` |
| `05-errors` | [05](../docs/axum-docs/05-xu-ly-loi.md) | `cargo run -p lesson-05-errors` |
| `06-middleware` | [06](../docs/axum-docs/06-middleware.md) | `cargo run -p lesson-06-middleware` |
| `07-custom-extractor` | [07](../docs/axum-docs/07-custom-extractor.md) | `cargo run -p lesson-07-custom-extractor` |
| `08-database` | [08](../docs/axum-docs/08-database-sqlx.md) | `docker compose up -d --wait`, rồi `cargo run -p lesson-08-database` |
| `09-auth` | [09](../docs/axum-docs/09-auth-jwt.md) | `cargo run -p lesson-09-auth` |
| `10-testing` | [10](../docs/axum-docs/10-testing.md) | `cargo test -p lesson-10-testing` |
| `11-websocket-sse` | [11](../docs/axum-docs/11-websocket-sse.md) | `cargo run -p lesson-11-websocket-sse`, mở <http://localhost:3000> ở 2 tab |
| `12-tower-layer` | [06](../docs/axum-docs/06-middleware.md#tự-viết-middleware-bằng-service--layer-nâng-cao) | `cargo run -p lesson-12-tower-layer` |
| `13-upload-streaming` | [02](../docs/axum-docs/02-handler-extractor.md), [03](../docs/axum-docs/03-response.md) | `cargo run -p lesson-13-upload-streaming` |
| `14-architecture` | [12](../docs/axum-docs/12-production.md#9-kiến-trúc-phân-tầng) | `cargo test -p lesson-14-architecture` |
| `15-background-jobs` | [12](../docs/axum-docs/12-production.md#7-background-job) | `cargo run -p lesson-15-background-jobs` |
| `16-observability` | [13](../docs/axum-docs/13-observability.md) | `docker compose --profile obs up -d`, rồi `cargo run -p lesson-16-observability` |
| `17-resilience` | [14](../docs/axum-docs/14-resilience.md) | `cargo run -p lesson-17-resilience` |
| `18-grpc` | [15](../docs/axum-docs/15-grpc.md) | `cargo run -p lesson-18-grpc` |
| `19-performance` | [17](../docs/axum-docs/17-performance.md) | `cargo run --release -p lesson-19-performance`, `cargo bench -p lesson-19-performance` |
| `20-message-queue` | [16](../docs/axum-docs/16-message-queue.md) | `docker compose up -d --wait`, rồi `cargo run -p lesson-20-message-queue` |

Bài 00–04 thuộc giai đoạn 1 (Intern), bài 05–10 thuộc giai đoạn 2 (Junior), bài 11–15 thuộc giai đoạn 3 (Mid-level), bài 16–20 thuộc giai đoạn 4 (Senior).

Tất cả đều chạy ở cổng 3000, nên mỗi lúc chỉ chạy một bài.

## Cách học một bài

1. Đọc bài docs.
2. Đọc `main.rs`, chạy thử từng lệnh `curl` ở đầu file (hoặc dùng folder tương ứng trong [Bruno collection](../docs/axum-learning-api/README.md)), đoán kết quả trước khi chạy.
3. Làm bài tập ở cuối file.
4. Thử cố tình làm sai (đổi thứ tự extractor, bỏ `Clone`...) để làm quen với lỗi compile.
