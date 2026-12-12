# Project 2: Blog API

REST API cho một trang blog: đăng ký, đăng nhập, viết bài, bình luận. Project của giai đoạn Junior: Postgres, JWT, validation, middleware, test với database thật, Docker và CI.

## Chạy

Chạy ở **thư mục gốc** của repo. Cần bật Docker Desktop trước.

```bash
# Làm một lần
cp .env.example .env
echo "JWT_SECRET=$(openssl rand -hex 32)" >> .env

# Mỗi lần làm việc
docker compose up -d --wait      # bật Postgres
cargo run -p blog-api            # tự chạy migration rồi mở cổng 3000
cargo test -p blog-api           # test (cũng cần Postgres)
```

Mở <http://localhost:3000/docs> để xem tài liệu và gọi thử API ngay trên trình duyệt (Swagger UI): gọi `login`, copy `access_token`, bấm **Authorize** rồi dán vào.

Chạy cả app trong container, giống production: `docker compose --profile app up --build`.

## API

🔒 = cần header `Authorization: Bearer <token>`

| Method | Path | Mô tả | Thành công |
| --- | --- | --- | --- |
| POST | `/auth/register` | Đăng ký `{ email, name, password }` | 201 |
| POST | `/auth/login` | Đăng nhập, nhận `access_token` | 200 |
| GET | `/me` 🔒 | Thông tin của tôi | 200 |
| PATCH | `/me` 🔒 | Đổi tên | 200 |
| GET | `/users/{id}` | Thông tin công khai (không có email) | 200 |
| GET | `/posts?page=&limit=&author_id=` | Danh sách bài, mới nhất trước | 200 |
| POST | `/posts` 🔒 | Viết bài `{ title, body }` | 201 + `Location` |
| GET | `/posts/{slug}` | Xem bài | 200 |
| PATCH | `/posts/{slug}` 🔒 | Sửa bài (chỉ tác giả) | 200 |
| DELETE | `/posts/{slug}` 🔒 | Xoá bài (chỉ tác giả) | 204 |
| GET | `/posts/{slug}/comments?page=&limit=` | Bình luận của bài | 200 |
| POST | `/posts/{slug}/comments` 🔒 | Viết bình luận `{ body }` | 201 |
| DELETE | `/comments/{id}` 🔒 | Xoá (người bình luận hoặc tác giả bài viết) | 204 |
| GET | `/health`, `/ready` | Server còn sống / đã kết nối được DB | 200 |

### Format lỗi

```json
{
  "error": {
    "code": "VALIDATION_ERROR",
    "message": "Dữ liệu không hợp lệ",
    "fields": { "email": ["Email không hợp lệ"] }
  }
}
```

| `code` | Status | Khi nào |
| --- | --- | --- |
| `INVALID_REQUEST` | 400 / 413 / 415 / 422 | JSON sai cú pháp, thiếu field, body quá lớn, id không phải số |
| `UNAUTHORIZED` | 401 | Thiếu token, token sai hoặc hết hạn |
| `INVALID_CREDENTIALS` | 401 | Sai email hoặc mật khẩu |
| `FORBIDDEN` | 403 | Đã đăng nhập nhưng không có quyền |
| `NOT_FOUND` | 404 | Không có bài viết, người dùng, đường dẫn... |
| `CONFLICT` | 409 | Email đã được đăng ký |
| `VALIDATION_ERROR` | 422 | Dữ liệu đúng kiểu nhưng sai quy tắc, chi tiết nằm ở `fields` |
| `INTERNAL_ERROR` | 500 | Lỗi của server, chi tiết chỉ có trong log |

## Cấu trúc

```
migrations/          # SQL tạo bảng, chạy theo thứ tự số
src/
├── main.rs          # đọc config, kết nối DB, chạy migration, mở cổng, graceful shutdown
├── lib.rs           # app(): ghép router và middleware
├── config.rs        # Config đọc từ biến môi trường
├── state.rs         # AppState { db, jwt }
├── error.rs         # AppError → response JSON
├── openapi.rs       # tài liệu Swagger
├── auth/            # password.rs (Argon2), jwt.rs
├── extract/         # ValidatedJson, Pagination, CurrentUser, AppPath, AppQuery
├── models/          # struct: dòng trong DB, body request, body response
├── routes/          # tầng HTTP
├── services/        # tầng nghiệp vụ
└── repositories/    # tầng SQL
tests/               # integration test, mỗi test một database riêng
Dockerfile
```

Một request đi qua ba tầng. Ví dụ `PATCH /posts/{slug}`:

| Tầng | File | Việc |
| --- | --- | --- |
| routes | [routes/posts.rs](src/routes/posts.rs) | Lấy user, slug, body từ request. Trả JSON. |
| services | [services/posts.rs](src/services/posts.rs) | Bài có tồn tại không? Người này có phải tác giả không? |
| repositories | [repositories/posts.rs](src/repositories/posts.rs) | Chạy câu `UPDATE` |

## Nên đọc code theo thứ tự nào?

1. `migrations/`: dữ liệu trông thế nào.
2. `main.rs` → `lib.rs`: app được lắp ráp ra sao.
3. Đi theo **một** request từ đầu đến cuối: `routes/posts.rs` (hàm `create`) → `extract/` → `services/posts.rs` → `repositories/posts.rs`.
4. `auth/` và `extract/current_user.rs`: đăng nhập hoạt động thế nào.
5. `tests/posts.rs`: mỗi test là một ví dụ về cách dùng API.

## Milestone

Code ở đây là **lời giải mẫu** cho cả 8 milestone. Hãy tự viết lại trong một crate riêng (ví dụ `projects/my-blog-api`), chỉ mở code mẫu khi bí.

- [ ] **M1: Hạ tầng** (đọc docs 08, 12, lesson 08). Xong khi: `docker compose up`, `cargo run`, log in ra đúng.
- [ ] **M2: Users** (đọc docs 08, 10). Xong khi: trùng email trả 409, test bằng `#[sqlx::test]` xanh.
- [ ] **M3: Auth** (đọc docs 07, 09, lesson 09). Xong khi: `/me` không token trả 401, có token trả user.
- [ ] **M4: Posts** (đọc docs 07). Xong khi: có test: người khác sửa/xoá bài thì 403.
- [ ] **M5: Comments, phân trang** (đọc docs 07, 08). Xong khi: `GET /posts?page=2` đúng, có `total`.
- [ ] **M6: Validation** (đọc docs 07, lesson 07). Xong khi: input sai trả 422 kèm lỗi từng field.
- [ ] **M7: Tách tầng** (đọc docs 12). Xong khi: `routes/` không còn SQL.
- [ ] **M8: Đóng gói** (đọc docs 12). Xong khi: build được Docker image, CI xanh, xem được `/docs`.

## Ghi chú thiết kế

- **`query_as` thay cho macro `query_as!`**: build được khi không có database. Đổi lại, sai SQL chỉ lộ ra lúc chạy, nên mỗi câu query đều có test đi qua.
- **Dựa vào ràng buộc `UNIQUE`** thay vì `SELECT` kiểm tra trước: hai request đăng ký cùng lúc không thể cùng lọt.
- **`User` không derive `Serialize`**: không thể lỡ tay trả `password_hash` ra client, compiler chặn.
- **Slug không đổi khi sửa tiêu đề**: link đã chia sẻ vẫn dùng được.
- **Argon2 chạy trong `spawn_blocking`**: hash tốn CPU, không được chặn thread của Tokio.
- **Giới hạn hiện tại**: JWT không thu hồi được trước khi hết hạn (mặc định 60 phút), và `/auth/login` chưa có rate limit. Cần làm cả hai trước khi đưa lên production thật.

## Hướng mở rộng (tự làm)

- Refresh token lưu trong cookie `HttpOnly`, kèm `/auth/logout` (docs 09).
- Thêm `role`, extractor `AdminUser`, cho admin xoá mọi bài (lesson 07).
- Rate limit cho `/auth/login` bằng `tower_governor` (docs 12).
- Tìm kiếm `?q=` bằng `ILIKE`, rồi nâng lên full-text search với `tsvector`.
- Đổi một query sang macro `query_as!` và thử offline mode (docs 08).
