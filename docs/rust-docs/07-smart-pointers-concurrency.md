# 07. Smart pointer và đa luồng

> Thực hành: `cargo run -p rust-07-smart-pointers-concurrency`, bài tập ở `rust-basics/07-smart-pointers-concurrency/src/exercises.rs`

Ownership nói "mỗi giá trị chỉ có một chủ". Nhưng đôi khi ta **thật sự cần** nhiều chủ (nhiều nơi cùng dùng một dữ liệu), hoặc cần sửa dữ liệu khi chỉ có tham chiếu đọc. **Smart pointer** giải quyết những trường hợp đó, mà vẫn giữ an toàn.

## 1. `Box<T>`: đặt dữ liệu lên heap

```rust
let b = Box::new(5);   // số 5 nằm trên heap, b (trên stack) trỏ tới nó
println!("{b}");       // dùng như bình thường
```

`Box` có **một chủ duy nhất**, giống mọi giá trị khác. Dùng khi:

1. **Kiểu đệ quy**: kích thước không xác định nếu không có Box.

   ```rust
   enum List {
       Cons(i32, Box<List>),   // không có Box: List chứa List chứa List... vô hạn
       Nil,
   }
   ```

2. **Trait object**: `Box<dyn Trait>` (bài 05).
3. Dữ liệu rất lớn, muốn move mà không copy nhiều byte trên stack.

## 2. `Rc<T>`: nhiều chủ sở hữu (một luồng)

**Rc** = Reference Counted (đếm tham chiếu).

```rust
use std::rc::Rc;

let a = Rc::new(String::from("dữ liệu chung"));
let b = Rc::clone(&a);   // KHÔNG copy dữ liệu, chỉ tăng bộ đếm lên 2
let c = Rc::clone(&a);   // bộ đếm = 3

println!("{}", Rc::strong_count(&a));   // 3
drop(b);                                // bộ đếm = 2
// Khi bộ đếm về 0 → dữ liệu mới bị drop
```

```
   a ──┐
       ├──► [ count = 3 | "dữ liệu chung" ]   (heap)
   b ──┤
   c ──┘
```

### Ví dụ đời thường

Một chiếc **TV trong phòng khách**. Người đầu tiên vào thì bật TV. Ai vào xem thì bộ đếm tăng, ai ra thì giảm. **Người cuối cùng ra khỏi phòng** thì tắt TV.

⚠️ `Rc` chỉ cho **đọc** (giống `&T`), và **chỉ dùng trong một luồng**.

## 3. `RefCell<T>`: sửa qua tham chiếu đọc

Đôi khi ta cần sửa dữ liệu trong khi chỉ có `&self` (ví dụ: một logger ghi log mà không muốn mọi hàm phải nhận `&mut`). **RefCell** cho phép điều này bằng cách **dời việc kiểm tra quy tắc mượn từ lúc compile sang lúc chạy**:

```rust
use std::cell::RefCell;

struct Logger {
    messages: RefCell<Vec<String>>,
}

impl Logger {
    fn log(&self, msg: &str) {                          // chỉ có &self
        self.messages.borrow_mut().push(msg.into());    // vẫn sửa được
    }
}
```

| | Quy tắc mượn kiểm tra lúc | Vi phạm thì |
| --- | --- | --- |
| `&` / `&mut` | Compile | Lỗi compile |
| `RefCell` (`.borrow()` / `.borrow_mut()`) | Chạy | **Panic** |

Kỹ thuật này gọi là **interior mutability** (khả năng sửa bên trong). Kết hợp phổ biến: `Rc<RefCell<T>>` là "nhiều chủ, ai cũng sửa được" trong một luồng.

## 4. Đa luồng (thread)

**Thread** (luồng) cho phép chạy nhiều việc **song song** trên nhiều nhân CPU.

```rust
use std::thread;

let handle = thread::spawn(|| {
    println!("chạy ở luồng khác");
    42
});

let result = handle.join().unwrap();   // chờ luồng kết thúc, lấy kết quả
```

### `move` là bắt buộc khi luồng dùng dữ liệu bên ngoài

```rust
let data = vec![1, 2, 3];
let handle = thread::spawn(move || {     // move: luồng mới SỞ HỮU data
    data.iter().sum::<i32>()
});
// data không dùng được ở đây nữa
```

Vì sao? Luồng mới có thể chạy **lâu hơn** hàm tạo ra nó. Nếu chỉ mượn `data` thì `data` có thể bị drop trong khi luồng vẫn đang dùng. Rust chặn điều đó.

## 5. `Arc<T>` và `Mutex<T>`: chia sẻ giữa nhiều luồng

### Vì sao không dùng Rc cho đa luồng?

Bộ đếm của `Rc` không an toàn khi hai luồng cùng tăng/giảm một lúc. Compiler **không cho** gửi `Rc` sang luồng khác:

```
error[E0277]: `Rc<String>` cannot be sent between threads safely
```

### `Arc<T>`: Rc an toàn cho đa luồng

**Arc** = Atomic Reference Counted. Giống hệt `Rc` nhưng bộ đếm dùng phép toán nguyên tử (atomic), an toàn khi nhiều luồng dùng. Chậm hơn `Rc` một chút.

### `Mutex<T>`: mỗi lúc chỉ một luồng được sửa

**Mutex** = Mutual Exclusion (loại trừ lẫn nhau).

**Ví dụ đời thường:** phòng thay đồ chỉ có **một chìa khoá**. Ai muốn vào phải lấy chìa (`lock()`). Người khác phải đợi. Dùng xong thì trả chìa (tự động khi ra khỏi scope).

```rust
use std::sync::{Arc, Mutex};
use std::thread;

let counter = Arc::new(Mutex::new(0));   // Arc để chia sẻ, Mutex để sửa an toàn
let mut handles = vec![];

for _ in 0..10 {
    let counter = Arc::clone(&counter);  // mỗi luồng một "bản sao" Arc
    handles.push(thread::spawn(move || {
        let mut n = counter.lock().unwrap();   // lấy chìa khoá
        *n += 1;
    }));                                       // n bị drop → tự trả chìa khoá
}

for h in handles {
    h.join().unwrap();
}
println!("{}", *counter.lock().unwrap());      // 10
```

`lock()` trả về một **guard**. Guard còn sống thì luồng còn giữ khoá. Hãy giữ khoá **ngắn nhất có thể**.

### `RwLock<T>`: nhiều người đọc HOẶC một người ghi

Giống quy tắc mượn: `read()` cho nhiều luồng đọc cùng lúc, `write()` độc quyền. Tốt hơn Mutex khi đọc nhiều, ghi ít.

## 6. `Send` và `Sync`

Hai trait đánh dấu (marker trait) mà compiler tự suy ra:

| Trait | Nghĩa | Ví dụ KHÔNG có |
| --- | --- | --- |
| `Send` | **Chuyển** được sang luồng khác | `Rc<T>` |
| `Sync` | **Chia sẻ tham chiếu** giữa nhiều luồng được | `RefCell<T>`, `Cell<T>` |

Bạn hầu như không tự implement chúng, nhưng sẽ gặp trong thông báo lỗi. Ví dụ Axum yêu cầu future của handler phải `Send`. Nếu bạn giữ một `MutexGuard` (của std) qua `.await`, future không còn `Send` và báo lỗi:

```
error: future cannot be sent between threads safely
```

## 7. Channel: luồng gửi tin nhắn cho nhau

Thay vì chia sẻ bộ nhớ, các luồng có thể **gửi dữ liệu cho nhau**:

```rust
use std::sync::mpsc;   // multiple producer, single consumer

let (tx, rx) = mpsc::channel();

for id in 0..3 {
    let tx = tx.clone();                  // mỗi luồng một đầu gửi
    thread::spawn(move || {
        tx.send(id * 10).unwrap();
    });
}
drop(tx);                                 // đóng đầu gửi gốc

for value in rx {                         // nhận đến khi mọi đầu gửi bị drop
    println!("{value}");
}
```

## 8. Bảng chọn nhanh

| Cần | Dùng |
| --- | --- |
| Đặt lên heap, một chủ | `Box<T>` |
| Nhiều chủ, chỉ đọc, một luồng | `Rc<T>` |
| Nhiều chủ, chỉ đọc, nhiều luồng | `Arc<T>` |
| Sửa qua `&self`, một luồng | `RefCell<T>` |
| Nhiều chủ + sửa, nhiều luồng | `Arc<Mutex<T>>` hoặc `Arc<RwLock<T>>` |
| Bộ đếm/cờ đơn giản, nhiều luồng | `AtomicU64`, `AtomicBool` (không cần khoá) |

## 9. Liên hệ với Axum

Axum chạy mỗi request trên một task, các task chạy trên **nhiều luồng**. Vì vậy:

```rust
#[derive(Clone)]
struct AppState {
    db: PgPool,                                  // bên trong đã là Arc
    todos: Arc<RwLock<HashMap<u64, Todo>>>,      // chia sẻ + sửa an toàn
    next_id: Arc<AtomicU64>,                     // bộ đếm không cần khoá
}
```

Đây chính là cấu trúc state của Project 1 (Todo API).

## Tóm tắt

- `Box`: lên heap. `Rc`: nhiều chủ (một luồng). `Arc`: nhiều chủ (đa luồng).
- `RefCell`: sửa qua `&self`, kiểm tra lúc chạy. `Mutex` / `RwLock`: sửa an toàn giữa các luồng.
- `thread::spawn(move || ...)`: luồng mới phải sở hữu dữ liệu nó dùng.
- `Send` / `Sync`: compiler đảm bảo bạn không chia sẻ sai giữa các luồng.
- Mẫu kinh điển: `Arc<Mutex<T>>` hoặc `Arc<RwLock<T>>`.

## Thực hành

```bash
cargo run -p rust-07-smart-pointers-concurrency
cargo test -p rust-07-smart-pointers-concurrency
```

**Tiếp theo:** [08. Async/await và Tokio](08-async-tokio.md)
