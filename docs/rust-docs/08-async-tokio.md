# 08. Async/await và Tokio

> Thực hành: `cargo run -p rust-08-async-tokio`, bài tập ở `rust-basics/08-async-tokio/src/exercises.rs`

Đây là bài cuối của giai đoạn 0, và là **nền móng trực tiếp của Axum**: mỗi handler là một hàm `async`, mỗi request là một task của Tokio.

## 1. Vấn đề: chờ đợi lãng phí

Một web server phần lớn thời gian là **chờ**: chờ database trả kết quả, chờ gọi API khác, chờ đọc file. Trong lúc chờ, CPU không làm gì cả.

Cách cũ: **mỗi request một thread**. 10.000 request đồng thời thì cần 10.000 thread, mỗi thread tốn vài MB bộ nhớ, và hệ điều hành mất nhiều công chuyển qua lại giữa chúng.

Cách async: **một số ít thread phục vụ hàng nghìn công việc**. Việc nào đang chờ thì "nhường chỗ" cho việc khác chạy.

### Ví dụ đời thường

Một **nhân viên phục vụ nhà hàng**:

- **Đồng bộ (sync)**: nhận order bàn 1, đứng chờ bếp nấu xong, mang ra, rồi mới sang bàn 2. Cần 10 nhân viên cho 10 bàn.
- **Bất đồng bộ (async)**: nhận order bàn 1, đưa cho bếp, **trong lúc bếp nấu** thì đi nhận order bàn 2, bàn 3... Món nào xong thì mang ra món đó. Một nhân viên phục vụ được nhiều bàn.

Bếp nấu = thời gian chờ I/O. Nhân viên = thread. Mỗi bàn = một task.

## 2. `async` và `.await`

```rust
async fn fetch_user(id: u64) -> String {
    // giả lập chờ database
    tokio::time::sleep(Duration::from_millis(100)).await;
    format!("user {id}")
}
```

- `async fn` **không chạy ngay** khi được gọi. Nó trả về một **Future**: một "lời hứa" về giá trị sẽ có trong tương lai.
- `.await` nghĩa là "chạy future này, **nếu phải chờ thì nhường CPU cho việc khác**, xong thì tiếp tục từ đây".

```rust
let fut = fetch_user(1);   // ⚠️ chưa chạy gì cả! Future rất "lười"
let user = fut.await;      // giờ mới chạy
```

Quên `.await` là lỗi rất hay gặp. Compiler sẽ cảnh báo `unused implementer of Future that must be used`.

⚠️ Chỉ dùng được `.await` **bên trong** hàm hoặc khối `async`.

## 3. Runtime: Tokio

Rust chỉ định nghĩa `async`/`await`, **không có sẵn** bộ máy chạy future. Cần một **runtime**, và Tokio là runtime phổ biến nhất (Axum chạy trên Tokio).

```rust
#[tokio::main]           // khởi động runtime Tokio, rồi chạy main như một future
async fn main() {
    let user = fetch_user(1).await;
    println!("{user}");
}
```

Runtime gồm:

- Một nhóm thread làm việc (mặc định bằng số nhân CPU).
- Bộ lập lịch (scheduler): chọn task nào chạy tiếp.
- Bộ theo dõi I/O và timer: báo cho task biết khi dữ liệu đã sẵn sàng.

## 4. Tuần tự và đồng thời

```rust
// TUẦN TỰ: tổng ~600ms
let a = fetch("A", 300).await;
let b = fetch("B", 300).await;

// ĐỒNG THỜI với join!: tổng ~300ms
let (a, b) = tokio::join!(fetch("A", 300), fetch("B", 300));
```

```
Tuần tự:   [──── A 300ms ────][──── B 300ms ────]          = 600ms
Đồng thời: [──── A 300ms ────]
           [──── B 300ms ────]                             = 300ms
```

`.await` liên tiếp thì chạy **lần lượt**. Muốn chạy cùng lúc thì dùng `join!` hoặc `spawn`.

## 5. `tokio::spawn`: tạo task chạy nền

**Task** giống thread nhưng **cực nhẹ** (vài trăm byte). Tạo hàng triệu task cũng được.

```rust
let handle = tokio::spawn(async move {
    fetch_user(1).await
});

// main làm việc khác...

let user = handle.await.unwrap();   // chờ task xong, lấy kết quả
```

Task chạy **độc lập** và có thể sống lâu hơn hàm tạo ra nó, nên:

- Phải dùng `async move` để task **sở hữu** dữ liệu nó dùng (giống `thread::spawn`).
- Dữ liệu phải `Send + 'static`: chuyển được sang thread khác và không mượn biến cục bộ.

Trong Axum: **mỗi request được xử lý trong một task riêng**.

## 6. `select!` và `timeout`

```rust
// Lấy kết quả của cái xong TRƯỚC, huỷ cái còn lại
tokio::select! {
    r = fetch("server 1", 100) => println!("server 1 nhanh hơn: {r}"),
    r = fetch("server 2", 500) => println!("server 2 nhanh hơn: {r}"),
}

// Giới hạn thời gian
match tokio::time::timeout(Duration::from_secs(1), slow_call()).await {
    Ok(result) => println!("xong: {result:?}"),
    Err(_) => println!("quá 1 giây, bỏ!"),
}
```

`select!` hay dùng cho graceful shutdown của server: chờ "server chạy xong" **hoặc** "nhận Ctrl+C", cái nào đến trước.

## 7. Giao tiếp giữa các task

### Channel

```rust
use tokio::sync::mpsc;

let (tx, mut rx) = mpsc::channel(100);   // hàng đợi tối đa 100 tin

tokio::spawn(async move {
    for i in 1..=3 {
        tx.send(i).await.unwrap();       // send cũng phải .await
    }
});                                      // tx bị drop → channel đóng

while let Some(n) = rx.recv().await {    // None khi mọi tx đã bị drop
    println!("nhận {n}");
}
```

| Channel của Tokio | Dùng khi |
| --- | --- |
| `mpsc` | Nhiều nơi gửi, một nơi nhận (hàng đợi công việc) |
| `oneshot` | Gửi đúng một giá trị (trả kết quả về) |
| `broadcast` | Một nơi gửi, **mọi** nơi nhận đều thấy (phòng chat) |
| `watch` | Chỉ quan tâm giá trị mới nhất (cấu hình thay đổi) |

### Chia sẻ state: `Arc<Mutex<T>>`

```rust
let counter = Arc::new(tokio::sync::Mutex::new(0));

for _ in 0..10 {
    let counter = Arc::clone(&counter);
    tokio::spawn(async move {
        *counter.lock().await += 1;   // lock của Tokio cũng .await
    });
}
```

### Mutex của std hay của Tokio?

| | `std::sync::Mutex` | `tokio::sync::Mutex` |
| --- | --- | --- |
| Tốc độ | Nhanh hơn | Chậm hơn |
| Giữ khoá qua `.await` | ❌ Lỗi compile (future không `Send`) | ✅ Được |
| Khuyên dùng | **Mặc định**, khi đoạn giữ khoá không có `.await` | Chỉ khi buộc phải `.await` trong lúc giữ khoá |

## 8. Điều cấm kỵ: chặn runtime ⚠️

Task chỉ nhường CPU **tại các điểm `.await`**. Nếu một task chạy việc nặng mà không có `.await`, nó **chiếm luôn thread**, khiến mọi task khác trên thread đó bị đứng.

```rust
async fn bad() {
    std::thread::sleep(Duration::from_secs(5));   // ❌ chặn cả thread 5 giây!
    heavy_computation();                           // ❌ tính toán nặng cũng vậy
}

async fn good() {
    tokio::time::sleep(Duration::from_secs(5)).await;   // ✅ nhường CPU trong lúc chờ

    let result = tokio::task::spawn_blocking(|| {       // ✅ việc nặng chạy ở thread riêng
        heavy_computation()
    }).await.unwrap();
}
```

| Việc | Dùng |
| --- | --- |
| Chờ thời gian | `tokio::time::sleep`, không dùng `std::thread::sleep` |
| Đọc/ghi file | `tokio::fs` |
| Mạng | `tokio::net`, `reqwest` |
| Tính toán nặng, hash password | `tokio::task::spawn_blocking` |

## 9. Liên hệ với Axum

```rust
#[tokio::main]                                       // runtime Tokio
async fn main() {
    let app = Router::new().route("/users/{id}", get(get_user));
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();       // mỗi request → một task
}

async fn get_user(Path(id): Path<u64>) -> String {   // handler là async fn
    let user = db_find(id).await;                    // chờ DB không chặn request khác
    user.name
}
```

Bạn đã có đủ kiến thức để bắt đầu [tài liệu Axum](../axum-docs/README.md).

## Lỗi hay gặp

| Lỗi | Nguyên nhân | Cách sửa |
| --- | --- | --- |
| `unused implementer of Future that must be used` | Quên `.await` | Thêm `.await` |
| `await is only allowed inside async functions and blocks` | Dùng `.await` trong hàm thường | Đổi hàm thành `async fn` |
| `future cannot be sent between threads safely` | Giữ `Rc`, `RefCell`, hoặc `MutexGuard` của std qua `.await` | Thả guard trước `.await`; dùng `Arc` thay `Rc` |
| `borrowed value does not live long enough` khi `spawn` | Task mượn biến cục bộ | Dùng `async move` và clone dữ liệu cần thiết |
| Server chậm bất thường | Chặn runtime | `spawn_blocking`, dùng API async |

## Tóm tắt

- `async fn` trả về Future; Future **lười**, phải `.await` mới chạy.
- `.await` = chờ mà không chặn thread; task khác được chạy trong lúc đó.
- Tokio là runtime; `#[tokio::main]` khởi động nó.
- `join!` để chạy đồng thời; `spawn` để chạy task nền; `select!` để lấy cái xong trước.
- Không bao giờ chặn runtime: dùng `tokio::time::sleep`, `spawn_blocking`.

## Thực hành

```bash
cargo run -p rust-08-async-tokio
cargo test -p rust-08-async-tokio
```

**Tiếp theo:** [Tài liệu Axum](../axum-docs/README.md)
