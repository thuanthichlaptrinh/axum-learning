//! ADAPTER: hiện thực PaymentGateway bằng gRPC, bọc trong timeout + circuit breaker + retry.

use std::time::Duration;

use async_trait::async_trait;
use shop_common::{
    resilience::{Breaker, CallError, Retry},
    telemetry,
};
use shop_contracts::payment::{
    ChargeRequest, ChargeResponse, charge_response::Status as ChargeStatus,
    payments_client::PaymentsClient,
};
use tonic::{
    Code, Request, Status,
    metadata::{MetadataKey, MetadataMap},
    transport::{Channel, Endpoint},
};
use uuid::Uuid;

use crate::application::{ChargeOutcome, OutcomeUnknown, PaymentGateway};

/// Cho MỖI lần thử. Tổng cộng tối đa khoảng 3 lần x 1 giây, ngắn hơn timeout của request HTTP
/// và ngắn hơn lần hẹn đầu tiên (5 giây) của reconcile.
const ATTEMPT_TIMEOUT: Duration = Duration::from_secs(1);

pub struct GrpcPayments {
    client: PaymentsClient<Channel>,
    breaker: Breaker,
    retry: Retry,
}

impl GrpcPayments {
    pub fn new(url: &str) -> anyhow::Result<Self> {
        let channel = Endpoint::from_shared(url.to_owned())?
            .connect_timeout(Duration::from_millis(500))
            // Phát hiện kết nối "chết lặng" (máy bên kia mất điện, không kịp báo)
            .http2_keep_alive_interval(Duration::from_secs(10))
            .keep_alive_timeout(Duration::from_secs(3))
            .connect_lazy();
        Ok(Self {
            client: PaymentsClient::new(channel),
            breaker: Breaker::new("payment", 10, Duration::from_secs(5)),
            retry: Retry {
                max_attempts: 3,
                base: Duration::from_millis(50),
                cap: Duration::from_millis(500),
            },
        })
    }
}

/// Charge là idempotent nên mặc định là cứ thử lại, trừ các lỗi do chính request của ta sai.
fn is_transient(status: &Status) -> bool {
    !matches!(
        status.code(),
        Code::InvalidArgument
            | Code::FailedPrecondition
            | Code::Unimplemented
            | Code::Unauthenticated
            | Code::PermissionDenied
    )
}

#[async_trait]
impl PaymentGateway for GrpcPayments {
    #[tracing::instrument(skip(self, card_token), fields(otel.kind = "client"))]
    async fn charge(
        &self,
        order_id: Uuid,
        amount: i64,
        card_token: &str,
    ) -> Result<ChargeOutcome, OutcomeUnknown> {
        let result = self
            .retry
            .run(is_transient, || {
                let mut request = Request::new(ChargeRequest {
                    order_id: order_id.to_string(),
                    amount,
                    card_token: card_token.to_owned(),
                });
                request.set_timeout(ATTEMPT_TIMEOUT);
                inject_trace(request.metadata_mut());
                let mut client = self.client.clone();
                self.breaker.call(is_transient, async move {
                    client
                        .charge(request)
                        .await
                        .map(tonic::Response::into_inner)
                })
            })
            .await;

        match result {
            Ok(response) => outcome(response),
            Err(CallError::CircuitOpen) => Err(OutcomeUnknown("cầu dao đang ngắt".into())),
            Err(CallError::Failed(status)) => {
                if !is_transient(&status) {
                    // Không tự khỏi được: đây là bug, cần người xem
                    tracing::error!(%order_id, error = %status, "payment từ chối request của ta");
                }
                Err(OutcomeUnknown(status.to_string()))
            }
        }
    }
}

fn outcome(response: ChargeResponse) -> Result<ChargeOutcome, OutcomeUnknown> {
    match response.status() {
        ChargeStatus::Approved => Ok(ChargeOutcome::Approved),
        ChargeStatus::Declined => Ok(ChargeOutcome::Declined {
            reason: response.decline_reason,
        }),
        // Bên kia có thể là bản mới hơn, biết những trạng thái mà ta chưa biết
        ChargeStatus::Unspecified => Err(OutcomeUnknown("trạng thái lạ từ payment".into())),
    }
}

fn inject_trace(metadata: &mut MetadataMap) {
    for (key, value) in telemetry::inject() {
        if let (Ok(key), Ok(value)) = (MetadataKey::from_bytes(key.as_bytes()), value.parse()) {
            metadata.insert(key, value);
        }
    }
}
