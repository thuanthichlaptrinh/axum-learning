//! Phần HẠ TẦNG dùng chung: log, metric, trace, kết nối, retry.
//!
//! Quy tắc: không để nghiệp vụ (đơn hàng, thanh toán...) ở đây. Nếu có, sửa một quy tắc của order
//! sẽ buộc phải build lại và deploy lại mọi service, và ta mất luôn lợi ích của việc tách service.

pub mod config;
pub mod db;
pub mod error;
pub mod http;
pub mod nats;
pub mod resilience;
pub mod shutdown;
pub mod telemetry;
