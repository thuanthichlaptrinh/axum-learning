//! Bài 03: Struct, Enum, match (bài tập kèm lời giải và giải thích)
//!
//! Chạy test: cargo test -p rust-03-structs-enums
//! Muốn tự luyện lại: xoá thân một hàm, thay bằng `todo!()` rồi viết lại cho test xanh.
//! Lý thuyết: docs/rust-docs/03-structs-enums.md

// derive: để compiler tự viết code cho các trait:
// Debug (in {:?}), Clone + Copy (sao chép; u32 là Copy nên struct cũng Copy được),
// PartialEq (so sánh ==, test dùng assert_eq!).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rectangle {
    pub width: u32,
    pub height: u32,
}

impl Rectangle {
    /// Bài 1a: Constructor. Không có `self` nên gọi bằng `Rectangle::new(3, 4)`.
    pub fn new(width: u32, height: u32) -> Self {
        // `Self` = Rectangle.
        // `width` viết tắt cho `width: width` khi tên biến trùng tên field.
        Self { width, height }
    }

    /// Bài 1b: Hình vuông. Tái sử dụng `new` thay vì viết lại.
    pub fn square(size: u32) -> Self {
        Self::new(size, size)
    }

    /// Bài 1c: Diện tích. `&self` vì chỉ cần ĐỌC dữ liệu.
    pub fn area(&self) -> u32 {
        self.width * self.height
    }

    /// Bài 1d: `other` nằm gọn trong self không? Mượn đọc cả hai.
    pub fn can_hold(&self, other: &Rectangle) -> bool {
        // && là "và": cả hai chiều đều phải đủ lớn
        self.width >= other.width && self.height >= other.height
    }

    /// Bài 1e: Phóng to. `&mut self` vì SỬA dữ liệu của chính nó.
    /// Nơi gọi phải có `let mut r = ...` thì mới gọi `r.scale(3)` được.
    pub fn scale(&mut self, factor: u32) {
        self.width *= factor; // a *= b tương đương a = a * b
        self.height *= factor;
    }
}

/// Enum: một Shape là Circle HOẶC Rect HOẶC Triangle, mỗi loại có dữ liệu riêng.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Circle { radius: f64 },
    Rect { width: f64, height: f64 },
    Triangle { base: f64, height: f64 },
}

/// Bài 2: Diện tích từng loại hình.
///
/// Ý chính: `match` lấy dữ liệu ra khỏi từng biến thể. Phải xử lý ĐỦ cả 3 loại,
/// thiếu một loại là lỗi compile.
pub fn shape_area(shape: &Shape) -> f64 {
    match shape {
        // `Shape::Circle { radius }` vừa kiểm tra "là Circle", vừa lấy field radius ra.
        // Vì shape là tham chiếu (&Shape), radius ở đây là &f64.
        // Phép nhân với &f64 vẫn chạy được nhờ thư viện chuẩn hỗ trợ sẵn.
        Shape::Circle { radius } => std::f64::consts::PI * radius * radius,
        Shape::Rect { width, height } => width * height,
        Shape::Triangle { base, height } => 0.5 * base * height,
    }
}

#[derive(Debug, PartialEq)]
pub enum Command {
    Add(String),
    Done(u32),
    Remove(u32),
    List,
}

/// Bài 3: Phân tích câu lệnh.
///
/// Ý chính: kết hợp `match` với guard (`if`) và `Option` để biểu diễn
/// "có thể không hợp lệ" mà không cần null hay exception.
pub fn parse_command(input: &str) -> Option<Command> {
    // Shadowing: tạo biến `input` mới đã bỏ khoảng trắng hai đầu
    let input = input.trim();

    // split_once(' '): tách tại dấu cách ĐẦU TIÊN → Option<(&str, &str)>
    //   "add mua sữa" → Some(("add", "mua sữa"))
    //   "list"        → None (không có dấu cách)
    let (cmd, rest) = match input.split_once(' ') {
        Some((cmd, rest)) => (cmd, rest.trim()),
        None => (input, ""), // không có dấu cách: cả chuỗi là lệnh, không có tham số
    };

    match cmd {
        // Guard `if !rest.is_empty()`: nhánh này chỉ khớp khi có nội dung.
        // "add" mà không có nội dung sẽ rơi xuống nhánh `_` cuối → None.
        "add" if !rest.is_empty() => Some(Command::Add(rest.to_string())),

        // rest.parse() → Result<u32, ...>: "3" thì Ok(3), "x" hoặc "-1" thì Err
        // .ok()        → chuyển Result thành Option (Err thành None)
        // .map(Command::Done) → Some(3) thành Some(Command::Done(3))
        //   (tên biến thể tuple như Command::Done dùng được như một hàm)
        "done" => rest.parse().ok().map(Command::Done),
        "remove" => rest.parse().ok().map(Command::Remove),

        "list" if rest.is_empty() => Some(Command::List),

        _ => None, // `_` bắt mọi trường hợp còn lại
    }
}

/// Bài 4: Phân loại số bằng match với khoảng giá trị.
pub fn describe_number(n: i32) -> &'static str {
    // &'static str: chuỗi literal nằm sẵn trong chương trình, sống mãi, trả về thoải mái.
    match n {
        i32::MIN..=-1 => "âm", // khoảng từ số nhỏ nhất của i32 đến -1 (`..=` là có cả đầu mút)
        0 => "không",
        1..=9 => "nhỏ",
        10..=99 => "vừa",
        _ => "lớn", // còn lại: từ 100 trở lên
    }
    // Có thể dùng guard `x if x < 0 => "âm"`, nhưng khoảng giá trị giúp
    // compiler kiểm tra được bạn đã bao phủ đủ mọi số chưa.
}

/// Bài 5: Chia an toàn, trả Option thay vì panic.
pub fn safe_divide(a: i32, b: i32) -> Option<i32> {
    // checked_div trả None khi chia cho 0 (hoặc khi tràn số: i32::MIN / -1).
    a.checked_div(b)

    // Viết tay tương đương:
    // if b == 0 { None } else { Some(a / b) }
}
