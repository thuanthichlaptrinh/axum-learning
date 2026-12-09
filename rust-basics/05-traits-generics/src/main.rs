//! Bài 05: Trait và Generic
//!
//! Chạy:  cargo run -p rust-05-traits-generics
//! Bài tập: src/exercises.rs → cargo test -p rust-05-traits-generics
//! Lý thuyết: docs/rust-docs/05-traits-generics.md
//!
//! Trait = tập hành vi chung (giống interface). Generic = viết code một lần cho nhiều kiểu.
//! Axum dựa rất nhiều vào trait: Handler, IntoResponse, FromRequest, Clone, Send, Sync...

use std::fmt::{self, Display};

trait Summary {
    fn author(&self) -> String;

    /// Method mặc định: kiểu nào implement Summary cũng có sẵn, có thể ghi đè
    fn summarize(&self) -> String {
        format!("(Đọc thêm từ {}...)", self.author())
    }
}

struct Tweet {
    username: String,
    content: String,
}

struct Article {
    title: String,
    author: String,
}

impl Summary for Tweet {
    fn author(&self) -> String {
        format!("@{}", self.username)
    }

    fn summarize(&self) -> String {
        format!("{}: {}", self.author(), self.content)
    }
}

impl Summary for Article {
    fn author(&self) -> String {
        self.author.clone()
    }
    // dùng summarize mặc định
}

/// Implement trait của thư viện chuẩn cho kiểu của mình
impl Display for Article {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "«{}» của {}", self.title, self.author)
    }
}

// --- Ba cách viết cùng một ràng buộc ---

/// 1. impl Trait ở tham số: ngắn gọn
fn notify(item: &impl Summary) -> String {
    format!("Tin mới! {}", item.summarize())
}

/// 2. Generic với trait bound
fn notify_generic<T: Summary>(item: &T) -> String {
    format!("Tin mới! {}", item.summarize())
}

/// 3. where clause: dễ đọc khi có nhiều ràng buộc
fn show_both<T, U>(a: &T, b: &U) -> String
where
    T: Summary,
    U: Summary + Display,
{
    format!("{} | {}", a.summarize(), b)
}

/// Generic struct
#[derive(Debug)]
struct Pair<T> {
    a: T,
    b: T,
}

impl<T: PartialOrd + Display> Pair<T> {
    fn larger(&self) -> &T {
        if self.a >= self.b { &self.a } else { &self.b }
    }
}

fn main() {
    let tweet = Tweet {
        username: "rustlang".into(),
        content: "Rust 2024 edition!".into(),
    };
    let article = Article {
        title: "Học Axum".into(),
        author: "An".into(),
    };

    println!("== 1. Trait và method mặc định ==");
    println!("{}", tweet.summarize());
    println!("{}", article.summarize());

    println!("\n== 2. Display ==");
    println!("{article}");

    println!("\n== 3. impl Trait / generic / where ==");
    println!("{}", notify(&tweet));
    println!("{}", notify_generic(&article));
    println!("{}", show_both(&tweet, &article));

    println!("\n== 4. Static dispatch vs dynamic dispatch ==");
    // Generic (static): compiler tạo một bản hàm cho mỗi kiểu, nhanh nhất.
    // dyn Trait (dynamic): một danh sách chứa NHIỀU kiểu khác nhau, gọi qua vtable.
    let feed: Vec<Box<dyn Summary>> = vec![Box::new(tweet), Box::new(article)];
    for item in &feed {
        println!("  {}", item.summarize());
    }

    println!("\n== 5. Generic struct ==");
    let p = Pair { a: 3, b: 9 };
    println!("{p:?} → lớn hơn: {}", p.larger());
    let p = Pair {
        a: "táo",
        b: "chuối",
    };
    println!("lớn hơn (theo thứ tự chữ): {}", p.larger());

    println!("\n== 6. Derive: compiler tự implement trait ==");
    #[derive(Debug, Clone, PartialEq, Default)]
    struct Config {
        port: u16,
        debug: bool,
    }
    let c = Config::default();
    println!("{c:?}, bằng nhau? {}", c == c.clone());

    println!("\n→ Giờ hãy mở src/exercises.rs và làm bài tập.");
}
