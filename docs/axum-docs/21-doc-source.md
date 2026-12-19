# 21. Đọc source của Axum, Tower và Hyper

Senior không cần thuộc lòng framework, nhưng khi tài liệu không trả lời được thì phải biết **tự tìm câu trả lời trong code**.

## Đọc ở đâu?

Source của mọi thư viện đã nằm sẵn trên máy bạn, đúng phiên bản đang dùng:

```bash
ls ~/.cargo/registry/src/*/ | grep -E '^(axum|tower|hyper)'
```

Trong VS Code, giữ `Cmd` và bấm vào tên hàm là nhảy thẳng tới đó. Trên docs.rs thì bấm **Source**.

## Lộ trình

Mỗi mục có một câu hỏi. Đọc để **trả lời câu hỏi đó**, đừng đọc từ dòng đầu đến dòng cuối.

### 1. Vì sao hàm async nào cũng làm handler được?

`axum/src/handler/mod.rs`: tìm `macro_rules! impl_handler`. Macro này implement trait `Handler` cho hàm có 0 đến 16 tham số. Chú ý: tham số cuối dùng `FromRequest`, các tham số trước dùng `FromRequestParts`. Đó là lý do `Json` phải đứng cuối.

### 2. Extractor hoạt động thế nào?

`axum/src/json.rs`: khoảng 370 dòng mà gần một nửa là tài liệu và test, dễ đọc nhất. Xem `impl FromRequest for Json<T>`, rồi so với `ValidatedJson` bạn đã viết ở lesson 07.

### 3. Một request đi qua Router ra sao?

`axum/src/routing/mod.rs` → `call_with_state` → `path_router.rs`. Việc so khớp đường dẫn do crate `matchit` đảm nhiệm, bằng cây tiền tố.

### 4. Middleware

- `axum/src/middleware/from_fn.rs`: `from_fn` thật ra cũng chỉ là `Layer` + `Service` viết tay.
- `tower-http/src/timeout/`: một middleware thật, ngắn, đúng mẫu ba mảnh Layer, Service, Future của [lesson 12](../../lessons/12-tower-layer/src/main.rs).
- `tower/src/limit/concurrency/`: vì sao `poll_ready` phải tồn tại.

### 5. Từ TCP đến Axum

`axum/src/serve/mod.rs`: vòng lặp nhận kết nối, và mỗi kết nối một `tokio::spawn`. Graceful shutdown cũng nằm ở đây.

## Một ca thật trong repo này

Lesson 12 từng có lỗi: `.concurrency_limit(2)` không giới hạn gì cả, 5 request cùng vào được hết. Tài liệu không nói vì sao. Source thì có:

1. `tower/src/limit/concurrency/layer.rs`: `ConcurrencyLimitLayer::layer()` gọi `Semaphore::new(max)`. Nghĩa là **mỗi lần áp layer lại có một bộ đếm mới**.
2. Vậy layer được áp bao nhiêu lần? `axum/src/routing/mod.rs`, phần `impl Service<IncomingStream> for Router`: mỗi kết nối gọi `self.clone().with_state(())`, tức là áp lại layer cho **từng kết nối**.
3. Cùng file layer.rs có `GlobalConcurrencyLimitLayer` nhận sẵn một `Arc<Semaphore>`. Đó là lời giải.

Ba file, mười phút. Đó là kỹ năng cần luyện.

## Cách đọc hiệu quả

- Đọc **test** trước: đó là ví dụ sử dụng chính xác nhất.
- Gặp kiểu dài ngoằng thì bỏ qua `where`, đọc thân hàm trước.
- `git blame` một dòng khó hiểu để tìm pull request giải thích vì sao có nó.
- Ghi lại câu trả lời vài dòng. Giải thích được cho người khác mới là hiểu.

## Bước tiếp theo: đóng góp

Tìm issue gắn nhãn `good first issue` hoặc `E-easy` trong repo [axum](https://github.com/tokio-rs/axum/issues) và [tower-http](https://github.com/tower-rs/tower-http/issues). Sửa một lỗi trong tài liệu cũng là đóng góp thật.

## Review code của người khác

| Xem trước | Xem sau |
| --- | --- |
| Có đúng yêu cầu không? Có test cho trường hợp lỗi không? | Tên biến |
| Hai request cùng lúc thì sao? Chạy lại hai lần thì sao? | Định dạng (để `cargo fmt` lo) |
| Ai không được phép gọi? | Sở thích cá nhân |

Viết góp ý bằng câu hỏi và lý do: "Nếu hai người cùng mua thì chỗ này có trừ kho hai lần không?" tốt hơn "Sai rồi, sửa đi".

## Bài tập

1. Trả lời câu hỏi số 1 và số 3 bằng lời của bạn, mỗi câu không quá 5 dòng.
2. Đọc `tower-http/src/timeout/service.rs` rồi tự viết lại mà không nhìn.
