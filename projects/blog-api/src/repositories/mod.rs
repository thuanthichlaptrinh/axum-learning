//! Tầng truy cập dữ liệu: nơi DUY NHẤT chứa SQL.
//! Không biết gì về HTTP hay quy tắc nghiệp vụ, chỉ trả `sqlx::Result`.

pub mod comments;
pub mod posts;
pub mod users;
