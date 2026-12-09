# 00. Bắt đầu: biến, kiểu dữ liệu, hàm, điều khiển

Bài này giới thiệu những thứ cơ bản nhất để đọc được code Rust. Nếu đã biết một ngôn ngữ khác (JavaScript, Python, Java...), bạn sẽ thấy phần lớn quen thuộc. Hãy chú ý các điểm **khác biệt** được đánh dấu ⚠️.

Để thử code: tạo một project nháp và sửa `src/main.rs`.

```bash
cargo new nhap && cd nhap
cargo run
```

## 1. Chương trình đầu tiên

```rust
fn main() {
    println!("Xin chào!");
}
```

- `fn main()` là điểm bắt đầu của chương trình.
- `println!` có dấu `!` vì nó là **macro**, không phải hàm. Tạm hiểu macro là "hàm đặc biệt", nhận được số tham số tuỳ ý.
- Mỗi câu lệnh kết thúc bằng `;`.

## 2. Biến: mặc định KHÔNG đổi được ⚠️

```rust
let x = 5;
// x = 6;        // ❌ lỗi: cannot assign twice to immutable variable

let mut y = 5;   // muốn đổi thì phải ghi rõ `mut`
y = 6;           // ✅
```

Vì sao? Rust muốn bạn **nói rõ** chỗ nào dữ liệu sẽ thay đổi. Đọc code thấy `mut` là biết ngay biến này sẽ bị sửa, ít bug hơn.

**Shadowing**: khai báo lại biến cùng tên bằng `let`. Đây là một biến **mới**, có thể khác kiểu:

```rust
let input = "42";               // &str
let input: i32 = input.parse().unwrap(); // giờ là i32
```

## 3. Kiểu dữ liệu

Rust là ngôn ngữ **kiểu tĩnh**: mọi biến có kiểu xác định lúc compile. Phần lớn thời gian compiler **tự suy ra kiểu**, bạn không cần ghi.

```rust
let a = 10;          // compiler suy ra i32
let b: u8 = 255;     // ghi rõ kiểu
let c = 3.14;        // f64
let d = true;        // bool
let e = 'á';         // char (một ký tự Unicode, dùng nháy đơn)
let f = "chuỗi";     // &str (dùng nháy kép)
```

| Nhóm | Kiểu | Ghi chú |
| --- | --- | --- |
| Số nguyên có dấu | `i8`, `i16`, `i32`, `i64`, `i128`, `isize` | `i32` là mặc định |
| Số nguyên không dấu | `u8`, `u16`, `u32`, `u64`, `u128`, `usize` | `usize` dùng cho chỉ số, độ dài |
| Số thực | `f32`, `f64` | `f64` là mặc định |
| Logic | `bool` | `true` / `false` |
| Ký tự | `char` | 4 byte, chứa được mọi ký tự Unicode |
| Tuple | `(i32, &str)` | Nhóm vài giá trị khác kiểu: `let t = (1, "a"); t.0` |
| Mảng | `[i32; 3]` | Số phần tử cố định: `let a = [1, 2, 3];` |

⚠️ Rust **không tự đổi kiểu** giữa các số:

```rust
let a: i32 = 5;
let b: i64 = 10;
// let c = a + b;          // ❌ lỗi: không cộng i32 với i64 được
let c = a as i64 + b;      // ✅ đổi kiểu rõ ràng bằng `as`
```

### Hai loại chuỗi: `String` và `&str`

Đây là điểm làm người mới bối rối nhất. Tạm nhớ như sau, lý do sẽ rõ ở bài 01 và 02:

| | `String` | `&str` |
| --- | --- | --- |
| Là gì | Chuỗi **sở hữu** dữ liệu, sửa được, kéo dài được | **Tham chiếu** (mượn) tới một đoạn chuỗi ở đâu đó |
| Tạo | `String::from("a")`, `"a".to_string()` | `"a"` (chuỗi literal), `&my_string` |
| Dùng khi | Cần lưu giữ, sửa | Chỉ cần đọc (tham số hàm) |

```rust
let mut s = String::from("xin");
s.push_str(" chào");   // sửa được
let r: &str = &s;      // mượn để đọc
```

## 4. Hàm

```rust
fn add(a: i32, b: i32) -> i32 {
    a + b   // ⚠️ KHÔNG có dấu `;` → đây là giá trị trả về
}

fn greet(name: &str) {
    println!("Chào {name}");   // không trả về gì (thực ra trả về `()`)
}

fn main() {
    let sum = add(2, 3);
    greet("An");
    println!("{sum}");
}
```

- Tham số **bắt buộc ghi kiểu**.
- `-> i32` là kiểu trả về.
- ⚠️ **Dòng cuối không có `;`** là giá trị trả về. Thêm `;` vào thì hàm trả về `()` và báo lỗi sai kiểu. Có thể dùng `return x;` để trả về sớm.

### Biểu thức (expression) và câu lệnh (statement)

Trong Rust gần như mọi thứ đều là **biểu thức**, tức là có giá trị:

```rust
let max = if a > b { a } else { b };   // if trả về giá trị

let label = match n {                  // match cũng vậy
    0 => "không",
    _ => "khác không",
};

let y = {
    let x = 3;
    x + 1        // khối { } trả về giá trị của dòng cuối → y = 4
};
```

## 5. Điều khiển luồng

```rust
// if: điều kiện phải là bool, không cần ngoặc tròn
if n < 0 {
    println!("âm");
} else if n == 0 {
    println!("không");
} else {
    println!("dương");
}

// loop: lặp vô hạn, dùng break để thoát (có thể trả giá trị)
let mut count = 0;
let result = loop {
    count += 1;
    if count == 10 {
        break count * 2;
    }
};

// while
while count > 0 {
    count -= 1;
}

// for: duyệt qua một dãy
for i in 0..5 {        // 0, 1, 2, 3, 4   (0..=5 thì có cả 5)
    println!("{i}");
}
for name in ["An", "Bình"] {
    println!("{name}");
}
```

## 6. In ra màn hình

```rust
let name = "An";
let age = 20;
println!("{name} {age} tuổi");          // chèn biến trực tiếp
println!("{} {} tuổi", name, age);      // theo vị trí
println!("{:?}", vec![1, 2, 3]);        // {:?} in dạng debug (cho Vec, struct...)
println!("{:#?}", vec![1, 2, 3]);       // debug, in đẹp nhiều dòng
println!("{:.2}", 3.14159);             // 2 chữ số thập phân
let s = format!("{name}-{age}");        // giống println! nhưng trả về String
```

## 7. Comment

```rust
// comment một dòng
/* comment nhiều dòng */
/// doc comment: tài liệu cho hàm/struct ngay bên dưới (cargo doc đọc được)
```

## 8. Đọc lỗi compile

Compiler Rust rất "khó tính" nhưng thông báo lỗi rất chi tiết. Ví dụ:

```
error[E0384]: cannot assign twice to immutable variable `x`
 --> src/main.rs:3:5
  |
2 |     let x = 5;
  |         - first assignment to `x`
3 |     x = 6;
  |     ^^^^^ cannot assign twice to immutable variable
  |
help: consider making this binding mutable
  |
2 |     let mut x = 5;
  |         +++
```

Cách đọc:

1. Dòng đầu: **mã lỗi** (`E0384`) và mô tả ngắn.
2. `-->`: file, dòng, cột.
3. Phần giữa: chỉ chính xác chỗ sai.
4. `help:`: thường là **cách sửa luôn**.

Muốn đọc giải thích dài về một mã lỗi: `rustc --explain E0384`.

## Tóm tắt

- Biến mặc định không đổi được, muốn đổi thì dùng `let mut`.
- Kiểu tĩnh, compiler tự suy ra phần lớn; không tự đổi kiểu giữa các số.
- `String` (sở hữu) và `&str` (mượn) là hai loại chuỗi khác nhau.
- Dòng cuối của hàm không có `;` là giá trị trả về.
- `if`, `match`, khối `{}` đều trả về giá trị.

**Tiếp theo:** [01. Ownership](01-ownership.md), khái niệm quan trọng nhất của Rust.
