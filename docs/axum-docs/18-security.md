# 18. Bảo mật

Rust chặn giúp lỗi bộ nhớ. Nó **không** chặn lỗi logic, mà phần lớn lỗ hổng web là lỗi logic. Dưới đây là các nhóm chính của OWASP Top 10, đối chiếu với code trong repo.

## 1. Sai quyền truy cập (đứng đầu OWASP)

Đăng nhập rồi không có nghĩa là được xem mọi thứ. Lỗi kinh điển: đổi `/orders/1` thành `/orders/2` là xem được đơn của người khác.

```rust
// Điều kiện user_id nằm ngay trong câu SQL: quên kiểm tra cũng không lộ
"SELECT ... FROM orders WHERE id = $1 AND user_id = $2"
```

Trả 404 thay vì 403 cho tài nguyên của người khác, để không tiết lộ là nó tồn tại. **Mỗi endpoint cần một test "người khác thì không được"**.

## 2. Injection

```rust
sqlx::query("SELECT * FROM users WHERE email = $1").bind(email)        // an toàn
sqlx::query(&format!("SELECT * FROM users WHERE email = '{email}'"))   // sqlx 0.9 không cho biên dịch
```

Với HTML thì dùng `textContent`, không dùng `innerHTML` (xem giao diện của realtime-chat).

## 3. Xác thực

- Hash mật khẩu bằng Argon2, chạy trong `spawn_blocking`.
- Sai email và sai mật khẩu phải trả lời giống nhau, và **mất thời gian như nhau**.
- Giới hạn số lần thử đăng nhập: ở gateway ([shop-gateway.conf](../../docker/shop-gateway.conf)) hoặc bằng Redis (realtime-chat).

### JWT giữa nhiều service

| | HS256 (một secret chung) | EdDSA / RS256 (cặp khoá) |
| --- | --- | --- |
| Ai tạo được token | Mọi service có secret | Chỉ auth |
| Ai kiểm tra được | Mọi service có secret | Bất kỳ ai, bằng khoá công khai |
| Một service bị lộ | Kẻ xấu giả được mọi người dùng | Không giả được token |

Nhiều service thì dùng cặp khoá, công bố khoá công khai ở `/.well-known/jwks.json`. Khi kiểm tra:

- **Ghi cứng thuật toán**, đừng đọc `alg` từ token.
- Kiểm tra `iss`, `aud`, `exp`.
- Token sống ngắn (15 phút), vì không thu hồi được.

Code: [token.rs](../../projects/mini-ecommerce/auth/src/token.rs) (ký), [auth.rs](../../projects/mini-ecommerce/order/src/adapters/auth.rs) (kiểm tra).

## 4. CSRF

Trang xấu làm trình duyệt của bạn gửi request tới trang thật, và **cookie tự đi theo**. Nếu xác thực bằng header `Authorization` thì không bị, vì trình duyệt không tự gắn header đó. Nếu dùng cookie thì đặt `SameSite=Lax` (hoặc `Strict`), `HttpOnly`, `Secure`, và kiểm tra header `Origin` ở các request ghi dữ liệu.

## 5. Dùng quá nhiều tài nguyên

- `DefaultBodyLimit`, `TimeoutLayer`, giới hạn `limit` khi phân trang.
- Giới hạn cả số phần tử trong mảng JSON (giỏ hàng tối đa 20 dòng).
- Cẩn thận tràn số khi cộng dồn số lượng: xem test `rejects_bad_carts`.

## 6. Secret

- Không commit. Lỡ commit thì phải **đổi secret**, xoá commit không đủ.
- Không `derive(Debug)` cho struct chứa secret, để không lỡ in ra log.
- Mỗi service chỉ nhận secret nó cần. Trong `docker-compose.yml`, chỉ `auth` có khoá ký.
- Production: Kubernetes Secret kết hợp Vault, hoặc dịch vụ quản lý secret của cloud.

## 7. Thư viện bên thứ ba

```bash
cargo install --locked cargo-deny
cargo deny check
```

Kiểm tra lỗ hổng đã công bố, giấy phép và nguồn tải. Cấu hình ở [deny.toml](../../deny.toml), chạy tự động trong CI. Ví dụ thật trong repo này: nó phát hiện `chrono` đã ngừng được bảo trì. Đó không phải lỗ hổng, nên tạm bỏ qua **có ghi lý do**, và lên kế hoạch thay.

## 8. Container và mạng

- Image distroless, chạy bằng user thường, hệ thống file chỉ đọc.
- `/metrics` và `/health` ở cổng riêng, không qua gateway.
- NetworkPolicy: chỉ `order` gọi được `payment`.
- Log không chứa mật khẩu, token, vé kết nối.

## Bài tập

1. Với mỗi endpoint của blog-api, viết ra: ai được gọi, và test nào chứng minh người khác không được.
2. Thêm khoá thứ hai vào JWKS của service auth để đổi khoá mà không ai bị đăng xuất.
3. Chạy `cargo deny check advisories`, đọc một thông báo RUSTSEC bất kỳ.
