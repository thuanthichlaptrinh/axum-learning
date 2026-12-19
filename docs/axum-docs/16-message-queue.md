# 16. Message queue và sự kiện

> **Code chạy được của bài này:** [lessons/20-message-queue](../../lessons/20-message-queue/src/main.rs) (cần `docker compose up -d --wait`). Bản đầy đủ với database: [mini-ecommerce](../../projects/mini-ecommerce/README.md).

## Gọi trực tiếp hay gửi tin?

| | gRPC / HTTP | Message queue |
| --- | --- | --- |
| Ý nghĩa | "Làm việc này **và trả lời tôi**" | "Việc này **đã xảy ra**, ai quan tâm thì xử lý" |
| Bên kia đang chết | Lỗi ngay | Tin nằm chờ |
| Thêm bên nhận mới | Phải sửa bên gửi | Không cần sửa gì |
| Dùng cho | Cần kết quả để đi tiếp (thu tiền) | Việc làm sau cũng được (gửi email, thống kê) |

Repo này dùng **NATS JetStream**: một file chạy duy nhất, nhẹ. Kafka hợp khi có luồng dữ liệu rất lớn và cần đọc lại lịch sử dài ngày. Các khái niệm bên dưới đúng cho cả hai.

## Khái niệm

- **Subject**: địa chỉ của tin, ví dụ `orders.paid`.
- **Stream**: nơi lưu tin xuống đĩa.
- **Consumer**: vị trí đọc của một nhóm worker. Hai nhóm khác nhau đều nhận đủ mọi tin. Các worker cùng nhóm thì chia nhau.
- **Ack**: "tôi làm xong rồi". Không ack thì tin được giao lại.

NATS thường (không JetStream) giống Redis pub/sub: ai không có mặt thì lỡ tin.

## Ít nhất một lần

Worker gửi email xong, rồi sập **trước khi** kịp ack. Tin sẽ được giao lại. Không có cách nào tránh được chuyện này, chỉ có cách **chịu được nó**: worker phải idempotent.

```sql
-- event_id là khoá chính. Tin trùng thì rows_affected = 0, bỏ qua.
INSERT INTO notifications (event_id, ...) VALUES ($1, ...) ON CONFLICT DO NOTHING
```

## Khi xử lý thất bại

| Tình huống | Trả lời |
| --- | --- |
| Xong | `Ack` |
| Lỗi tạm thời (database bận) | `Nak(delay)`: giao lại sau, chờ lâu dần |
| Tin hỏng, đọc không được | `Term`: đừng giao lại |
| Thử mãi không xong | Cất vào **dead letter** cho con người xem, rồi `Term` |

Quên nhánh cuối thì một tin hỏng sẽ quay vòng vĩnh viễn.

## Transactional outbox

Đoạn code này có lỗi, dù nhìn rất bình thường:

```rust
db.update_order_paid().await?;
nats.publish("orders.paid").await?;   // sập ngay trước dòng này → không ai biết đơn đã trả tiền
```

Đảo thứ tự cũng sai: đã báo tin rồi mà database lại rollback. Hai hệ thống, không có transaction chung.

**Cách giải:** ghi tin vào một bảng `outbox` **trong cùng transaction** với dữ liệu. Một worker đọc bảng đó, gửi sang NATS, rồi đánh dấu đã gửi.

```
┌── một transaction ───┐
│ UPDATE orders ...    │        worker: SELECT ... FOR UPDATE SKIP LOCKED
│ INSERT INTO outbox   │  ───►          publish (kèm message id) → chờ ack
└──────────────────────┘                UPDATE outbox SET published_at = now()
```

Worker sập giữa chừng thì tin được gửi lại, nên vẫn là "ít nhất một lần". NATS bỏ bớt bản trùng nhờ `message_id`, bên nhận bỏ nốt phần còn lại.

Code: [worker.rs](../../projects/mini-ecommerce/order/src/adapters/worker.rs), hàm `publish_batch`.

## Đặt tên và thiết kế sự kiện

- Thì quá khứ: `paid`, không phải `send_email`. Sự kiện kể chuyện đã xảy ra, không ra lệnh.
- Có `id` riêng (để lọc trùng) và thời điểm xảy ra.
- Đủ thông tin để bên nhận không phải gọi ngược lại hỏi.
- Đã phát hành thì chỉ thêm field, không xoá. Có test giữ định dạng: [events.rs](../../projects/mini-ecommerce/contracts/src/events.rs).

## Bài tập

1. Làm 3 bài tập ở cuối lesson 20.
2. Tắt NATS (`docker compose stop nats`) trong lúc mini-ecommerce đang chạy, mua vài đơn rồi bật lại. Điều gì xảy ra?
