//! Sự kiện do service order phát ra. Tên ở thì quá khứ: việc ĐÃ xảy ra, không ai từ chối được nữa.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrderEvent {
    /// Không đổi khi gửi lại, để bên nhận nhận ra tin trùng
    pub id: Uuid,
    pub order_id: Uuid,
    pub user_id: i64,
    pub occurred_at: DateTime<Utc>,
    #[serde(flatten)]
    pub kind: OrderEventKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OrderEventKind {
    Paid { total: i64 },
    Cancelled { reason: String },
}

impl OrderEventKind {
    /// Phần đuôi của subject trong NATS: `orders.paid`, `orders.cancelled`
    pub fn name(&self) -> &'static str {
        match self {
            Self::Paid { .. } => "paid",
            Self::Cancelled { .. } => "cancelled",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Test này đỏ nghĩa là bạn vừa đổi định dạng tin, và service bản cũ sẽ không đọc được.
    #[test]
    fn json_format_is_stable() {
        let json = json!({
            "id": "00000000-0000-0000-0000-000000000001",
            "order_id": "00000000-0000-0000-0000-000000000002",
            "user_id": 7,
            "occurred_at": "2026-01-02T03:04:05Z",
            "type": "paid",
            "total": 99000,
        });
        let event: OrderEvent = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(event.kind, OrderEventKind::Paid { total: 99000 });
        assert_eq!(serde_json::to_value(&event).unwrap(), json);
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let json = r#"{"id":"00000000-0000-0000-0000-000000000001",
            "order_id":"00000000-0000-0000-0000-000000000002","user_id":7,
            "occurred_at":"2026-01-02T03:04:05Z","type":"cancelled","reason":"hết tiền",
            "field_cua_ban_moi":true}"#;
        assert!(serde_json::from_str::<OrderEvent>(json).is_ok());
    }
}
