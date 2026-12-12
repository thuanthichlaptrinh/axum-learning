# Lessons: bài tập nhỏ theo từng bài docs

Mỗi thư mục là một crate chạy được, ứng với một bài trong [docs/axum-docs](../docs/axum-docs/README.md). Đầu mỗi `main.rs` có danh sách lệnh `curl` để thử, cuối file có bài tập.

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

Bài 00–04 thuộc giai đoạn 1 (Intern), bài 05–10 thuộc giai đoạn 2 (Junior).

Tất cả đều chạy ở cổng 3000, nên mỗi lúc chỉ chạy một bài.

## Cách học một bài

1. Đọc bài docs.
2. Đọc `main.rs`, chạy thử từng lệnh `curl` ở đầu file (hoặc dùng folder tương ứng trong [Bruno collection](../docs/axum-learning-api/README.md)), đoán kết quả trước khi chạy.
3. Làm bài tập ở cuối file.
4. Thử cố tình làm sai (đổi thứ tự extractor, bỏ `Clone`...) để làm quen với lỗi compile.
