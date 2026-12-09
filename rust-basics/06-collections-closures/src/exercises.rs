//! Bài 06: Collection, Closure, Iterator (bài tập kèm lời giải và giải thích)
//!
//! Chạy test: cargo test -p rust-06-collections-closures
//! Muốn tự luyện lại: xoá thân một hàm, thay bằng `todo!()` rồi viết lại cho test xanh.
//! Lý thuyết: docs/rust-docs/06-collections-closures.md

use std::collections::{BTreeMap, HashMap};

/// Bài 1: Đếm tần suất từ.
///
/// Ý chính: entry API của HashMap: "lấy chỗ của key này; chưa có thì chèn giá trị mặc định".
pub fn word_frequencies(text: &str) -> HashMap<String, usize> {
    let mut map = HashMap::new();

    for word in text.split_whitespace() {
        // trim_matches(điều kiện): cắt bỏ ký tự ở HAI ĐẦU khi điều kiện đúng.
        // `|c: char| !c.is_alphanumeric()`: closure trả true với ký tự không phải chữ/số,
        // tức là dấu câu. "Rust," thành "Rust", "..." thành "" (rỗng).
        let word = word
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase(); // "Rust" thành "rust"; to_lowercase trả về String mới

        if !word.is_empty() {
            // entry(word): lấy "ô" của key word (word bị MOVE vào map nếu chưa có)
            // or_insert(0): chưa có thì đặt 0; trả về &mut usize trỏ vào giá trị
            // *... += 1: dereference rồi cộng 1
            *map.entry(word).or_insert(0) += 1;
        }
    }
    map
}

/// Bài 2: Lọc rồi biến đổi.
pub fn squares_of_evens(v: &[i32]) -> Vec<i32> {
    v.iter() // phần tử là &i32
        // filter nhận THAM CHIẾU tới phần tử, tức là &&i32.
        // Pattern `|&&n|` gỡ cả hai lớp & để có n: i32 cho dễ tính.
        .filter(|&&n| n % 2 == 0)
        .map(|n| n * n) // n là &i32; phép nhân &i32 * &i32 vẫn ra i32
        .collect()
}

/// Bài 3: Hàm nhận closure.
///
/// Ý chính: `F: Fn(i32) -> i32` nghĩa là F là kiểu của một closure (hoặc hàm)
/// nhận i32, trả i32, và chỉ ĐỌC biến bắt được (Fn). Gọi nó như hàm: `f(x)`.
pub fn apply_all<F: Fn(i32) -> i32>(v: &[i32], f: F) -> Vec<i32> {
    // `|&x|` gỡ & để x là i32, rồi truyền vào f
    v.iter().map(|&x| f(x)).collect()
}

/// Bài 4: Hàm TRẢ VỀ closure.
///
/// Ý chính: `move` bắt buộc. Closure dùng `n`, mà `n` là tham số sẽ chết
/// khi hàm make_adder kết thúc. `move` chuyển n VÀO closure để closure
/// sở hữu bản của riêng nó (i32 là Copy nên thực chất là sao chép).
/// Thiếu move sẽ lỗi: "closure may outlive the current function".
pub fn make_adder(n: i32) -> impl Fn(i32) -> i32 {
    move |x| x + n
}

/// Bài 5: Closure có trạng thái.
///
/// Ý chính: `count` được move vào closure và SỐNG cùng closure.
/// Mỗi lần gọi, closure sửa count của chính nó, nên kiểu là FnMut (vì có sửa).
/// Mỗi lần gọi make_counter() tạo ra một closure MỚI với count riêng.
pub fn make_counter() -> impl FnMut() -> u32 {
    let mut count = 0;
    move || {
        count += 1;
        count // trả về giá trị sau khi tăng: 1, 2, 3...
    }
}

#[derive(Debug, Clone)]
pub struct Student {
    pub name: String,
    pub score: u32,
}

/// Bài 6: Sắp xếp nhiều tiêu chí.
///
/// Ý chính: sắp xếp TRÊN THAM CHIẾU (Vec<&Student>) để không phải clone Student.
/// Kết quả là &str trỏ vào name của students gốc.
pub fn top_students(students: &[Student], n: usize) -> Vec<&str> {
    let mut sorted: Vec<&Student> = students.iter().collect();

    // sort_by nhận closure so sánh 2 phần tử, trả về Ordering (Less/Equal/Greater).
    sorted.sort_by(|a, b| {
        b.score
            .cmp(&a.score) // b so với a (đảo ngược) → điểm GIẢM dần
            .then_with(|| a.name.cmp(&b.name)) // bằng điểm thì xét tên TĂNG dần
    });

    sorted
        .into_iter()
        .take(n) // lấy tối đa n phần tử; n lớn hơn số học sinh cũng không lỗi
        .map(|s| s.name.as_str()) // &String → &str
        .collect()
}

/// Bài 7: Nhóm theo độ dài.
///
/// Ý chính: BTreeMap giữ key theo thứ tự tăng dần (HashMap thì không có thứ tự).
pub fn group_by_len(words: &[&str]) -> BTreeMap<usize, Vec<String>> {
    let mut groups: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for word in words {
        groups
            .entry(word.chars().count()) // key = số KÝ TỰ ("ếế" là 2, không phải 6)
            .or_default() // chưa có key thì tạo Vec rỗng (Default của Vec)
            .push(word.to_string()); // &str → String rồi thêm vào nhóm
    }
    groups
}

/// Bài 8: Trung bình cộng.
pub fn average(v: &[f64]) -> Option<f64> {
    if v.is_empty() {
        None // tránh chia cho 0
    } else {
        // sum::<f64>(): chỉ rõ kiểu tổng (turbofish)
        // v.len() là usize, phải `as f64` mới chia được (Rust không tự đổi kiểu số)
        Some(v.iter().sum::<f64>() / v.len() as f64)
    }
}
