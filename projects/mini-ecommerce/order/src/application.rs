//! Các "use case": ghép quy tắc nghiệp vụ, database và cổng thanh toán lại với nhau.
//!
//! Vấn đề cốt lõi: kho hàng nằm ở database này, tiền nằm ở service khác. Không có transaction nào
//! bao trùm cả hai. Cách giải là một SAGA: chia thành nhiều bước nhỏ, mỗi bước một transaction,
//! và có bước "làm ngược lại" khi thất bại.
//!
//! ```text
//! 1. [transaction] giữ hàng + tạo đơn pending
//! 2. gọi payment ──► duyệt      → [transaction] đơn paid      + ghi sự kiện vào outbox
//!                ──► từ chối    → [transaction] đơn cancelled + TRẢ LẠI HÀNG + outbox
//!                ──► không rõ   → để nguyên pending, worker hỏi lại sau (reconcile)
//! ```

use async_trait::async_trait;
use uuid::Uuid;

use crate::{
    AppState,
    adapters::postgres::{self, Created, Order, PendingCharge},
    domain::Cart,
};

/// PORT: order cần gì ở một cổng thanh toán, nói bằng ngôn ngữ của order.
/// Bản thật gọi gRPC, bản giả trong test trả lời theo ý ta.
#[async_trait]
pub trait PaymentGateway: Send + Sync {
    /// BẮT BUỘC idempotent theo `order_id`: ta sẽ gọi lại nhiều lần cho cùng một đơn.
    async fn charge(
        &self,
        order_id: Uuid,
        amount: i64,
        card_token: &str,
    ) -> Result<ChargeOutcome, OutcomeUnknown>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChargeOutcome {
    Approved,
    Declined { reason: String },
}

/// Không biết tiền đã bị trừ hay chưa. KHÔNG được coi là thất bại:
/// huỷ đơn lúc này có thể khiến khách mất tiền mà không có hàng.
#[derive(Debug, thiserror::Error)]
#[error("chưa rõ kết quả thanh toán: {0}")]
pub struct OutcomeUnknown(pub String);

#[derive(Debug, thiserror::Error)]
pub enum OrderError {
    #[error("Không có sản phẩm {0}")]
    NoSuchProduct(i64),
    #[error("Sản phẩm {0} không đủ hàng")]
    OutOfStock(i64),
    #[error("Idempotency-Key này đã dùng cho một đơn có nội dung khác")]
    KeyReused,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// Gọi lại với cùng `key` (mạng chập chờn, người dùng bấm hai lần) thì nhận lại đúng đơn cũ.
pub async fn place_order(
    state: &AppState,
    user_id: i64,
    key: &str,
    cart: &Cart,
    card_token: &str,
) -> Result<Order, OrderError> {
    let charge = match postgres::create_order(&state.db, user_id, key, cart, card_token).await? {
        Created::Existing(order) => return Ok(order),
        Created::New(charge) => charge,
    };
    let order_id = charge.order_id;
    // Nếu server sập hoặc client ngắt kết nối ngay tại đây thì sao?
    // Đơn đã nằm trong database ở trạng thái pending, reconcile() sẽ làm nốt.
    charge_and_settle(state, charge).await?;
    postgres::find_order(&state.db, user_id, order_id)
        .await?
        .ok_or_else(|| sqlx::Error::RowNotFound.into())
}

async fn charge_and_settle(state: &AppState, charge: PendingCharge) -> Result<(), OrderError> {
    let PendingCharge {
        order_id,
        total,
        card_token,
    } = charge;
    let result = state.payments.charge(order_id, total, &card_token).await;
    let label = match &result {
        Ok(ChargeOutcome::Approved) => "paid",
        Ok(ChargeOutcome::Declined { .. }) => "declined",
        Err(_) => "unknown",
    };
    metrics::counter!("order_charges_total", "result" => label).increment(1);
    match result {
        Ok(outcome) => Ok(postgres::settle(&state.db, order_id, &outcome).await?),
        Err(e) => {
            tracing::warn!(%order_id, "{e}, sẽ hỏi lại sau");
            Ok(())
        }
    }
}

/// Làm nốt các đơn bị bỏ dở. Trả về số đơn đã xử lý. Nhiều instance cùng chạy cũng không giẫm chân nhau.
pub async fn reconcile(state: &AppState) -> Result<usize, OrderError> {
    let charges = postgres::claim_stale_orders(&state.db, 20).await?;
    let count = charges.len();
    for charge in charges {
        charge_and_settle(state, charge).await?;
    }
    Ok(count)
}
