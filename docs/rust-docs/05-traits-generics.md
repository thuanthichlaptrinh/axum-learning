# 05. Trait và Generic

> Thực hành: `cargo run -p rust-05-traits-generics`, bài tập ở `rust-basics/05-traits-generics/src/exercises.rs`

Axum được xây gần như hoàn toàn bằng trait và generic. Lỗi compile khó hiểu nhất khi dùng Axum (`the trait bound ... is not satisfied`) đều nằm ở chủ đề này.

## 1. Generic: viết một lần cho nhiều kiểu

Không có generic, muốn tìm số lớn nhất cho `i32` và `f64` phải viết hai hàm giống hệt nhau:

```rust
fn largest_i32(v: &[i32]) -> i32 { /* ... */ }
fn largest_f64(v: &[f64]) -> f64 { /* ... */ }
```

Với generic, dùng một **tham số kiểu** `T`:

```rust
fn largest<T: PartialOrd + Copy>(v: &[T]) -> T {
    let mut max = v[0];
    for &item in v {
        if item > max {
            max = item;
        }
    }
    max
}

largest(&[1, 5, 3]);        // T = i32
largest(&[1.5, 0.2]);       // T = f64
largest(&['a', 'z']);       // T = char
```

`<T: PartialOrd + Copy>` đọc là: "T là kiểu bất kỳ, **miễn là** so sánh được (`PartialOrd`) và sao chép được (`Copy`)". Phần sau dấu `:` gọi là **trait bound** (ràng buộc).

Generic có sẵn ở khắp nơi: `Vec<T>`, `Option<T>`, `Result<T, E>`, `HashMap<K, V>`, `Json<T>`, `State<S>`...

### Struct generic

```rust
struct Stack<T> {
    items: Vec<T>,
}

impl<T> Stack<T> {
    fn push(&mut self, item: T) { self.items.push(item); }
    fn pop(&mut self) -> Option<T> { self.items.pop() }
}

let mut s: Stack<String> = Stack { items: vec![] };
```

Generic **không làm chậm** chương trình: compiler tạo ra một bản code riêng cho mỗi kiểu được dùng (gọi là monomorphization).

## 2. Trait: định nghĩa hành vi chung

Trait giống **interface** ở Java/TypeScript: một danh sách method mà kiểu phải có.

```rust
trait Summary {
    fn summarize(&self) -> String;          // bắt buộc implement

    fn preview(&self) -> String {           // có sẵn code mặc định, không bắt buộc
        format!("{}...", self.summarize())
    }
}

struct Tweet { user: String, text: String }
struct Article { title: String }

impl Summary for Tweet {
    fn summarize(&self) -> String {
        format!("@{}: {}", self.user, self.text)
    }
}

impl Summary for Article {
    fn summarize(&self) -> String {
        self.title.clone()
    }
}
```

### Ví dụ đời thường

Trait giống **chứng chỉ**. "Có bằng lái xe" (trait `Drive`) nghĩa là biết lái xe. Hàm "chở hàng" chỉ cần người có bằng lái, không quan tâm người đó là ai.

```rust
fn notify(item: &impl Summary) {      // nhận bất kỳ thứ gì "có chứng chỉ" Summary
    println!("Tin mới: {}", item.summarize());
}
```

## 3. Ba cách viết trait bound

```rust
// 1. impl Trait: ngắn gọn, dùng cho trường hợp đơn giản
fn notify(item: &impl Summary) {}

// 2. Generic + bound: khi cần dùng T nhiều lần
fn notify_both<T: Summary>(a: &T, b: &T) {}   // a và b phải CÙNG kiểu

// 3. where: dễ đọc khi có nhiều ràng buộc
fn process<T, U>(t: &T, u: &U) -> String
where
    T: Summary + Clone,
    U: Display + Debug,
{
    todo!()
}
```

`impl Trait` ở **kiểu trả về** nghĩa là "trả về một kiểu nào đó có trait này, không nói rõ là kiểu gì". Bạn sẽ thấy `-> impl IntoResponse` rất nhiều trong Axum.

## 4. Trait có sẵn quan trọng

| Trait | Ý nghĩa | Gặp ở đâu |
| --- | --- | --- |
| `Debug` | In bằng `{:?}` | Khắp nơi |
| `Display` | In bằng `{}`, có `.to_string()` | Thông báo lỗi |
| `Clone` | `.clone()` | State của Axum bắt buộc `Clone` |
| `Copy` | Gán là sao chép | Kiểu nhỏ |
| `PartialEq` | `==` | Test (`assert_eq!`) |
| `Default` | Giá trị mặc định | Config |
| `From` / `Into` | Chuyển đổi kiểu | `?` dùng `From` để đổi lỗi |
| `Iterator` | Duyệt được | Bài 06 |
| `Send` / `Sync` | An toàn khi dùng giữa nhiều luồng | Bài 07, handler Axum |
| `Serialize` / `Deserialize` | Chuyển sang/từ JSON (crate serde) | Mọi API |
| `IntoResponse` | Chuyển thành HTTP response | Kiểu trả về của handler Axum |
| `FromRequestParts` / `FromRequest` | Trích xuất dữ liệu từ request | Extractor Axum |

### Implement trait chuẩn cho kiểu của mình

```rust
use std::fmt;

struct Point { x: i32, y: i32 }

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

println!("{}", Point { x: 1, y: 2 });   // (1, 2)

impl From<(i32, i32)> for Point {
    fn from((x, y): (i32, i32)) -> Self { Point { x, y } }
}

let p: Point = (3, 4).into();           // có From thì tự có Into
```

Nạp chồng toán tử cũng là trait: `impl Add for Point` để viết được `p1 + p2`.

## 5. Static dispatch và dynamic dispatch (`dyn Trait`)

Generic (`T: Summary`) chỉ chứa được **một kiểu** tại một thời điểm. Muốn một danh sách chứa **nhiều kiểu khác nhau** cùng có trait `Summary` thì sao?

```rust
let feed: Vec<Box<dyn Summary>> = vec![
    Box::new(Tweet { /* ... */ }),
    Box::new(Article { /* ... */ }),
];

for item in &feed {
    println!("{}", item.summarize());   // gọi đúng method của từng kiểu lúc chạy
}
```

| | Generic `T: Trait` (static) | `dyn Trait` (dynamic) |
| --- | --- | --- |
| Biết kiểu cụ thể khi | Compile | Chạy |
| Tốc độ | Nhanh nhất | Chậm hơn một chút (tra bảng method) |
| Trộn nhiều kiểu trong một collection | Không | Có |
| Cách dùng | `fn f<T: Trait>(x: T)` | `Box<dyn Trait>`, `&dyn Trait`, `Arc<dyn Trait>` |

`dyn Trait` phải nằm sau một con trỏ (`Box`, `&`, `Arc`) vì các kiểu khác nhau có kích thước khác nhau.

Trong Axum: `Arc<dyn UserRepository>` để thay database thật bằng bản giả khi test (docs Axum bài 10).

## 6. Đọc lỗi "trait bound not satisfied"

```
error[E0277]: the trait bound `MyType: Clone` is not satisfied
  |
  |     needs_clone(x);
  |     ----------- ^ the trait `Clone` is not implemented for `MyType`
  |
help: consider annotating `MyType` with `#[derive(Clone)]`
```

Nghĩa: hàm yêu cầu kiểu phải có trait `Clone` mà kiểu của bạn không có. Cách sửa thường là **thêm `#[derive(...)]`** hoặc tự `impl` trait đó.

Trong Axum, lỗi kiểu `Handler<_, _> is not implemented for fn(...)` cũng là loại này: hàm của bạn không thoả điều kiện để làm handler. Thêm `#[debug_handler]` để biết điều kiện nào bị thiếu.

## Tóm tắt

- **Generic** viết code một lần cho nhiều kiểu: `fn f<T>(x: T)`, `struct S<T>`.
- **Trait** là tập hành vi chung, giống interface; có thể có method mặc định.
- **Trait bound** (`T: Clone + Debug`) giới hạn T phải có những trait nào.
- `impl Trait` ở tham số và kiểu trả về để viết gọn.
- `dyn Trait` để chứa nhiều kiểu khác nhau, chọn method lúc chạy.
- Lỗi `trait bound not satisfied` → thiếu trait, thường sửa bằng `derive`.

## Thực hành

```bash
cargo run -p rust-05-traits-generics
cargo test -p rust-05-traits-generics
```

**Tiếp theo:** [06. Collection, Closure, Iterator](06-collections-closures.md)
