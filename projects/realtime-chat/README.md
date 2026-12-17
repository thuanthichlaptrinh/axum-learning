# Project 3: Realtime Chat

Chat nhiều phòng qua WebSocket, chạy được nhiều server cùng lúc. Project của giai đoạn Mid-level: WebSocket, SSE, Redis pub/sub, upload ảnh, Tower middleware tự viết, metric, graceful shutdown.

## Chạy

Chạy ở **thư mục gốc** của repo. Cần bật Docker Desktop trước.

```bash
# Làm một lần. Đã có .env từ blog-api thì chỉ cần thêm CHAT_DATABASE_URL và REDIS_URL từ .env.example
cp .env.example .env
echo "JWT_SECRET=$(openssl rand -hex 32)" >> .env

# Mỗi lần làm việc
docker compose up -d --wait        # bật Postgres và Redis
cargo run -p realtime-chat         # tự tạo database `chat`, chạy migration rồi mở cổng 3000
cargo test -p realtime-chat        # test (cũng cần Postgres và Redis)
```

- <http://localhost:3000>: giao diện chat. Mở thêm một cửa sổ ẩn danh, đăng ký tài khoản thứ hai rồi chat với chính mình.
- <http://localhost:3000/docs>: Swagger UI cho phần REST.

### Chạy 2 server sau nginx

```bash
docker compose --profile chat up -d --build --wait   # mở http://localhost:8088
docker compose stop chat-1                           # thử tắt một server, xem client tự nối lại
docker compose --profile chat down                   # tắt, vẫn giữ dữ liệu
```

Góc trên của giao diện có dòng `nối vào: chat-1`. Mở vài tab để có hai người nằm ở hai server khác nhau mà vẫn chat được.

## API

🔒 = cần header `Authorization: Bearer <token>`. 🎫 = cần `?ticket=` lấy từ `POST /tickets`.

| Method | Path | Mô tả | Thành công |
| --- | --- | --- | --- |
| POST | `/auth/register` | Đăng ký `{ username, password }` | 201 |
| POST | `/auth/login` | Nhận `access_token` (sống 1 giờ) | 200 |
| POST | `/tickets` 🔒 | Đổi token lấy vé, dùng **một lần** trong 30 giây | 200 |
| GET | `/rooms` 🔒 | Danh sách phòng, kèm `joined` | 200 |
| POST | `/rooms` 🔒 | Tạo phòng `{ name }`, tự vào luôn | 201 |
| POST | `/rooms/{id}/members/me` 🔒 | Vào phòng | 204 |
| DELETE | `/rooms/{id}/members/me` 🔒 | Rời phòng, mọi WebSocket của bạn ở đó bị đóng | 204 |
| GET | `/rooms/{id}/messages?before=&limit=` 🔒 | Lịch sử, mới nhất trước | 200 |
| GET | `/rooms/{id}/online` 🔒 | Ai đang online | 200 |
| POST | `/rooms/{id}/images` 🔒 | Gửi ảnh, multipart field `file`, tối đa 5 MB | 201 |
| GET | `/rooms/{id}/ws` 🎫 | WebSocket của phòng | 101 |
| GET | `/notifications` 🎫 | SSE: có người nhắc tên bạn | 200 |
| GET | `/health`, `/ready` | Server còn sống / Postgres và Redis đều ổn | 200 |
| GET | `/metrics` | Metric dạng Prometheus (nginx chặn từ bên ngoài) | 200 |

Format lỗi giống [blog-api](../blog-api/README.md#format-lỗi), nhưng không có `fields`: `{ "error": { "code": "NOT_A_MEMBER", "message": "..." } }`.

### Giao thức WebSocket

Mỗi tin là một JSON có trường `type`.

**Client gửi lên:**

```json
{ "type": "message", "body": "chào @binh" }
{ "type": "typing" }
```

**Server gửi xuống:**

| `type` | Các trường khác | Khi nào |
| --- | --- | --- |
| `welcome` | `instance` | Ngay sau khi kết nối |
| `message` | `id`, `room_id`, `user`, `body`, `image_url`, `created_at` | Có tin mới, kể cả tin của chính bạn |
| `typing` | `user` | Có người đang gõ |
| `online`, `offline` | `user` | Kết nối đầu tiên / cuối cùng của một người trong phòng |
| `left` | `user` | Có người rời hẳn phòng |
| `resync` | | Có thể đã lỡ tin, hãy tải lại lịch sử |
| `error` | `code`, `message` | Tin bạn vừa gửi bị từ chối. Kết nối vẫn mở. |

**Khi server đóng kết nối:** mã `1000` là bạn đã rời phòng, đừng nối lại. Mã `1001` là server đang tắt, hãy nối lại với vé mới.

## Một tin nhắn đi qua những đâu?

```
An ──ws──► server 1 ──► Postgres        (1. lưu)
                └─────► Redis PUBLISH   (2. phát)
                             │  mọi server đều SUBSCRIBE
             ┌───────────────┴───────────────┐
       server 1: Hub                   server 2: Hub
             └─ws─► An                       └─ws─► Bình
```

`Hub` là các kênh `tokio::sync::broadcast`, mỗi phòng một kênh. Redis nối các `Hub` lại với nhau.

## Cấu trúc

```
migrations/          # users, rooms, room_members, messages
src/
├── main.rs          # config, kết nối, graceful shutdown cho HTTP, WebSocket, SSE
├── lib.rs           # app(): ghép router, chỉ route ngắn mới có timeout
├── realtime/
│   ├── events.rs    # các loại tin
│   ├── hub.rs       # phát tin trong một server
│   ├── store.rs     # Redis: pub/sub, vé, giới hạn tốc độ, ai đang online
│   └── socket.rs    # vòng đời một WebSocket (một vòng lặp select!)
├── metrics.rs       # Tower Layer + Service + Future viết tay
├── auth.rs          # Argon2, JWT, extractor CurrentUser
├── extract.rs       # AppPath, AppQuery, AppMultipart, ValidatedJson
├── routes/          # tầng HTTP (live.rs chứa WebSocket và SSE)
├── services/        # tầng nghiệp vụ
└── repositories/    # tầng SQL
static/index.html    # giao diện, JavaScript thuần trong một file
examples/load.rs     # load test
tests/               # server thật trên cổng ngẫu nhiên, mỗi test một database
```

## Nên đọc code theo thứ tự nào?

1. `realtime/events.rs`: client và server nói với nhau những gì.
2. `realtime/hub.rs`: chat trong **một** server. Đọc cả test ở cuối file.
3. `realtime/socket.rs`: một kết nối sống và chết thế nào.
4. `services/messages.rs` (hàm `send`), rồi `realtime/store.rs`: thêm Redis để có **nhiều** server.
5. `routes/live.rs`: kiểm tra vé trước khi nâng cấp kết nối.
6. `main.rs`: tắt server mà không làm rơi ai.
7. `tests/realtime.rs`: test đầu tiên dựng hai server và cho hai người chat qua lại.

## Milestone

Code ở đây là **lời giải mẫu** cho cả 8 milestone. Hãy tự viết lại trong một crate riêng (ví dụ `projects/my-chat`), chỉ mở code mẫu khi bí.

- [ ] **M1: Chat một phòng** (docs 11, lesson 11). Chưa có database, chưa đăng nhập. Xong khi: 2 tab chat được với nhau.
- [ ] **M2: Tài khoản và phòng** (docs 08, 09, xem lại blog-api). Xong khi: chưa vào phòng mà đọc lịch sử thì nhận 403.
- [ ] **M3: Lịch sử** (docs 08). Xong khi: có phân trang bằng `before`, tải lại trang không mất tin.
- [ ] **M4: Vé cho WebSocket** (docs 11). Xong khi: có test: dùng lại một vé lần thứ hai thì nhận 401.
- [ ] **M5: Nhiều server** (docs 11). Xong khi: có test dựng 2 server, người ở server này nhận được tin từ server kia.
- [ ] **M6: Online, đang gõ, nhắc tên** (docs 11). Xong khi: mở 2 tab rồi đóng 1 tab thì vẫn online; `@ten` hiện thông báo qua SSE.
- [ ] **M7: Ảnh và chống spam** (docs 02, lesson 13). Xong khi: file HTML đổi tên thành `.png` bị từ chối (415); gửi quá nhanh nhận lỗi `TOO_MANY_REQUESTS`.
- [ ] **M8: Vận hành** (docs 06, 12, lesson 12 và 15). Xong khi: có `/metrics` bằng layer tự viết, tắt một server thì client tự nối sang server kia, load test 1000 kết nối không thiếu tin.

## Load test

```bash
ulimit -n 10000    # macOS mặc định chỉ cho mở 256 kết nối mỗi tiến trình
cargo run --release -p realtime-chat --example load -- http://localhost:8088 1000
```

Kết quả tham khảo, 2 server và nginx chạy trong Docker Desktop trên cùng một máy Mac: 1000 kết nối vào một phòng, 10 tin (10.000 lượt giao), không thiếu lượt nào, p50 30 ms, p99 51 ms. Client và server tranh nhau CPU của một máy nên con số này chỉ để so sánh trước và sau khi sửa code.

## Ghi chú thiết kế

- **Lưu trước, phát sau.** Tin đã hiện trên màn hình thì chắc chắn đã nằm trong Postgres. Redis chết thì người ở cùng server vẫn thấy tin, người ở server khác thấy khi tải lại lịch sử.
- **Client nối WebSocket trước, tải lịch sử sau**, rồi bỏ tin trùng theo `id`. Làm ngược lại thì tin gửi vào đúng khoảng giữa hai bước sẽ mất.
- **Phân trang bằng `before=<id>`** thay vì `page=2`: tin mới đến liên tục làm các trang bị xô lệch.
- **Vé thay cho token trên URL:** trình duyệt không gắn được header vào WebSocket, còn token trên URL sẽ nằm lại trong log.
- **Client chậm không làm chậm người khác:** kênh của phòng chỉ giữ 256 tin. Ai đọc không kịp thì nhận `resync` thay vì làm đầy bộ nhớ server.
- **Presence có hạn 60 giây**, gia hạn sau mỗi 20 giây. Server sập đột ngột cũng không để lại người "online ma".
- **Ảnh được nhận dạng bằng nội dung**, không tin tên file hay `Content-Type` do client khai.

### Giới hạn hiện tại

- Ảnh trong `/uploads` ai có link cũng xem được, dù tên file không đoán được.
- Kiểm tra thành viên chỉ chạy lúc mở kết nối và lúc gửi tin. JWT hết hạn thì WebSocket đang mở vẫn sống.
- Redis là điểm chết chung: không có Redis thì không lấy được vé để mở kết nối **mới**.
- `/auth/login` giới hạn theo tên đăng nhập, nên người lạ có thể cố tình làm bạn tạm không đăng nhập được (tối đa 60 giây mỗi lần).

## Hướng mở rộng (tự làm)

- Sửa và xoá tin nhắn: thêm sự kiện `edited`, `deleted`.
- Đánh dấu đã đọc và đếm tin chưa đọc.
- Phòng riêng tư, cần lời mời mới vào được.
- Chuyển ảnh sang S3 hoặc MinIO, trả link có hạn dùng.
- Thay Redis pub/sub bằng Redis Streams để server lỡ tin có thể đọc lại.
