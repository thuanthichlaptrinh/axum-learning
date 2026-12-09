//! Bài 04: Xử lý lỗi (bài tập kèm lời giải và giải thích)
//!
//! Chạy test: cargo test -p rust-04-error-handling
//! Muốn tự luyện lại: xoá thân một hàm, thay bằng `todo!()` rồi viết lại cho test xanh.
//! Lý thuyết: docs/rust-docs/04-error-handling.md

use std::{collections::HashMap, error::Error, fmt, num::ParseIntError};

/// Bài 1: Đọc tuổi.
///
/// Ý chính: `map_err` đổi loại lỗi, `?` trả lỗi sớm.
pub fn parse_age(input: &str) -> Result<u8, String> {
    let input = input.trim();

    // Vì sao parse sang u32 chứ không phải thẳng u8?
    // u8 chỉ chứa 0..=255. Nếu parse "300" thẳng sang u8 thì sẽ lỗi
    // "không phải số", trong khi thực ra nó là số nhưng quá lớn.
    // Parse sang u32 trước để phân biệt được hai loại lỗi.
    let n: u32 = input
        .parse() // Result<u32, ParseIntError>
        // map_err: Ok giữ nguyên, Err thì đổi lỗi ParseIntError thành String của mình
        .map_err(|_| format!("không phải số: {input}"))?; // `?`: lỗi thì return Err ngay

    if n > 150 {
        return Err(format!("tuổi không hợp lệ: {n}")); // return sớm
    }

    // `as u8`: ép kiểu. An toàn vì đã kiểm tra n <= 150 < 255.
    Ok(n as u8)
}

/// Bài 2: Tổng chuỗi CSV.
///
/// Ý chính: `?` bên trong vòng lặp. Gặp phần tử lỗi đầu tiên là dừng ngay
/// và trả lỗi đó cho nơi gọi.
pub fn sum_csv(input: &str) -> Result<i32, ParseIntError> {
    // "".split(',') trả về [""] (một phần tử rỗng), parse "" sẽ lỗi.
    // Đề yêu cầu chuỗi rỗng ra Ok(0) nên phải xử lý riêng trường hợp này.
    if input.trim().is_empty() {
        return Ok(0);
    }

    let mut total = 0;
    for part in input.split(',') {
        // part.trim(): bỏ khoảng trắng như trong " 2"
        // parse::<i32>(): "turbofish" ::<i32> để chỉ rõ kiểu cần parse
        // `?`: Ok(n) thì lấy n; Err(e) thì return Err(e) ngay khỏi hàm
        total += part.trim().parse::<i32>()?;
    }
    Ok(total)

    // Cách viết bằng iterator (nâng cao): collect được thành Result luôn
    // input.split(',').map(|p| p.trim().parse::<i32>()).sum()
}

/// Bài 3: Option → Result.
pub fn first_even(v: &[i32]) -> Result<i32, String> {
    v.iter() // duyệt &i32
        .copied() // &i32 → i32 (i32 là Copy nên sao chép được)
        .find(|n| n % 2 == 0) // Option<i32>: số chẵn đầu tiên
        // ok_or_else: None thì thành Err(...), Some(x) thì thành Ok(x).
        // Dùng _else (closure) để chỉ tạo String khi THẬT SỰ cần.
        // `ok_or("...".to_string())` cũng đúng, nhưng luôn tạo String kể cả khi không cần.
        .ok_or_else(|| "không có số chẵn".to_string())
}

#[derive(Debug, PartialEq)]
pub enum ConfigError {
    Missing(String),
    Invalid { key: String, value: String },
}

/// Bài 4: Display: chuỗi hiển thị cho người đọc. Có Display thì tự có `.to_string()`.
impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // write!(f, ...) giống format! nhưng ghi vào Formatter `f`.
        // Nó trả về fmt::Result, đúng kiểu hàm cần trả.
        match self {
            ConfigError::Missing(key) => write!(f, "thiếu biến {key}"),
            ConfigError::Invalid { key, value } => {
                write!(f, "giá trị không hợp lệ cho {key}: {value}")
            }
        }
    }
}

/// Error là trait đánh dấu "đây là một kiểu lỗi". Yêu cầu sẵn có Debug + Display.
/// Không cần viết method nào vì tất cả đều có mặc định.
/// Nhờ trait này mà ConfigError đi vào được `Box<dyn Error>` ở bài 6.
impl Error for ConfigError {}

/// Bài 5: Đọc PORT với lỗi có phân loại.
pub fn get_port(vars: &HashMap<String, String>) -> Result<u16, ConfigError> {
    // vars.get("PORT") → Option<&String>
    // ok_or_else(...)  → Result<&String, ConfigError>
    // ?                → lấy &String ra, hoặc return lỗi Missing
    let value = vars
        .get("PORT")
        .ok_or_else(|| ConfigError::Missing("PORT".into()))?;

    // parse() → Result<u16, ParseIntError>. "99999" > 65535 nên cũng lỗi.
    // map_err đổi ParseIntError thành ConfigError::Invalid.
    // Không có `?` vì đây là dòng cuối: trả nguyên Result ra luôn.
    value.parse().map_err(|_| ConfigError::Invalid {
        key: "PORT".into(),
        value: value.clone(), // clone vì value chỉ là &String (đang mượn từ map)
    })
}

/// Bài 6: `Box<dyn Error>` nhận mọi loại lỗi.
///
/// Ý chính: `?` tự đổi bất kỳ lỗi nào implement Error thành `Box<dyn Error>`
/// (nhờ From có sẵn trong thư viện chuẩn).
pub fn server_addr(vars: &HashMap<String, String>) -> Result<String, Box<dyn Error>> {
    let host = vars
        .get("HOST")
        .ok_or_else(|| ConfigError::Missing("HOST".into()))?; // ConfigError → Box<dyn Error>
    let port = get_port(vars)?; // lỗi từ get_port cũng tự đổi
    Ok(format!("{host}:{port}"))
}
