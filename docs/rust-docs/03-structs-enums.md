# 03. Struct, Enum, match và Option

> Thực hành: `cargo run -p rust-03-structs-enums`, bài tập ở `rust-basics/03-structs-enums/src/exercises.rs`

Đây là cách Rust **mô hình hoá dữ liệu**: struct gom nhiều thứ lại thành một ("VÀ"), enum là chọn một trong nhiều khả năng ("HOẶC").

## 1. Struct: gom dữ liệu liên quan

```rust
struct User {
    name: String,
    email: String,
    age: u32,
    active: bool,
}

let user = User {
    name: String::from("An"),
    email: String::from("an@example.com"),
    age: 20,
    active: true,
};
println!("{}", user.name);   // truy cập field bằng dấu chấm
```

Một User có name **VÀ** email **VÀ** age **VÀ** active. Giống `class` ở ngôn ngữ khác nhưng **chỉ có dữ liệu**; hành vi (method) được viết riêng trong `impl`.

Muốn sửa field thì cả biến phải là `mut` (Rust không cho đánh dấu `mut` từng field):

```rust
let mut user = User { /* ... */ };
user.age = 21;
```

Cú pháp viết tắt:

```rust
fn new_user(name: String, email: String) -> User {
    User { name, email, age: 0, active: true }   // name: name viết gọn thành name
}

let user2 = User { email: String::from("b@x.com"), ..user }; // lấy các field còn lại từ user
```

### Các dạng struct khác

```rust
struct Point(i32, i32);        // tuple struct: field không có tên, truy cập bằng .0 .1
struct Meters(f64);            // "newtype": bọc một kiểu để có ý nghĩa riêng
struct Marker;                 // unit struct: không có field
```

`Meters(5.0)` và `Seconds(5.0)` là **hai kiểu khác nhau**, nên compiler chặn việc cộng nhầm mét với giây. Trong Axum, `Json(x)`, `Path(x)`, `State(x)` đều là tuple struct kiểu này.

## 2. `impl`: thêm method cho struct

```rust
impl User {
    // Associated function: KHÔNG có self, gọi bằng User::new(...)
    // Thường dùng làm constructor
    fn new(name: &str, email: &str) -> Self {
        Self {
            name: name.to_string(),
            email: email.to_string(),
            age: 0,
            active: true,
        }
    }

    // Method mượn đọc
    fn greeting(&self) -> String {
        format!("Chào {}", self.name)
    }

    // Method mượn ghi
    fn deactivate(&mut self) {
        self.active = false;
    }

    // Method lấy quyền sở hữu (hiếm dùng): user không dùng được sau khi gọi
    fn into_name(self) -> String {
        self.name
    }
}

let mut u = User::new("An", "an@x.com");
println!("{}", u.greeting());
u.deactivate();
```

| Tham số đầu | Nghĩa | Khi nào dùng |
| --- | --- | --- |
| `&self` | Mượn đọc | Phổ biến nhất: tính toán, lấy thông tin |
| `&mut self` | Mượn ghi | Sửa dữ liệu của struct |
| `self` | Lấy quyền sở hữu | Biến đổi sang thứ khác, sau đó struct cũ không dùng được nữa |
| (không có) | Associated function | Constructor (`new`), hàm tiện ích |

`Self` (viết hoa) là tên khác của kiểu đang `impl`, ở đây là `User`.

## 3. `#[derive]`: để compiler viết code giúp

```rust
#[derive(Debug, Clone, PartialEq)]
struct Point {
    x: i32,
    y: i32,
}

let p = Point { x: 1, y: 2 };
println!("{p:?}");          // Debug: in được
let q = p.clone();          // Clone: sao chép được
assert_eq!(p, q);           // PartialEq: so sánh == được
```

| Derive | Cho phép |
| --- | --- |
| `Debug` | In bằng `{:?}` |
| `Clone` | Gọi `.clone()` |
| `Copy` | Gán là sao chép (chỉ khi mọi field đều Copy) |
| `PartialEq`, `Eq` | So sánh `==` |
| `PartialOrd`, `Ord` | So sánh `<`, `>`, sắp xếp |
| `Hash` | Làm key của HashMap |
| `Default` | Tạo giá trị mặc định `Point::default()` |
| `Serialize`, `Deserialize` (crate serde) | Chuyển sang/từ JSON: dùng rất nhiều trong Axum |

## 4. Enum: một trong nhiều khả năng

```rust
enum Direction {
    Up,
    Down,
    Left,
    Right,
}

let d = Direction::Up;
```

Giá trị kiểu `Direction` là Up **HOẶC** Down **HOẶC** Left **HOẶC** Right, không thể là thứ gì khác.

**Điểm mạnh của enum trong Rust**: mỗi biến thể có thể **mang dữ liệu khác nhau**:

```rust
enum Message {
    Quit,                       // không có dữ liệu
    Move { x: i32, y: i32 },    // có field tên
    Write(String),              // một String
    ChangeColor(u8, u8, u8),    // ba số
}
```

Ở ngôn ngữ khác bạn sẽ phải tạo 4 class hoặc một object có nhiều field `null`. Enum gọn và an toàn hơn nhiều.

Ví dụ thực tế: kiểu lỗi trong Axum (docs Axum bài 05):

```rust
enum AppError {
    NotFound(String),
    Validation(String),
    Unauthorized,
}
```

## 5. `match`: xử lý từng trường hợp

```rust
fn handle(msg: Message) -> String {
    match msg {
        Message::Quit => "thoát".to_string(),
        Message::Move { x, y } => format!("tới ({x}, {y})"),   // lấy dữ liệu ra
        Message::Write(text) => format!("viết: {text}"),
        Message::ChangeColor(r, g, b) => format!("màu {r},{g},{b}"),
    }
}
```

⚠️ `match` phải **xử lý mọi trường hợp** (exhaustive). Thêm một biến thể mới vào enum mà quên xử lý thì **lỗi compile**. Đây là tính năng cực hữu ích khi sửa code lớn: compiler chỉ ra mọi chỗ cần cập nhật.

```
error[E0004]: non-exhaustive patterns: `Message::Quit` not covered
```

### Các mẫu (pattern) hay dùng

```rust
match n {
    0 => "không",
    1 | 2 | 3 => "nhỏ",              // nhiều giá trị
    4..=9 => "một chữ số",           // khoảng
    x if x < 0 => "âm",              // guard: điều kiện thêm
    _ => "khác",                     // _ bắt mọi thứ còn lại
}
```

### `if let`: khi chỉ quan tâm một trường hợp

```rust
if let Message::Write(text) = msg {
    println!("{text}");
}
// tương đương match với nhánh `_ => {}`
```

## 6. `Option<T>`: Rust không có `null` ⚠️

Ở nhiều ngôn ngữ, biến nào cũng có thể là `null`. Quên kiểm tra là crash (`NullPointerException`, `undefined is not a function`...). Người phát minh ra null gọi nó là "sai lầm tỷ đô".

Rust **không có null**. Thay vào đó, giá trị "có thể không có" được biểu diễn bằng enum `Option`:

```rust
enum Option<T> {   // có sẵn trong thư viện chuẩn
    Some(T),       // có giá trị
    None,          // không có
}
```

```rust
let found: Option<&i32> = numbers.iter().find(|&&n| n > 15);
```

Kiểu `Option<i32>` **khác** `i32`. Bạn **không thể** dùng nó như số khi chưa xử lý trường hợp `None`:

```rust
let x: Option<i32> = Some(5);
// let y = x + 1;          // ❌ không cộng Option<i32> với i32 được

let y = match x {          // ✅ bắt buộc xử lý cả hai trường hợp
    Some(n) => n + 1,
    None => 0,
};
```

Compiler **bắt bạn nghĩ** tới trường hợp không có giá trị, nên không bao giờ "quên kiểm tra null".

### Các method tiện dụng của Option

```rust
let x: Option<i32> = Some(5);

x.unwrap_or(0)              // 5, nếu None thì 0
x.map(|n| n * 2)            // Some(10)
x.is_some() / x.is_none()   // true / false
x.unwrap()                  // 5, nhưng PANIC nếu None (chỉ dùng khi chắc chắn)
x.expect("phải có giá trị") // như unwrap, kèm thông báo khi panic
x.ok_or("lỗi")              // chuyển thành Result (bài 04)

if let Some(n) = x { /* dùng n */ }
```

Trong Axum: field `Option<String>` trong struct nhận JSON nghĩa là "field này có thể không gửi".

## 7. Liên hệ với Axum

```rust
#[derive(Debug, Deserialize)]          // derive để parse JSON
struct CreateTodo {
    title: String,
    due_date: Option<String>,          // không bắt buộc
}

enum AppError { NotFound(u64), Validation(String) }

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {                   // match để chọn status code
            AppError::NotFound(id) => /* 404 */,
            AppError::Validation(msg) => /* 422 */,
        }
    }
}
```

## Tóm tắt

- **Struct** gom dữ liệu ("VÀ"); **enum** là chọn một ("HOẶC"), mỗi biến thể có dữ liệu riêng.
- `impl` để thêm method; `&self`, `&mut self`, `self` quyết định cách mượn.
- `#[derive(...)]` để compiler tự viết `Debug`, `Clone`, `PartialEq`...
- `match` bắt buộc xử lý mọi trường hợp.
- **Không có null**; dùng `Option<T>` và compiler bắt bạn xử lý `None`.

## Thực hành

```bash
cargo run -p rust-03-structs-enums
cargo test -p rust-03-structs-enums
```

**Tiếp theo:** [04. Xử lý lỗi](04-error-handling.md)
