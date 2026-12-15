//! Phần realtime. Đường đi của một tin nhắn khi chạy nhiều instance:
//!
//! ```text
//! An ──ws──► instance 1 ──► Postgres (lưu)
//!                 └──────► Redis PUBLISH
//!                              │ mọi instance đều SUBSCRIBE
//!              ┌───────────────┴───────────────┐
//!        instance 1: Hub                 instance 2: Hub
//!              └─ws─► An                       └─ws─► Bình
//! ```

pub mod events;
pub mod hub;
pub mod socket;
pub mod store;

pub use events::{ServerEvent, Topic};
pub use store::Realtime;
