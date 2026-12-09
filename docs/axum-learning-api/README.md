# Bruno collection

Bộ request [Bruno](https://www.usebruno.com/) để gọi thử các lesson và project. Mỗi request là một file `.bru` dạng text, nên commit vào git và xem diff được.

## Mở collection

1. Cài Bruno: `brew install bruno` (hoặc tải ở usebruno.com).
2. Mở Bruno → **Open Collection** → chọn thư mục `docs/axum-learning-api/` này.
3. Góc trên bên phải, chọn environment **local** (`baseUrl = http://localhost:3000`).

## Cách dùng

Mỗi folder ứng với một crate. Phải **chạy server của crate đó trước**, vì mọi crate đều dùng cổng 3000:

| Folder | Chạy server |
| --- | --- |
| 00 Hello | `cargo run -p lesson-00-hello` |
| 01 Routing | `cargo run -p lesson-01-routing` |
| 02 Extractors | `cargo run -p lesson-02-extractors` |
| 03 Responses | `cargo run -p lesson-03-responses` |
| 04 State | `cargo run -p lesson-04-state` |
| Todo API | `cargo run -p todo-api` |

Mở một request rồi bấm `Ctrl/Cmd + Enter` để gửi. Tab **Tests** cho biết kết quả kiểm tra, tab **Docs** có giải thích (nếu có).

## Chạy cả folder

Trong Bruno, chuột phải vào folder → **Run**. Các request chạy theo thứ tự đã đặt.

Folder **Todo API** được viết thành một luồng hoàn chỉnh: `Create todo` lưu id vào biến `todoId`, các request sau (get, update, delete) dùng lại biến đó. Vì vậy hãy chạy cả folder, hoặc gửi `Create todo` trước khi gửi các request khác.

## Chạy bằng dòng lệnh (CLI)

```bash
npm install -g @usebruno/cli

cd docs/axum-learning-api
bru run "Todo API" --env local
```

Kết quả tương tự `cargo test` nhưng gọi qua mạng thật, nên kiểm tra được cả server đang chạy.

## Thêm request mới

Tạo request trong Bruno, file `.bru` sẽ tự xuất hiện trong thư mục. Quy ước đặt tên:

- Request lỗi ghi rõ status mong đợi, ví dụ `Error - empty title (422)`.
- Mỗi request nên có ít nhất một test kiểm tra status.
- Dùng `{{baseUrl}}` thay vì ghi cứng `http://localhost:3000`.
- Không lưu secret (token, mật khẩu thật) trong file `.bru`. Khi cần, dùng file `.env` của Bruno (đã có trong `.gitignore`).
