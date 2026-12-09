# Project 1: Todo API

REST API quản lý todo, lưu trong bộ nhớ. Project của giai đoạn Intern: routing, extractor, response, state, xử lý lỗi và test.

## Chạy

```bash
cargo run -p todo-api                    # cổng 3000
PORT=8080 cargo run -p todo-api          # đổi cổng
RUST_LOG=debug cargo run -p todo-api     # log chi tiết hơn
cargo test -p todo-api                   # chạy test
```

## API

| Method | Path | Mô tả | Thành công |
| --- | --- | --- | --- |
| GET | `/health` | Kiểm tra server | 200 `OK` |
| GET | `/todos?completed=&page=&limit=` | Danh sách có lọc và phân trang (`limit` mặc định 10, tối đa 100) | 200 |
| POST | `/todos` | Tạo todo `{ "title": "..." }` | 201 + `Location` |
| GET | `/todos/{id}` | Lấy một todo | 200 |
| PATCH | `/todos/{id}` | Cập nhật một phần `{ "title"?, "completed"? }` | 200 |
| DELETE | `/todos/{id}` | Xoá | 204 |

### Ví dụ

```bash
curl -i -X POST localhost:3000/todos -H 'content-type: application/json' -d '{"title":"Học Axum"}'
curl localhost:3000/todos
curl -X PATCH localhost:3000/todos/1 -H 'content-type: application/json' -d '{"completed":true}'
curl "localhost:3000/todos?completed=true"
curl -i -X DELETE localhost:3000/todos/1
```

Hoặc dùng folder **Todo API** trong [Bruno collection](../../docs/axum-learning-api/README.md): chạy cả folder để kiểm tra toàn bộ luồng tạo, sửa, xoá và các case lỗi.

### Format lỗi

Mọi lỗi, kể cả lỗi parse JSON, path hay query, đều trả cùng một format:

```json
{ "error": { "code": "NOT_FOUND", "message": "Không tìm thấy todo có id 9" } }
```

| `code` | Status | Khi nào |
| --- | --- | --- |
| `NOT_FOUND` | 404 | Không có todo, hoặc đường dẫn không tồn tại |
| `VALIDATION_ERROR` | 422 | `title` rỗng hoặc dài quá 200 ký tự |
| `INVALID_REQUEST` | 400 / 415 / 422 | JSON sai cú pháp, thiếu `Content-Type`, thiếu field, id hoặc query sai kiểu |

## Cấu trúc

```
src/
├── main.rs          # đọc PORT, khởi tạo log, chạy server
├── lib.rs           # app(): ghép router, layer, fallback
├── state.rs         # AppState: Arc<RwLock<BTreeMap>> + AtomicU64 sinh id
├── models.rs        # Todo, CreateTodo, UpdateTodo, ListQuery, Page, validate_title
├── error.rs         # AppError + IntoResponse + chuyển đổi rejection
├── extract.rs       # AppJson, AppPath, AppQuery: lỗi trả về dạng JSON
└── routes/todos.rs  # handler CRUD
tests/todos.rs       # integration test bằng oneshot
```

## Milestone

- [ ] M1: Khởi động (`/health`, đọc `PORT`)
- [ ] M2: CRUD trong bộ nhớ
- [ ] M3: Lọc và phân trang
- [ ] M4: Lỗi chuẩn (`AppError`, lỗi JSON thống nhất)
- [ ] M5: Tách module và test

Code trong thư mục này là **lời giải mẫu** cho cả 5 milestone. Để học hiệu quả, hãy tự viết lại từng milestone trong một crate riêng (ví dụ `projects/my-todo-api`), chỉ mở code mẫu khi bí. Tick checkbox khi bạn tự làm xong.

## Ghi chú thiết kế

- **`BTreeMap` thay cho `HashMap`**: giữ thứ tự theo id nên phân trang ổn định.
- **`std::sync::RwLock`** thay vì của tokio: không có `.await` trong lúc giữ khoá (xem docs bài 04).
- **`PoisonError::into_inner`**: nếu một handler panic khi đang giữ khoá, các request sau vẫn chạy được thay vì panic dây chuyền.
- **`PATCH` thay cho `PUT`**: client chỉ gửi field muốn đổi.
- **Validate trước khi lấy khoá ghi**: giữ khoá trong thời gian ngắn nhất.

## Hướng mở rộng (tự làm)

- Thêm `created_at` và `updated_at` (crate `chrono`).
- Sắp xếp `?sort=created_at&order=desc`.
- Tìm kiếm theo title `?q=...`.
- Graceful shutdown (docs bài 12).
