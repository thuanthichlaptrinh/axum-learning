//! Bài 01: Ownership (bài tập kèm lời giải và giải thích)
//!
//! Chạy test: cargo test -p rust-01-ownership
//! Muốn tự luyện lại: xoá thân một hàm, thay bằng `todo!()` rồi viết lại cho test xanh.
//! Lý thuyết: docs/rust-docs/01-ownership.md

/// Bài 1: Nhận quyền sở hữu, sửa, rồi trả quyền sở hữu lại.
///
/// Ý chính: tham số `s: String` (không có `&`) nghĩa là hàm LẤY quyền sở hữu chuỗi.
/// Nơi gọi không dùng được biến của nó nữa, trừ khi ta trả lại.
pub fn append_exclamation(mut s: String) -> String {
    // `mut s`: muốn sửa một biến thì phải khai báo mut. Ở đây là sửa tham số.
    // Vì ta đang SỞ HỮU s nên được sửa thoải mái.
    s.push('!'); // push thêm MỘT ký tự (char, nháy đơn); push_str thêm một chuỗi

    // Dòng cuối không có `;` → trả về s.
    // Quyền sở hữu s chuyển ra cho nơi gọi, nên vùng nhớ KHÔNG bị giải phóng ở đây.
    s
}

/// Bài 2: Nhận hai String, giữ lại cái dài hơn.
///
/// Ý chính: hàm sở hữu cả a và b. Cái được trả về thì "sống tiếp",
/// cái còn lại tự bị drop (giải phóng) khi hàm kết thúc. Không cần gọi free.
pub fn keep_longer(a: String, b: String) -> String {
    // `.len()` đếm BYTE, còn `.chars().count()` đếm KÝ TỰ.
    // "ếế" có 2 ký tự nhưng mỗi ký tự chiếm 3 byte → len() = 6.
    // Đề yêu cầu đếm ký tự nên dùng chars().count().
    if b.chars().count() > a.chars().count() {
        b // trả b → b move ra ngoài; a bị drop ở dấu } cuối hàm
    } else {
        a // bằng nhau hoặc a dài hơn → trả a; b bị drop
    }
    // `if` là biểu thức nên giá trị của nhánh được chọn chính là giá trị trả về của hàm.
}

/// Bài 3: Tách vector thành (số chẵn, số lẻ).
///
/// Ý chính: `into_iter()` lấy quyền sở hữu TỪNG phần tử (vector `v` bị tiêu thụ).
pub fn split_even_odd(v: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
    // `partition` chia iterator thành 2 collection theo một điều kiện:
    //   - phần tử làm closure trả true  → vào collection thứ nhất
    //   - phần tử làm closure trả false → vào collection thứ hai
    // `|n| n % 2 == 0` là closure (hàm ẩn danh): nhận n, trả true nếu n chẵn.
    // Với số âm: -2 % 2 == 0 nên vẫn đúng; -1 % 2 == -1 (khác 0) nên là lẻ.
    v.into_iter().partition(|n| n % 2 == 0)

    // Cách viết bằng vòng lặp, cho dễ hiểu:
    // let mut even = Vec::new();
    // let mut odd = Vec::new();
    // for n in v {              // `for n in v` cũng là into_iter: lấy từng phần tử
    //     if n % 2 == 0 { even.push(n) } else { odd.push(n) }
    // }
    // (even, odd)               // trả về một tuple 2 phần tử
}

/// Bài 4: Tạo hai String độc lập (hai vùng nhớ khác nhau) có cùng nội dung.
///
/// Ý chính: `&str` chỉ là tham chiếu (mượn). Muốn có String SỞ HỮU dữ liệu
/// thì phải cấp phát vùng nhớ mới và copy nội dung vào.
pub fn two_copies(s: &str) -> (String, String) {
    // to_string(): tạo một String mới trên heap, copy nội dung của s vào
    let first = s.to_string();

    // clone(): copy TOÀN BỘ dữ liệu sang một vùng nhớ khác.
    // Nếu viết `let second = first;` thì đó là MOVE: first không dùng được nữa,
    // và không có bản thứ hai nào cả.
    let second = first.clone();

    (first, second) // hai String, hai vùng nhớ riêng (test kiểm tra bằng as_ptr)
}

/// Bài 5: Thêm phần tử vào vector rồi trả vector lại.
///
/// Ý chính: `extra` bị MOVE vào vector. Sau khi push, vector là chủ của chuỗi đó.
pub fn push_owned(mut items: Vec<String>, extra: String) -> Vec<String> {
    items.push(extra); // extra move vào items; từ đây không dùng biến extra được nữa
    items // trả quyền sở hữu vector cho nơi gọi
}

/// Bài 6: Copy vs Move.
///
/// Ý chính: i32 là kiểu `Copy` (nhỏ, nằm hoàn toàn trên stack).
/// Dùng a, b nhiều lần cũng được vì mỗi lần dùng chỉ là sao chép giá trị.
pub fn sum_and_max(a: i32, b: i32) -> (i32, i32) {
    // a và b được dùng 2 lần mỗi biến mà không lỗi gì.
    // Nếu a, b là String thì lần dùng đầu đã move mất, lần thứ hai sẽ báo lỗi E0382.
    (a + b, a.max(b)) // max() trả về số lớn hơn trong hai số
}
