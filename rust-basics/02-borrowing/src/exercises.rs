//! Bài 02: Borrowing, slice, lifetime (bài tập kèm lời giải và giải thích)
//!
//! Chạy test: cargo test -p rust-02-borrowing
//! Muốn tự luyện lại: xoá thân một hàm, thay bằng `todo!()` rồi viết lại cho test xanh.
//! Lý thuyết: docs/rust-docs/02-borrowing.md

/// Bài 1: Đếm số từ.
///
/// Ý chính: `&str` là MƯỢN để đọc. Hàm không lấy quyền sở hữu,
/// nên nơi gọi vẫn dùng được chuỗi sau khi gọi hàm.
pub fn word_count(text: &str) -> usize {
    // split_whitespace(): tách theo MỌI khoảng trắng (cách, tab, xuống dòng),
    // và bỏ qua các khoảng trắng liền nhau. Vì vậy "xin   chào" vẫn ra 2 từ.
    // count(): đếm số phần tử của iterator.
    text.split_whitespace().count()
}

/// Bài 2: Thêm hậu tố vào chuỗi (sửa trực tiếp).
///
/// Ý chính: `&mut String` là MƯỢN ĐỂ SỬA. Hàm sửa được chuỗi gốc của nơi gọi
/// mà không lấy quyền sở hữu. Nơi gọi phải viết `add_suffix(&mut s, ...)`
/// và bản thân biến s phải là `let mut s`.
pub fn add_suffix(s: &mut String, suffix: &str) {
    // Phải là &mut String (không phải &mut str) vì push_str có thể cần
    // cấp phát thêm bộ nhớ để chuỗi dài ra, và chỉ String làm được việc đó.
    s.push_str(suffix);
}

/// Bài 3: Nhân đôi mọi phần tử (sửa trực tiếp).
///
/// Ý chính: `&mut [i32]` là mượn sửa một SLICE. Hàm nhận được cả Vec lẫn mảng.
pub fn double_all(v: &mut [i32]) {
    // iter_mut(): duyệt từng phần tử dưới dạng `&mut i32` (tham chiếu sửa được).
    for x in v.iter_mut() {
        // x là &mut i32, tức là một tham chiếu chứ không phải số.
        // `*x` (dereference) nghĩa là "giá trị mà x trỏ tới".
        *x *= 2;
    }
}

/// Bài 4: Từ đầu tiên, dưới dạng slice của chuỗi gốc.
///
/// Ý chính: kết quả `&str` TRỎ VÀO chuỗi `s`, không tạo chuỗi mới.
/// Compiler tự hiểu kết quả sống không lâu hơn `s` (lifetime elision),
/// nên ở đây không cần ghi `'a`.
pub fn first_word(s: &str) -> &str {
    // split_whitespace() trả về các slice trỏ vào s (không copy gì cả).
    // next(): lấy phần tử đầu tiên → Option<&str> (có thể không có từ nào).
    // unwrap_or(""): không có thì trả "" (literal "" sống suốt chương trình nên hợp lệ).
    s.split_whitespace().next().unwrap_or("")
}

/// Bài 5: Chuỗi dài hơn.
///
/// Ý chính: hàm nhận HAI tham chiếu và trả về MỘT tham chiếu. Compiler không biết
/// kết quả mượn từ a hay từ b, nên ta ghi `'a` để nói rằng
/// "kết quả chỉ hợp lệ khi CẢ a và b còn sống".
pub fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
    // Đếm theo ký tự (chars().count()), bằng nhau thì trả a.
    if b.chars().count() > a.chars().count() {
        b
    } else {
        a
    }
}

/// Struct chứa tham chiếu cần lifetime: một `Found<'a>` không được sống
/// lâu hơn văn bản mà `line` trỏ tới.
#[derive(Debug, PartialEq)]
pub struct Found<'a> {
    pub line_number: usize,
    pub line: &'a str,
}

/// Bài 6: Tìm dòng đầu tiên chứa từ khoá.
///
/// Ý chính: kết quả mượn từ `text` (có `'a`), KHÔNG mượn từ `keyword`.
/// Vì vậy chỉ `text` mang `'a`; `keyword` dùng xong là thôi.
pub fn find_line<'a>(text: &'a str, keyword: &str) -> Option<Found<'a>> {
    text.lines() // duyệt từng dòng (mỗi dòng là &'a str trỏ vào text)
        .enumerate() // kèm chỉ số: (0, dòng1), (1, dòng2)...
        // find: trả về phần tử ĐẦU TIÊN thoả điều kiện → Option<(usize, &str)>
        // `|(_, line)|` là tách tuple: bỏ qua chỉ số (_), lấy line
        .find(|(_, line)| line.contains(keyword))
        // map: nếu tìm thấy (Some) thì biến đổi thành Found; None thì giữ None
        .map(|(i, line)| Found {
            line_number: i + 1, // enumerate bắt đầu từ 0, còn đề yêu cầu đánh số từ 1
            line,               // viết tắt của `line: line`
        })
}

/// Bài 7: Tính tổng rồi xoá sạch vector.
///
/// Ý chính: `&mut Vec<i32>` (không phải `&mut [i32]`) vì clear() thay đổi ĐỘ DÀI,
/// chỉ Vec làm được; slice có độ dài cố định.
pub fn sum_and_clear(v: &mut Vec<i32>) -> i32 {
    // Phải tính tổng TRƯỚC khi clear. `iter()` mượn đọc; lượt mượn đó
    // kết thúc ngay sau dòng này, nên dòng dưới mượn sửa được.
    let total = v.iter().sum();
    v.clear(); // mượn sửa
    total
}
