//! Bài 05: Trait và Generic (bài tập kèm lời giải và giải thích)
//!
//! Chạy test: cargo test -p rust-05-traits-generics
//! Muốn tự luyện lại: xoá thân một hàm, thay bằng `todo!()` rồi viết lại cho test xanh.
//! Lý thuyết: docs/rust-docs/05-traits-generics.md

use std::{
    fmt::{self, Display},
    ops::Add,
};

/// Trait = danh sách hành vi. Kiểu nào `impl Describe` thì phải có `describe()`.
pub trait Describe {
    fn describe(&self) -> String;

    /// Method mặc định: mọi kiểu implement Describe tự có shout()
    /// mà không phải viết lại. Nó gọi describe() của chính kiểu đó.
    fn shout(&self) -> String {
        self.describe().to_uppercase()
    }
}

pub struct Dog {
    pub name: String,
}

pub struct Cat {
    pub name: String,
    pub lives: u8,
}

/// Bài 1a: Dog implement Describe.
impl Describe for Dog {
    fn describe(&self) -> String {
        format!("Chó {}", self.name)
    }
}

/// Bài 1b: Cat implement Describe theo cách riêng của nó.
impl Describe for Cat {
    fn describe(&self) -> String {
        format!("Mèo {} ({} mạng)", self.name, self.lives)
    }
}

/// Bài 2: Dynamic dispatch.
///
/// Ý chính: `Box<dyn Describe>` nghĩa là "một thứ BẤT KỲ có trait Describe, nằm trên heap".
/// Một Vec chứa được cả Dog lẫn Cat. Khi gọi describe(), Rust tra bảng method
/// (vtable) lúc chạy để biết gọi bản của Dog hay của Cat.
pub fn describe_all(items: &[Box<dyn Describe>]) -> Vec<String> {
    items
        .iter() // duyệt &Box<dyn Describe>
        .map(|item| item.describe()) // gọi method qua Box: Rust tự "đi xuyên" qua con trỏ
        .collect() // gom thành Vec<String> (kiểu lấy từ kiểu trả về của hàm)
}

/// Bài 3: Hàm generic.
///
/// Ý chính: `T` là kiểu bất kỳ, MIỄN LÀ:
///   - `PartialOrd`: so sánh được bằng `>` (số nguyên, số thực, char... đều có)
///   - `Copy`: sao chép được, để trả về `T` thay vì `&T`
///
/// Thiếu PartialOrd thì dòng `item > max` không compile được.
pub fn largest<T: PartialOrd + Copy>(items: &[T]) -> Option<T> {
    let mut iter = items.iter().copied(); // iterator trả về T (đã copy)

    // `?` dùng với Option: iter.next() là None (slice rỗng) thì return None ngay.
    let mut max = iter.next()?;

    for item in iter {
        // duyệt các phần tử CÒN LẠI (phần tử đầu đã lấy ra rồi)
        if item > max {
            max = item;
        }
    }
    Some(max)
}

/// Bài 4: `impl Display` ở vị trí tham số.
///
/// Ý chính: nhận bất kỳ kiểu nào in được bằng `{}`: số, &str, String, Point...
/// Viết tắt của `fn twice<T: Display>(x: T) -> String`.
pub fn twice(x: impl Display) -> String {
    format!("{x} {x}") // dùng x hai lần được vì format! chỉ MƯỢN x
}

/// Bài 5: Struct generic. Một Stack<T> chứa được bất kỳ kiểu T nào.
#[derive(Debug)]
pub struct Stack<T> {
    items: Vec<T>, // bên trong dùng Vec; phần tử cuối Vec là "đỉnh" stack
}

// `impl<T>`: khai báo T trước rồi mới dùng trong `Stack<T>`.
// Các method này dùng được với MỌI T, không cần ràng buộc gì.
impl<T> Stack<T> {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Nhận `item: T` → item bị MOVE vào stack
    pub fn push(&mut self, item: T) {
        self.items.push(item);
    }

    /// Lấy ra → trả quyền sở hữu cho nơi gọi. Stack rỗng thì None.
    pub fn pop(&mut self) -> Option<T> {
        self.items.pop()
    }

    /// Chỉ xem → trả THAM CHIẾU `&T`, phần tử vẫn ở trong stack.
    /// `&self` (không phải &mut) vì không sửa gì.
    pub fn peek(&self) -> Option<&T> {
        self.items.last()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Có `new()` không tham số thì nên có Default (clippy khuyên vậy).
/// Nhờ đó dùng được `Stack::default()`.
impl<T> Default for Stack<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// Bài 6a: Nạp chồng toán tử `+`. Viết `a + b` thì Rust gọi `a.add(b)`.
impl Add for Point {
    type Output = Point; // "associated type": kết quả của phép cộng là kiểu gì

    fn add(self, other: Point) -> Point {
        Point {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }
}

/// Bài 6b: Chuyển đổi từ tuple. Có `From<(i32, i32)> for Point` thì
/// Rust TỰ ĐỘNG có luôn `(i32, i32): Into<Point>`, nên viết được `(1, 2).into()`.
impl From<(i32, i32)> for Point {
    // `(x, y): (i32, i32)`: tách tuple ngay ở tham số (destructuring)
    fn from((x, y): (i32, i32)) -> Self {
        Point { x, y }
    }
}

/// Bài 6c: Display cho phép `println!("{p}")` và `p.to_string()`.
impl Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}
