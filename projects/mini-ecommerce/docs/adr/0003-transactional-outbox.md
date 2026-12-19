# 3. Phát sự kiện bằng transactional outbox

Trạng thái: chấp nhận

## Bối cảnh

Khi đơn được chốt, order phải vừa ghi database vừa báo cho NATS. Hai hệ thống, không có transaction chung. Làm lần lượt thì sập ở giữa sẽ mất sự kiện (khách không được báo) hoặc báo sai (database đã rollback).

## Lựa chọn

1. Ghi database rồi publish: có thể mất sự kiện.
2. Đọc WAL của Postgres (CDC, ví dụ Debezium): chắc chắn, nhưng thêm một hệ thống lớn phải vận hành.
3. Outbox: ghi sự kiện vào một bảng trong cùng transaction, một worker gửi đi sau.

## Quyết định

Chọn outbox. Worker chạy ngay trong tiến trình order, hỏi bảng mỗi 200 ms, dùng `FOR UPDATE SKIP LOCKED` để chạy được nhiều instance.

## Hệ quả

- Được: NATS chết bao lâu cũng không mất sự kiện, và không ảnh hưởng việc mua hàng.
- Mất: sự kiện đến trễ tối đa khoảng 200 ms. Có thể gửi trùng, nên **mọi bên nhận phải idempotent**. Khi nhiều instance cùng gửi thì thứ tự giữa các đơn không được đảm bảo.
- Việc còn nợ: bảng outbox lớn mãi, cần một job xoá các dòng đã gửi quá 7 ngày.
