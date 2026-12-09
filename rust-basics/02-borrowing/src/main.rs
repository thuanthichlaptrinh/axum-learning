//! Bài 02: Borrowing (mượn), slice và lifetime
//!
//! Chạy:  cargo run -p rust-02-borrowing
//! Bài tập: src/exercises.rs → cargo test -p rust-02-borrowing
//! Lý thuyết: docs/rust-docs/02-borrowing.md
//!
//! Quy tắc mượn, tại một thời điểm chỉ được MỘT trong hai:
//! - Nhiều tham chiếu đọc `&T`, HOẶC
//! - Đúng một tham chiếu ghi `&mut T`.
//!
//! Và tham chiếu không bao giờ được sống lâu hơn dữ liệu nó trỏ tới.

fn main() {
    println!("== 1. & : mượn để đọc, không lấy quyền sở hữu ==");
    let s = String::from("hello");
    let len = calculate_length(&s);
    println!("'{s}' dài {len} byte (s vẫn dùng được)");

    println!("\n== 2. &mut : mượn để sửa ==");
    let mut s = String::from("hello");
    change(&mut s);
    println!("sau khi sửa: {s}");

    println!("\n== 3. Không được vừa đọc vừa ghi cùng lúc ==");
    let mut v = vec![1, 2, 3];
    let first = &v[0];
    println!("phần tử đầu: {first}"); // lần cuối dùng `first`
    v.push(4); // ✅ OK vì `first` không còn được dùng sau dòng này (NLL)
    // println!("{first}"); // ❌ Bỏ comment: E0502, vừa mượn đọc vừa mượn ghi
    println!("v = {v:?}");

    println!("\n== 4. Slice: mượn một phần của dữ liệu ==");
    let text = String::from("xin chào rust");
    let word = first_word(&text);
    println!("từ đầu tiên: {word}");
    let arr = [10, 20, 30, 40, 50];
    let middle = &arr[1..4];
    println!("slice mảng: {middle:?}");

    println!("\n== 5. &str và String ==");
    let owned: String = String::from("có sở hữu, nằm trên heap, sửa được");
    let borrowed: &str = &owned; // String → &str miễn phí
    let literal: &'static str = "chuỗi literal sống suốt chương trình";
    print_it(borrowed);
    print_it(literal);
    // → Tham số hàm nên nhận `&str` thay vì `&String` để dùng được cho cả hai.

    println!("\n== 6. Lifetime: kết quả sống bao lâu? ==");
    let a = String::from("dài hơn");
    let result;
    {
        let b = String::from("ngắn");
        result = longest(&a, &b);
        println!("dài nhất: {result}");
    }
    // println!("{result}"); // ❌ Bỏ comment: b đã bị drop mà result có thể trỏ vào b

    println!("\n== 7. Struct chứa tham chiếu cần lifetime ==");
    let novel = String::from("Gọi tôi là Ishmael. Vài năm trước...");
    let first_sentence = novel.split('.').next().unwrap_or("");
    let excerpt = Excerpt {
        part: first_sentence,
    };
    println!("trích: {}", excerpt.part);

    println!("\n→ Giờ hãy mở src/exercises.rs và làm bài tập.");
}

fn calculate_length(s: &str) -> usize {
    s.len()
}

fn change(s: &mut String) {
    s.push_str(", world");
}

fn first_word(s: &str) -> &str {
    s.split_whitespace().next().unwrap_or("")
}

fn print_it(s: &str) {
    println!("  {s}");
}

/// `'a` nói rằng: kết quả sống không lâu hơn cái ngắn nhất trong `x` và `y`
fn longest<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() >= y.len() { x } else { y }
}

/// Excerpt không được sống lâu hơn chuỗi mà `part` trỏ tới
struct Excerpt<'a> {
    part: &'a str,
}
