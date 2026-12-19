# 14. Resilience: sống chung với lỗi

> **Code chạy được của bài này:** [lessons/17-resilience](../../lessons/17-resilience/src/main.rs), chạy bằng `cargo run -p lesson-17-resilience`.

Gọi một service khác thì sẽ có lúc nó chậm, lỗi, hoặc biến mất. Nếu không chuẩn bị, **nó chết kéo theo bạn chết**: request của bạn treo chờ nó, kết nối và bộ nhớ cạn dần, rồi đến lượt service đang gọi bạn.

## 1. Timeout: luôn luôn có

```rust
tokio::time::timeout(Duration::from_millis(500), call()).await
```

Không có timeout thì mọi kỹ thuật bên dưới vô dụng, vì một lời gọi treo mãi không bao giờ trở thành "lỗi". Timeout ở ngoài phải **dài hơn** ở trong: gateway 20s > service 15s > tổng các lần gọi sang payment khoảng 4s. Ngược lại thì bên ngoài bỏ cuộc trong khi bên trong vẫn cặm cụi làm cho không ai cả.

## 2. Retry: có điều kiện

**Chỉ retry khi đủ cả hai:**

1. Lỗi **tạm thời**: timeout, 503, mất kết nối. Không retry 400 hay 404.
2. Thao tác **idempotent**: làm hai lần cho kết quả như làm một lần.

Điều thứ hai hay bị quên nhất. **Timeout không có nghĩa là bên kia chưa làm**: có thể nó đã trừ tiền xong, chỉ là câu trả lời bị lạc trên đường về.

Giữa các lần phải chờ lâu dần, **kèm ngẫu nhiên** (exponential backoff + jitter):

```rust
let max = cap.min(base * 2u32.saturating_pow(attempt));
sleep(max.mul_f64(fastrand::f64())).await;
```

Không có phần ngẫu nhiên thì 1000 client cùng lỗi sẽ cùng quay lại đúng một lúc.

**Retry nhân lên theo tầng.** A gọi B, B gọi C, mỗi tầng thử 3 lần: C nhận 9 lần tải đúng lúc nó đang yếu nhất. Chỉ retry ở **một** tầng.

## 3. Circuit breaker: thôi đừng gọi nữa

```
            lỗi liên tiếp quá ngưỡng
  Closed ─────────────────────────────► Open: trả lỗi ngay, không gọi
    ▲                                    │ hết thời gian nghỉ
    │ thành công                         ▼
    └────────────────────────────── HalfOpen: cho một request đi thử ── lỗi ──► Open
```

Được hai việc: khách biết kết quả ngay thay vì chờ timeout, và service kia có thời gian hồi phục.

Nhớ phân biệt: "404 không có sản phẩm" là câu trả lời hợp lệ của một service **khoẻ mạnh**, không được tính là lỗi.

## 4. Thứ tự lồng nhau

```
retry( breaker( timeout( gọi ) ) )
```

- Timeout ở trong cùng: áp dụng cho từng lần thử.
- Breaker đếm từng lần gọi thật.
- Retry thấy `CircuitOpen` thì dừng luôn.

## 5. Bảo vệ chính mình: backpressure

Quá tải thì **từ chối sớm** tốt hơn là nhận hết rồi chết: `load_shed` và `GlobalConcurrencyLimitLayer` ở [bài 06](06-middleware.md#bẫy-layer-có-trạng-thái-bị-áp-lại-nhiều-lần). Hàng đợi nào cũng phải có giới hạn.

## 6. Idempotency key

Client retry lệnh "mua hàng" thì sao để không tạo hai đơn? Client tự sinh một mã cho **mỗi lần bấm mua**, gửi lại đúng mã đó khi thử lại:

```
POST /orders
Idempotency-Key: 5f1c9a5e-...
```

Server lưu mã trong bảng có ràng buộc `UNIQUE (user_id, idempotency_key)`. Thấy mã cũ thì trả lại đơn cũ. Mã cũ mà nội dung khác thì báo lỗi, đừng im lặng. Xem [postgres.rs](../../projects/mini-ecommerce/order/src/adapters/postgres.rs), hàm `create_order`.

## 7. Suy giảm từ từ (graceful degradation)

Hỏi trước: service kia chết thì **phần nào vẫn chạy được?**

| Chết | Mini e-commerce vẫn làm được |
| --- | --- |
| payment | Nhận đơn ở trạng thái `pending`, thu tiền sau |
| NATS | Mua hàng bình thường, thông báo đến muộn |
| auth | Người đã đăng nhập vẫn mua được (khoá công khai đã lưu sẵn) |
| Postgres | Không gì cả. Đây là chỗ cần đầu tư cho dự phòng |

## Bài tập

1. Làm 3 bài tập ở cuối lesson 17.
2. Chạy mini-ecommerce với `PAYMENT_FAIL_PERCENT=40` rồi chạy load test. Vì sao sổ sách vẫn khớp?
