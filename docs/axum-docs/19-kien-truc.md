# 19. Kiến trúc: hexagonal, saga, ADR

> **Code chạy được của bài này:** [service order](../../projects/mini-ecommerce/order/src/lib.rs) của mini-ecommerce.

## Từ chia tầng đến hexagonal

Blog API chia `routes → services → repositories`. Hexagonal (còn gọi là ports & adapters) thêm một quy tắc về **hướng phụ thuộc**: lõi nghiệp vụ không biết gì về thế giới bên ngoài.

```
 adapters (vào)        lõi                          adapters (ra)
 http.rs ─────► application.rs ──► domain.rs    ┌──► postgres.rs
 worker.rs ───►      │                          │
                     └── trait PaymentGateway ──┴──► payment_grpc.rs
```

- **Domain**: quy tắc thuần tuý, không async, không I/O. Test chạy trong vài mili giây.
- **Application**: các use case, ghép domain với các port.
- **Port**: trait do **lõi** định nghĩa, nói bằng ngôn ngữ của lõi (`Declined`, không phải `tonic::Status`).
- **Adapter**: hiện thực port bằng một công nghệ cụ thể.

### Vừa đủ thôi

Mỗi trait là một lớp gián tiếp, phải trả giá bằng thời gian đọc code. Chỉ tạo port khi có **ít nhất hai bản hiện thực thật sự** (bản giả trong test cũng tính). Trong `order`, payment có trait, còn Postgres thì không: lý do ghi ở [ADR 4](../../projects/mini-ecommerce/docs/adr/0004-hexagonal-vua-du.md).

## Parse, don't validate

Đừng kiểm tra dữ liệu rồi quên mất là đã kiểm tra. Hãy biến nó thành một **kiểu** mà giá trị sai không thể tồn tại:

```rust
pub struct Cart(Vec<Line>);          // field private
impl Cart {
    pub fn new(lines: ...) -> Result<Self, CartError> { ... }   // cách duy nhất để tạo
}
pub async fn place_order(cart: &Cart)   // nhận Cart thì khỏi kiểm tra lại
```

## Saga: transaction qua nhiều service

Kho hàng ở database này, tiền ở service kia. Không có transaction nào bao cả hai. Saga chia việc thành nhiều bước, mỗi bước một transaction, và có **bước làm ngược** khi thất bại:

| Bước | Làm | Làm ngược |
| --- | --- | --- |
| 1 | Giữ hàng, tạo đơn `pending` | Trả hàng về kho |
| 2 | Thu tiền | (không cần, vì là bước cuối) |
| 3 | Đơn thành `paid`, ghi outbox | |

Bước khó đảo ngược nhất (thu tiền) để **cuối cùng**.

Điểm khó nhất là kết quả thứ ba, ngoài thành công và thất bại: **không biết**. Payment hết giờ chờ thì tiền đã bị trừ hay chưa? Không được đoán. Giữ đơn ở `pending` và hỏi lại sau. Hỏi lại an toàn vì `Charge` là idempotent. Xem [application.rs](../../projects/mini-ecommerce/order/src/application.rs).

## Nhiều người cùng sửa một dữ liệu

```sql
-- SAI: giữa hai câu, người khác chen vào được
SELECT stock FROM products WHERE id = 1;      -- cả hai cùng thấy còn 1
UPDATE products SET stock = 0 WHERE id = 1;   -- cả hai cùng mua được

-- ĐÚNG: kiểm tra và sửa trong một câu
UPDATE products SET stock = stock - 1 WHERE id = 1 AND stock >= 1;
```

- **Máy trạng thái** cũng vậy: `UPDATE orders SET status = 'paid' WHERE id = $1 AND status = 'pending'`. Hai bên cùng chốt thì chỉ một bên thắng.
- **Deadlock**: khoá nhiều dòng thì luôn khoá theo cùng một thứ tự (sắp xếp theo id).
- **Hàng đợi trong Postgres**: `FOR UPDATE SKIP LOCKED` để nhiều worker không tranh nhau một việc.
- Thêm `CHECK (stock >= 0)` làm chốt chặn cuối.

## Cargo workspace nhiều crate

```
contracts/      .proto và sự kiện: thứ duy nhất về nghiệp vụ được dùng chung
common/         hạ tầng: log, metric, retry. KHÔNG chứa nghiệp vụ
auth/ order/ payment/ notification/     không crate nào phụ thuộc crate nào
```

Nhờ tách crate, compiler tự bắt lỗi "service này lén gọi hàm của service kia".

## ADR: ghi lại quyết định

Sáu tháng sau, không ai nhớ vì sao lại làm thế này. ADR (Architecture Decision Record) là một file ngắn cho mỗi quyết định khó đảo ngược:

```markdown
# 3. Dùng transactional outbox để phát sự kiện
Trạng thái: chấp nhận
## Bối cảnh      vấn đề là gì, có ràng buộc nào
## Lựa chọn      đã cân nhắc những gì
## Quyết định    chọn gì, vì sao
## Hệ quả        được gì, MẤT GÌ
```

Phần "mất gì" quan trọng nhất: quyết định không có mặt trái thường là chưa nghĩ kỹ. ADR cũ không sửa. Đổi ý thì viết ADR mới thay thế. Ví dụ thật: [docs/adr](../../projects/mini-ecommerce/docs/adr).

## Bài tập

1. Viết một ADR cho quyết định "realtime-chat dùng Redis pub/sub thay vì NATS".
2. Thêm chức năng huỷ đơn đã trả tiền. Saga cần thêm bước làm ngược nào ở payment?
