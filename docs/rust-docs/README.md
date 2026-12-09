# Lý thuyết Rust cơ bản (giai đoạn 0)

Tài liệu dành cho người **chưa biết gì về Rust**. Mỗi bài giải thích theo thứ tự: vấn đề là gì → ví dụ đời thường → hình minh hoạ bộ nhớ → code từng bước → lỗi hay gặp. Sau đó mới làm bài tập.

## Cách học mỗi bài

1. **Đọc lý thuyết** trong thư mục này.
2. **Chạy demo** để thấy kết quả: `cargo run -p rust-01-ownership`.
3. **Thử phá code**: trong `main.rs` có các dòng đánh dấu ❌. Bỏ comment, chạy lại và đọc lỗi compile. Đây là cách học nhanh nhất.
4. **Đọc bài tập** trong `src/exercises.rs` của crate. Mỗi bài đã có lời giải kèm comment giải thích từng dòng.
5. **Tự luyện lại**: xoá thân một hàm, thay bằng `todo!()`, tự viết lại rồi chạy `cargo test -p rust-01-ownership` cho đến khi test xanh.

## Mục lục

| # | Bài | Crate thực hành |
| --- | --- | --- |
| 00 | [Bắt đầu: biến, kiểu, hàm, điều khiển](00-bat-dau.md) | (chưa có crate, tự gõ thử) |
| 01 | [Ownership: quyền sở hữu](01-ownership.md) | `rust-01-ownership` |
| 02 | [Borrowing, slice và lifetime](02-borrowing.md) | `rust-02-borrowing` |
| 03 | [Struct, Enum, match, Option](03-structs-enums.md) | `rust-03-structs-enums` |
| 04 | [Xử lý lỗi: Result và `?`](04-error-handling.md) | `rust-04-error-handling` |
| 05 | [Trait và Generic](05-traits-generics.md) | `rust-05-traits-generics` |
| 06 | [Collection, Closure, Iterator](06-collections-closures.md) | `rust-06-collections-closures` |
| 07 | [Smart pointer và đa luồng](07-smart-pointers-concurrency.md) | `rust-07-smart-pointers-concurrency` |
| 08 | [Async/await và Tokio](08-async-tokio.md) | `rust-08-async-tokio` |

Học xong 8 bài này thì chuyển sang [tài liệu Axum](../axum-docs/README.md).

## Lệnh hay dùng

```bash
cargo run -p rust-01-ownership        # chạy demo
cargo test -p rust-01-ownership       # chạy test của bài tập
cargo test -p rust-01-ownership ex2   # chỉ chạy test có tên chứa "ex2"
```

## Tài liệu chính thức nên đọc kèm

- [The Rust Book (tiếng Anh)](https://doc.rust-lang.org/book/): chương 3 đến 10, 13, 15, 16.
- [Rust by Example](https://doc.rust-lang.org/rust-by-example/): nhiều ví dụ ngắn.
- [Tokio tutorial](https://tokio.rs/tokio/tutorial): cho bài 08.
