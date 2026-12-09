# 00. Giới thiệu và cài đặt

## Axum là gì?

Axum là web framework của đội Tokio. Điểm đặc biệt:

- **Không có macro định tuyến.** Route được khai báo bằng code Rust thường, handler là hàm async bình thường.
- **Extractor** giúp lấy dữ liệu từ request (path, query, body, header...) theo kiểu khai báo: muốn gì thì ghi vào tham số hàm.
- **Xây trên Tower.** Mọi middleware của hệ sinh thái Tower (`tower`, `tower-http`) đều dùng được, không cần middleware riêng cho Axum.

## Hệ sinh thái bên dưới

```
┌────────────────────────────┐
│ Axum   (routing, extractor)│
├────────────────────────────┤
│ Tower  (Service, Layer)    │  ← middleware
├────────────────────────────┤
│ Hyper  (HTTP/1, HTTP/2)    │
├────────────────────────────┤
│ Tokio  (async runtime, I/O)│
└────────────────────────────┘
```

| Crate | Vai trò |
| --- | --- |
| `tokio` | Runtime async: chạy future, TCP, timer |
| `hyper` | Cài đặt giao thức HTTP |
| `tower` | Trait `Service` và `Layer`, nền của middleware |
| `tower-http` | Middleware HTTP có sẵn: CORS, trace, timeout, nén, phục vụ file tĩnh |
| `axum` | Routing, extractor, response |
| `axum-extra` | Tiện ích phụ: `TypedHeader`, cookie, `Query` nâng cao |

## Cài đặt

1. Cài Rust qua rustup:

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

2. Tạo project:

   ```bash
   cargo new hello-axum
   cd hello-axum
   cargo add axum
   cargo add tokio --features full
   ```

## Hello World

```rust
// src/main.rs
use axum::{routing::get, Router};

#[tokio::main]
async fn main() {
    // 1. Khai báo route
    let app = Router::new().route("/", get(hello));

    // 2. Mở cổng TCP
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .unwrap();
    println!("Đang chạy tại http://localhost:3000");

    // 3. Chạy server
    axum::serve(listener, app).await.unwrap();
}

async fn hello() -> &'static str {
    "Xin chào Axum!"
}
```

```bash
cargo run
curl http://localhost:3000   # Xin chào Axum!
```

### Giải thích

- `#[tokio::main]` biến `main` thành hàm async và khởi động runtime Tokio.
- `Router::new().route(path, method_router)` gắn handler vào đường dẫn. `get(hello)` nghĩa là "khi có request GET thì gọi `hello`".
- `axum::serve` nhận listener và router, rồi chạy vòng lặp xử lý kết nối.

## Tự động reload khi sửa code

```bash
cargo install cargo-watch
cargo watch -x run
```

Hoặc dùng `bacon` (`cargo install bacon`, rồi chạy `bacon run`).

## Khác biệt giữa các phiên bản

Code trên mạng thường viết cho phiên bản cũ. Những thay đổi quan trọng nhất:

| Chủ đề | 0.6 | 0.7 | 0.8 |
| --- | --- | --- | --- |
| Chạy server | `axum::Server::bind(&addr).serve(app.into_make_service())` | `axum::serve(listener, app)` | như 0.7 |
| Tham số path | `/:id` | `/:id` | **`/{id}`** |
| Wildcard | `/*rest` | `/*rest` | **`/{*rest}`** |
| Tự viết extractor | cần `#[async_trait]` | cần `#[async_trait]` | **không cần**, dùng `async fn` trực tiếp |
| `Request` | `Request<B>` có generic body | `axum::extract::Request` | như 0.7 |
| `Next` trong middleware | `Next<B>` | `Next` | như 0.7 |
| `TypedHeader` | trong `axum` | chuyển sang `axum-extra` | như 0.7 |
| `Option<T>` làm extractor | luôn trả `None` khi lỗi | như 0.6 | T phải implement `OptionalFromRequestParts`; lỗi thật sẽ trả về rejection thay vì bị nuốt |

## Bài tập

1. Chạy Hello World.
2. Thêm route `/health` trả về `"OK"`.
3. Đổi cổng sang 8080, đọc từ biến môi trường `PORT` (gợi ý: `std::env::var("PORT")`).
