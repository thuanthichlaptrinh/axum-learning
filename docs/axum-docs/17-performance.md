# 17. Hiệu năng

> **Code chạy được của bài này:** [lessons/19-performance](../../lessons/19-performance/src/main.rs).

**Đo trước, sửa sau.** Phần lớn API chậm vì database, không phải vì Rust. Trực giác về chỗ chậm thường sai.

## Quy trình

1. **Đặt mục tiêu**: "p99 dưới 200 ms ở 500 request/giây". Không có mục tiêu thì không biết lúc nào dừng.
2. **Đo** bằng load test ở bản `--release`. Bản debug chậm gấp hàng chục lần, đo vô nghĩa.
3. **Tìm nút cổ chai** bằng trace (chậm ở bước nào) rồi profiler (hàm nào).
4. Sửa **một** thứ, đo lại. Không nhanh hơn thì bỏ, giữ code đơn giản.

## Công cụ

| Câu hỏi | Công cụ |
| --- | --- |
| Server chịu được bao nhiêu? | `oha -z 30s -c 100 http://localhost:3000/...` |
| Bước nào trong request chậm? | Trace ([bài 13](13-observability.md)) |
| Hàm nào tốn CPU? | `cargo flamegraph` |
| Hàm A hay hàm B nhanh hơn? | `criterion` |
| Task nào chặn runtime? | `tokio-console` |
| Câu SQL này chậm vì sao? | `EXPLAIN (ANALYZE, BUFFERS)` |

### criterion

```bash
cargo bench -p lesson-19-performance
```

Nó chạy nhiều lần, tính sai số, và so với lần chạy trước. Nhớ bọc đầu vào bằng `std::hint::black_box`, nếu không compiler có thể tính sẵn kết quả rồi xoá luôn hàm của bạn.

Trên máy của mình, viết lại hàm tạo slug cho bớt cấp phát bộ nhớ thì nhanh hơn khoảng 3 lần: từ 1,1 µs xuống 0,3 µs. Nghe hay, nhưng một câu SQL mất 1000 µs. Tối ưu chỗ này chỉ đáng khi nó chạy hàng triệu lần.

## Đừng chặn runtime

Tokio chạy hàng nghìn task trên vài luồng. Một task tính toán liên tục mà không có `.await` sẽ chiếm cứng một luồng.

| Cách làm | Thời gian `/ping` khi có 2 việc nặng (2 luồng) |
| --- | --- |
| Tính thẳng trong handler | 3,9 **giây** |
| `spawn_blocking` | 0,5 **mili giây** |

Quy tắc: giữa hai `.await` không nên quá khoảng 100 µs. Hash mật khẩu, nén ảnh, đọc file lớn thì đưa vào `spawn_blocking`, kèm `Semaphore` để số việc chạy cùng lúc không vượt quá số nhân CPU.

Cũng để ý: `std::thread::sleep`, `std::fs`, `reqwest::blocking`, và giữ `std::sync::Mutex` qua `.await`.

## Connection pool

Nhiều kết nối hơn **không** nhanh hơn. Postgres có 4 nhân thì cũng chỉ chạy song song được vài câu, thêm nữa là tranh nhau.

- Bắt đầu với khoảng 10 đến 20 kết nối mỗi instance.
- Số instance × `max_connections` của pool phải nhỏ hơn `max_connections` của Postgres (mặc định 100).
- Đặt `acquire_timeout` ngắn (3 giây): hết kết nối thì báo lỗi sớm.
- Không gọi HTTP hay gRPC trong lúc đang mở transaction: kết nối bị giữ suốt thời gian chờ mạng.

## Database: nơi đáng sửa nhất

- **N+1**: vòng lặp gọi SQL 100 lần. Đổi thành một câu với `JOIN` hoặc `WHERE id = ANY($1)`.
- **Thiếu index**: `EXPLAIN` thấy `Seq Scan` trên bảng lớn.
- **Index một phần** cho hàng đợi: `WHERE status = 'pending'` chỉ chứa vài dòng thay vì cả triệu.
- `OFFSET 100000` phải đọc rồi bỏ 100.000 dòng. Dùng keyset (`WHERE id < $1`).

## Cấu hình build

```toml
[profile.release]
lto = "thin"         # tối ưu xuyên qua các crate, build lâu hơn
codegen-units = 1    # tối ưu kỹ hơn, build lâu hơn
```

Thường được thêm vài phần trăm. Đo rồi hãy bật.

## Bài tập

1. Làm 3 bài tập ở cuối lesson 19.
2. Chạy load test của mini-ecommerce với 10, 50 rồi 200 người mua cùng lúc. Số đơn mỗi giây ngừng tăng ở đâu? Cái gì là nút cổ chai?
