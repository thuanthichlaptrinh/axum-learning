//! Bài 04: Xử lý lỗi với Result, toán tử ?, và kiểu lỗi tự định nghĩa
//!
//! Chạy:  cargo run -p rust-04-error-handling
//! Bài tập: src/exercises.rs → cargo test -p rust-04-error-handling
//! Lý thuyết: docs/rust-docs/04-error-handling.md
//!
//! - Lỗi không phục hồi được (bug): panic!
//! - Lỗi có thể xảy ra bình thường (input sai, file không có): Result<T, E>

use std::{fmt, num::ParseIntError};

fn main() {
    println!("== 1. Result và match ==");
    for input in ["42", "abc"] {
        match input.parse::<i32>() {
            Ok(n) => println!("'{input}' → Ok({n})"),
            Err(e) => println!("'{input}' → Err({e})"),
        }
    }

    println!("\n== 2. Toán tử ? : trả lỗi sớm cho nơi gọi ==");
    println!("{:?}", double_number("21"));
    println!("{:?}", double_number("x"));

    println!("\n== 3. Các method tiện dụng ==");
    let r: Result<i32, String> = Err("hỏng".into());
    println!("unwrap_or: {}", r.clone().unwrap_or(0));
    println!("map_err: {:?}", r.map_err(|e| format!("lỗi: {e}")));
    let opt: Option<i32> = None;
    println!("Option → Result: {:?}", opt.ok_or("không có giá trị"));

    println!("\n== 4. Kiểu lỗi riêng + From để dùng ? với nhiều loại lỗi ==");
    for input in ["8080", "", "abc", "70000"] {
        match parse_port(input) {
            Ok(p) => println!("'{input}' → port {p}"),
            Err(e) => println!("'{input}' → lỗi: {e}"),
        }
    }

    println!("\n== 5. unwrap / expect: chỉ dùng khi CHẮC CHẮN không lỗi (hoặc trong test) ==");
    let n: i32 = "5".parse().expect("hằng số luôn hợp lệ");
    println!("n = {n}");
    // let boom: i32 = "x".parse().unwrap(); // ❌ panic lúc chạy

    println!("\n→ Giờ hãy mở src/exercises.rs và làm bài tập.");
}

fn double_number(s: &str) -> Result<i32, ParseIntError> {
    let n: i32 = s.trim().parse()?; // lỗi → return Err ngay
    Ok(n * 2)
}

#[derive(Debug)]
enum PortError {
    Empty,
    NotNumber(ParseIntError),
    OutOfRange(u32),
}

impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PortError::Empty => write!(f, "chuỗi rỗng"),
            PortError::NotNumber(e) => write!(f, "không phải số ({e})"),
            PortError::OutOfRange(n) => write!(f, "{n} vượt quá 65535"),
        }
    }
}

impl std::error::Error for PortError {}

/// Nhờ impl From, `?` tự chuyển ParseIntError → PortError
impl From<ParseIntError> for PortError {
    fn from(e: ParseIntError) -> Self {
        PortError::NotNumber(e)
    }
}

fn parse_port(s: &str) -> Result<u16, PortError> {
    if s.is_empty() {
        return Err(PortError::Empty);
    }
    let n: u32 = s.parse()?; // ParseIntError → PortError nhờ From
    u16::try_from(n).map_err(|_| PortError::OutOfRange(n))
}
