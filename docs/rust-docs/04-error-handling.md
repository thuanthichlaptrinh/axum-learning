# 04. Xử lý lỗi: Result và toán tử `?`

> Thực hành: `cargo run -p rust-04-error-handling`, bài tập ở `rust-basics/04-error-handling/src/exercises.rs`

## 1. Hai loại lỗi

| Loại | Ví dụ | Rust xử lý bằng |
| --- | --- | --- |
| **Không phục hồi được**: lỗi lập trình, bug | Truy cập phần tử thứ 10 của mảng 3 phần tử | `panic!`: dừng chương trình (hoặc luồng hiện tại) |
| **Có thể xảy ra bình thường**: cần xử lý | User nhập chữ thay vì số, file không tồn tại, mất mạng | `Result<T, E>`: trả lỗi về cho nơi gọi quyết định |

⚠️ Rust **không có exception** (`try/catch`). Lỗi là **một giá trị bình thường** được trả về, và kiểu trả về nói rõ hàm có thể lỗi hay không.

## 2. `Result<T, E>`

```rust
enum Result<T, E> {   // có sẵn trong thư viện chuẩn
    Ok(T),            // thành công, kèm giá trị
    Err(E),           // thất bại, kèm thông tin lỗi
}
```

Nhìn chữ ký hàm là biết ngay nó có thể lỗi:

```rust
fn parse(s: &str) -> Result<i32, ParseIntError>   // có thể lỗi
fn len(s: &str) -> usize                          // không bao giờ lỗi
```

Giống `Option`, compiler **bắt bạn xử lý** trường hợp lỗi:

```rust
match "42".parse::<i32>() {
    Ok(n) => println!("số {n}"),
    Err(e) => println!("lỗi: {e}"),
}
```

Một hàm trả `Result` mà bạn bỏ qua kết quả thì compiler cảnh báo `unused Result that must be used`.

## 3. Toán tử `?`: chuyền lỗi lên trên

Viết `match` cho mọi lời gọi thì rất dài:

```rust
fn double(s: &str) -> Result<i32, ParseIntError> {
    let n = match s.parse::<i32>() {
        Ok(n) => n,
        Err(e) => return Err(e),      // lỗi thì trả về ngay
    };
    Ok(n * 2)
}
```

Toán tử `?` làm đúng việc đó trong một ký tự:

```rust
fn double(s: &str) -> Result<i32, ParseIntError> {
    let n = s.parse::<i32>()?;        // Ok → lấy giá trị; Err → return Err ngay
    Ok(n * 2)
}
```

Có thể nối nhiều lời gọi:

```rust
fn read_config() -> Result<Config, io::Error> {
    let text = fs::read_to_string("config.toml")?;
    let config = parse(&text)?;
    Ok(config)
}
```

⚠️ Chỉ dùng `?` được trong hàm **có kiểu trả về là `Result` (hoặc `Option`)**. Dùng trong `fn main()` thường thì lỗi; muốn dùng thì viết `fn main() -> Result<(), Box<dyn Error>>`.

`?` cũng dùng được với `Option`: `None` thì trả `None` ngay.

## 4. Các method tiện dụng

```rust
let r: Result<i32, String> = Err("hỏng".into());

r.unwrap_or(0)                     // giá trị, hoặc mặc định nếu lỗi
r.unwrap_or_else(|e| e.len() as i32)
r.map(|n| n * 2)                   // biến đổi giá trị Ok
r.map_err(|e| format!("lỗi: {e}")) // biến đổi lỗi
r.is_ok() / r.is_err()
r.ok()                             // Result → Option (bỏ thông tin lỗi)

let o: Option<i32> = None;
o.ok_or("không có")                // Option → Result
o.ok_or_else(|| make_error())      // tạo lỗi chỉ khi cần
```

### `unwrap()` và `expect()`: cẩn thận

```rust
let n: i32 = "5".parse().unwrap();             // lỗi thì PANIC
let n: i32 = "5".parse().expect("phải là số"); // panic kèm thông báo
```

Chỉ dùng khi:

- Bạn **chắc chắn** không thể lỗi (ví dụ parse một hằng số trong code).
- Trong **test** và code thử nghiệm.

⚠️ Trong handler của Axum, `unwrap()` lỗi sẽ panic và request đó nhận về lỗi. Hãy dùng `?` để trả lỗi đàng hoàng.

## 5. Tự định nghĩa kiểu lỗi

Thực tế một hàm có thể gặp **nhiều loại lỗi**. Dùng enum để phân loại:

```rust
use std::fmt;

#[derive(Debug)]
enum ConfigError {
    Missing(String),
    Invalid { key: String, value: String },
}

// Display: thông báo cho người đọc
impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Missing(key) => write!(f, "thiếu biến {key}"),
            ConfigError::Invalid { key, value } => write!(f, "{key} không hợp lệ: {value}"),
        }
    }
}

// Đánh dấu đây là một kiểu lỗi chuẩn
impl std::error::Error for ConfigError {}
```

### `From`: để `?` tự chuyển đổi lỗi

```rust
impl From<ParseIntError> for ConfigError {
    fn from(e: ParseIntError) -> Self {
        ConfigError::Invalid { key: "?".into(), value: e.to_string() }
    }
}

fn get_port(s: &str) -> Result<u16, ConfigError> {
    let n: u16 = s.parse()?;   // ParseIntError tự đổi thành ConfigError nhờ From
    Ok(n)
}
```

`?` thực chất làm: `Err(e) => return Err(From::from(e))`. Đây là lý do trong Axum, chỉ cần `impl From<sqlx::Error> for AppError` (hoặc `#[from]` của crate `thiserror`) là dùng `?` được với lỗi database.

### `Box<dyn Error>`: nhận mọi loại lỗi

Khi không cần phân loại (script, `main`, code thử nghiệm):

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string("a.txt")?;   // io::Error
    let n: i32 = text.trim().parse()?;              // ParseIntError
    println!("{n}");
    Ok(())
}
```

Crate `anyhow` là phiên bản tiện hơn của cách này.

## 6. Liên hệ với Axum

```rust
// Handler trả Result: Ok → response bình thường, Err → response lỗi
async fn get_user(Path(id): Path<u64>) -> Result<Json<User>, AppError> {
    let user = find_user(id).await?;               // lỗi DB → AppError nhờ From
    let user = user.ok_or(AppError::NotFound(id))?; // Option → Result
    Ok(Json(user))
}
```

Toàn bộ docs Axum bài 05 xây trên những gì học ở bài này.

## Tóm tắt

- Bug thì `panic!`; lỗi bình thường thì trả `Result<T, E>`.
- Không có exception: lỗi là giá trị, kiểu trả về cho biết hàm có thể lỗi.
- `?` chuyền lỗi lên nơi gọi, kèm tự chuyển đổi kiểu lỗi qua `From`.
- Tự định nghĩa lỗi bằng enum + `Display` + `Error`.
- Hạn chế `unwrap()` ngoài test.

## Thực hành

```bash
cargo run -p rust-04-error-handling
cargo test -p rust-04-error-handling
```

**Tiếp theo:** [05. Trait và Generic](05-traits-generics.md)
