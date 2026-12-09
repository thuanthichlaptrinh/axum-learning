//! Bài 01: Ownership (quyền sở hữu)
//!
//! Chạy:  cargo run -p rust-01-ownership
//! Bài tập: src/exercises.rs → cargo test -p rust-01-ownership
//! Lý thuyết: docs/rust-docs/01-ownership.md
//!
//! Ba quy tắc:
//! 1. Mỗi giá trị có đúng MỘT chủ sở hữu (owner).
//! 2. Tại một thời điểm chỉ có một owner.
//! 3. Owner ra khỏi scope → giá trị bị drop (giải phóng bộ nhớ).

fn main() {
    println!("== 1. Move: gán String cho biến khác là CHUYỂN quyền sở hữu ==");
    let s1 = String::from("hello");
    let s2 = s1; // s1 bị move sang s2, s1 không dùng được nữa
    // println!("{s1}"); // ❌ Bỏ comment để xem lỗi E0382: borrow of moved value
    println!("s2 = {s2}");

    println!("\n== 2. Clone: muốn giữ cả hai thì sao chép dữ liệu (tốn bộ nhớ) ==");
    let a = String::from("rust");
    let b = a.clone();
    println!("a = {a}, b = {b}");

    println!("\n== 3. Copy: kiểu nhỏ nằm trên stack (i32, bool, char, f64...) tự sao chép ==");
    let x = 5;
    let y = x; // x vẫn dùng được vì i32 implement Copy
    println!("x = {x}, y = {y}");

    println!("\n== 4. Truyền vào hàm cũng là move ==");
    let s = String::from("owned");
    takes_ownership(s);
    // println!("{s}"); // ❌ s đã bị move vào hàm

    let s = gives_back(String::from("trả lại"));
    println!("nhận lại: {s}");

    println!("\n== 5. Drop: owner ra khỏi scope thì giá trị bị huỷ ==");
    {
        let _a = Noisy("A");
        println!("  đang ở trong scope");
    } // _a bị drop ở đây
    println!("  đã ra khỏi scope");

    let b = Noisy("B");
    drop(b); // drop thủ công
    println!("  sau khi drop thủ công");

    println!("\n== 6. Move trong vòng lặp ==");
    let names = vec![String::from("An"), String::from("Bình")];
    for name in &names {
        // &names: chỉ mượn, names vẫn dùng được sau vòng lặp
        println!("  mượn: {name}");
    }
    for name in names {
        // names: move từng phần tử ra, sau vòng lặp names không còn
        println!("  sở hữu: {name}");
    }
    // println!("{names:?}"); // ❌ names đã bị move

    println!("\n→ Giờ hãy mở src/exercises.rs và làm bài tập.");
}

fn takes_ownership(s: String) {
    println!("  hàm nhận: {s}");
} // s bị drop ở đây

fn gives_back(s: String) -> String {
    s // trả quyền sở hữu cho nơi gọi
}

/// Struct in ra màn hình khi bị drop, để thấy thời điểm giải phóng
struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("  drop {}", self.0);
    }
}
