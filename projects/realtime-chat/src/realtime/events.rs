//! Các loại tin đi qua WebSocket, SSE và Redis.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::auth::UserRef;

/// Client → server. `tag = "type"` cho ra JSON dạng `{ "type": "message", "body": "..." }`
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientEvent {
    Message { body: String },
    Typing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Message {
    pub id: i64,
    pub room_id: i64,
    pub user: UserRef,
    pub body: String,
    pub image_url: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Server → client
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerEvent {
    /// Tin đầu tiên sau khi kết nối, cho biết đang nối vào instance nào
    Welcome {
        instance: String,
    },
    Message(Message),
    Typing {
        user: UserRef,
    },
    /// Vừa online / offline trong phòng
    Online {
        user: UserRef,
    },
    Offline {
        user: UserRef,
    },
    /// User rời hẳn phòng. Socket của người đó sẽ bị đóng.
    Left {
        user: UserRef,
    },
    /// Ai đó nhắc tới bạn (gửi qua SSE /notifications)
    Mention {
        message: Message,
    },
    /// Có thể đã lỡ tin, client hãy tải lại lịch sử
    Resync,
    Error {
        code: String,
        message: String,
    },
}

/// Địa chỉ nhận: cả phòng, hoặc riêng một người
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    Room(i64),
    User(i64),
}

/// "Phong bì" gửi qua Redis giữa các instance
#[derive(Debug, Serialize, Deserialize)]
pub struct Envelope {
    pub topic: Topic,
    pub event: ServerEvent,
}
