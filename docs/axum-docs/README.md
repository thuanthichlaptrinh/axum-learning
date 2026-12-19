# Tài liệu Axum (tiếng Việt)

Bộ tài liệu tự học Axum, viết theo **Axum 0.8**. Các bài đi theo thứ tự trong [lộ trình](../../README.md): đọc từ trên xuống, mỗi bài có code chạy được và phần "Lỗi hay gặp".

## Mục lục

| # | Bài | Giai đoạn |
| --- | --- | --- |
| 00 | [Giới thiệu và cài đặt](00-gioi-thieu.md) | Intern |
| 01 | [Routing](01-routing.md) | Intern |
| 02 | [Handler và Extractor](02-handler-extractor.md) | Intern |
| 03 | [Response](03-response.md) | Intern |
| 04 | [State](04-state.md) | Intern |
| 05 | [Xử lý lỗi](05-xu-ly-loi.md) | Junior |
| 06 | [Middleware và Tower](06-middleware.md) | Junior → Mid |
| 07 | [Tự viết Extractor](07-custom-extractor.md) | Mid |
| 08 | [Database với SQLx](08-database-sqlx.md) | Junior |
| 09 | [Authentication (JWT)](09-auth-jwt.md) | Junior |
| 10 | [Testing](10-testing.md) | Junior |
| 11 | [WebSocket và SSE](11-websocket-sse.md) | Mid |
| 12 | [Production](12-production.md) | Mid → Senior |
| 13 | [Observability](13-observability.md) | Senior |
| 14 | [Resilience: timeout, retry, circuit breaker](14-resilience.md) | Senior |
| 15 | [gRPC và microservice](15-grpc.md) | Senior |
| 16 | [Message queue và sự kiện](16-message-queue.md) | Senior |
| 17 | [Hiệu năng](17-performance.md) | Senior |
| 18 | [Bảo mật](18-security.md) | Senior |
| 19 | [Kiến trúc: hexagonal, saga, ADR](19-kien-truc.md) | Senior |
| 20 | [Deploy: Docker, CI/CD, Kubernetes](20-deploy.md) | Senior |
| 21 | [Đọc source của Axum, Tower và Hyper](21-doc-source.md) | Senior |
| 99 | [Cheatsheet và lỗi thường gặp](99-cheatsheet.md) | Tra cứu |

## Phiên bản dùng trong tài liệu

```toml
[dependencies]
axum = "0.8"
tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tower = "0.5"
tower-http = { version = "0.6", features = ["trace", "cors", "timeout", "fs"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
```

> Nếu bạn đọc code trên mạng viết cho Axum 0.6 hoặc 0.7, xem mục [Khác biệt giữa các phiên bản](00-gioi-thieu.md#khác-biệt-giữa-các-phiên-bản) để tránh nhầm lẫn.
