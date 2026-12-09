//! Bài 03: Struct, Enum, match và Option
//!
//! Chạy:  cargo run -p rust-03-structs-enums
//! Bài tập: src/exercises.rs → cargo test -p rust-03-structs-enums
//! Lý thuyết: docs/rust-docs/03-structs-enums.md

#[derive(Debug, Clone, PartialEq)]
struct User {
    name: String,
    email: String,
    active: bool,
}

impl User {
    /// "Associated function" (không có self): thường dùng làm constructor
    fn new(name: &str, email: &str) -> Self {
        Self {
            name: name.to_string(),
            email: email.to_string(),
            active: true,
        }
    }

    /// Method mượn đọc: &self
    fn greeting(&self) -> String {
        format!("Xin chào {} <{}>", self.name, self.email)
    }

    /// Method mượn ghi: &mut self
    fn deactivate(&mut self) {
        self.active = false;
    }
}

/// Tuple struct và unit struct
struct Meters(f64);

/// Enum: một giá trị là MỘT trong các biến thể; mỗi biến thể có thể mang dữ liệu khác nhau
#[derive(Debug)]
enum Message {
    Quit,
    Move { x: i32, y: i32 },
    Write(String),
    ChangeColor(u8, u8, u8),
}

fn handle(msg: &Message) -> String {
    // match phải xử lý MỌI trường hợp, quên một biến thể là lỗi compile
    match msg {
        Message::Quit => "thoát".to_string(),
        Message::Move { x, y } => format!("di chuyển tới ({x}, {y})"),
        Message::Write(text) => format!("viết: {text}"),
        Message::ChangeColor(r, g, b) => format!("đổi màu #{r:02x}{g:02x}{b:02x}"),
    }
}

fn main() {
    println!("== 1. Struct và impl ==");
    let mut user = User::new("An", "an@example.com");
    println!("{}", user.greeting());
    user.deactivate();
    println!("{user:?}"); // in nhờ #[derive(Debug)]
    println!("{user:#?}"); // in đẹp nhiều dòng

    // Struct update syntax: lấy các field còn lại từ user
    let user2 = User {
        name: "Bình".into(),
        ..user.clone()
    };
    println!("user2: {} active={}", user2.name, user2.active);

    let d = Meters(3.5);
    println!("tuple struct: {} m", d.0);

    println!("\n== 2. Enum và match ==");
    let messages = [
        Message::Quit,
        Message::Move { x: 1, y: 2 },
        Message::Write("hello".into()),
        Message::ChangeColor(255, 128, 0),
    ];
    for m in &messages {
        println!("{m:?} → {}", handle(m));
    }

    println!("\n== 3. Option<T>: Rust không có null ==");
    let numbers = [10, 20, 30];
    let found: Option<&i32> = numbers.iter().find(|&&n| n > 15);
    match found {
        Some(n) => println!("tìm thấy {n}"),
        None => println!("không có"),
    }

    // if let: khi chỉ quan tâm một trường hợp
    if let Some(last) = numbers.last() {
        println!("phần tử cuối: {last}");
    }

    // Các method tiện dụng của Option
    let maybe: Option<i32> = numbers.iter().copied().find(|&n| n > 100);
    println!("unwrap_or: {}", maybe.unwrap_or(0));
    println!("map: {:?}", Some(5).map(|n| n * 2));

    println!("\n== 4. match nâng cao: khoảng, guard, nhiều mẫu ==");
    for n in [-3, 0, 7, 42] {
        let kind = match n {
            i32::MIN..=-1 => "âm",
            0 => "không",
            1..=9 => "một chữ số",
            n if n % 2 == 0 => "chẵn, nhiều chữ số",
            _ => "lẻ, nhiều chữ số",
        };
        println!("{n}: {kind}");
    }

    println!("\n→ Giờ hãy mở src/exercises.rs và làm bài tập.");
}
