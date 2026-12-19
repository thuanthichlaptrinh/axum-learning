//! Hai cách làm cùng một việc, để đo bằng criterion (xem benches/slug.rs).

/// "Học Rust  cùng Axum!" → "học-rust-cùng-axum". Cách dễ nghĩ ra nhất: cấp phát rất nhiều String.
pub fn slug_naive(title: &str) -> String {
    title
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| word.to_string()) // mỗi từ một lần xin bộ nhớ
        .collect::<Vec<String>>()
        .join("-")
}

/// Duyệt một lượt, chỉ xin bộ nhớ một lần.
pub fn slug_single_pass(title: &str) -> String {
    let mut slug = String::with_capacity(title.len());
    let mut pending_dash = false;
    for c in title.chars() {
        if c.is_alphanumeric() {
            if pending_dash && !slug.is_empty() {
                slug.push('-');
            }
            pending_dash = false;
            slug.extend(c.to_lowercase());
        } else {
            pending_dash = true;
        }
    }
    slug
}

/// Giả lập việc tốn CPU (nén ảnh, hash mật khẩu...): chiếm CPU thật, không phải sleep
pub fn heavy_cpu_work(rounds: u64) -> u64 {
    (0..rounds).fold(0xcbf2_9ce4_8422_2325, |hash, i| {
        std::hint::black_box((hash ^ i).wrapping_mul(0x0100_0000_01b3))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Tối ưu mà đổi kết quả thì vô nghĩa: bản nhanh phải giống hệt bản dễ hiểu
    #[test]
    fn both_versions_agree() {
        for title in [
            "Học Rust  cùng Axum!",
            "",
            "--a--b--",
            "ĐÃ XONG",
            "một",
            "😀 ok 😀",
        ] {
            assert_eq!(slug_naive(title), slug_single_pass(title), "{title:?}");
        }
    }
}
