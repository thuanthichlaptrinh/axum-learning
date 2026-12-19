//! Service payment: giả lập cổng thanh toán, chỉ nói chuyện bằng gRPC.

use std::time::Duration;

use shop_common::telemetry;
use shop_contracts::payment::{
    ChargeRequest, ChargeResponse,
    charge_response::Status as ChargeStatus,
    payments_server::{Payments, PaymentsServer},
};
use sqlx::PgPool;
use tokio::{net::TcpListener, time::sleep};
use tokio_stream::wrappers::TcpListenerStream;
use tokio_util::sync::CancellationToken;
use tonic::{Request, Response, Status, transport::Server};
use tower_http::trace::TraceLayer;
use uuid::Uuid;

/// Cố tình gây lỗi, để xem order xoay xở thế nào
#[derive(Clone, Copy, Default)]
pub struct Chaos {
    /// 0 đến 100: bao nhiêu phần trăm lời gọi bị lỗi
    pub fail_percent: u8,
    pub latency: Duration,
}

pub struct PaymentService {
    pub db: PgPool,
    pub chaos: Chaos,
}

impl PaymentService {
    fn maybe_fail(&self) -> Result<(), Status> {
        // Gọi ở 2 chỗ nên mỗi chỗ chịu một nửa tỉ lệ
        if fastrand::u8(0..200) < self.chaos.fail_percent {
            return Err(Status::unavailable("cổng thanh toán đang bận (giả lập)"));
        }
        Ok(())
    }
}

#[tonic::async_trait]
impl Payments for PaymentService {
    async fn charge(
        &self,
        request: Request<ChargeRequest>,
    ) -> Result<Response<ChargeResponse>, Status> {
        let request = request.into_inner();
        let order_id: Uuid = request
            .order_id
            .parse()
            .map_err(|_| Status::invalid_argument("order_id phải là UUID"))?;
        if request.amount <= 0 {
            return Err(Status::invalid_argument("amount phải lớn hơn 0"));
        }

        sleep(self.chaos.latency).await;
        self.maybe_fail()?; // lỗi TRƯỚC khi trừ tiền

        let decision = match request.card_token.as_str() {
            "tok_ok" => None,
            "tok_declined" => Some("Thẻ không đủ tiền"),
            _ => Some("Thẻ không hợp lệ"),
        };
        // Gọi lần đầu: ghi quyết định. Gọi lại: không ghi gì, đọc lại quyết định cũ.
        let inserted = sqlx::query(
            "INSERT INTO payments (order_id, amount, decline_reason) VALUES ($1, $2, $3)
             ON CONFLICT (order_id) DO NOTHING",
        )
        .bind(order_id)
        .bind(request.amount)
        .bind(decision)
        .execute(&self.db)
        .await
        .map_err(internal)?
        .rows_affected();
        let (amount, decline_reason): (i64, Option<String>) =
            sqlx::query_as("SELECT amount, decline_reason FROM payments WHERE order_id = $1")
                .bind(order_id)
                .fetch_one(&self.db)
                .await
                .map_err(internal)?;
        if amount != request.amount {
            return Err(Status::failed_precondition(
                "đơn này đã được tính tiền với số tiền khác",
            ));
        }

        let result = match (&decline_reason, inserted) {
            (_, 0) => "replayed", // gọi lại, KHÔNG trừ tiền thêm
            (None, _) => "approved",
            (Some(_), _) => "declined",
        };
        metrics::counter!("payments_total", "result" => result).increment(1);
        tracing::info!(%order_id, amount, result, "xử lý thanh toán");

        // Lỗi SAU khi đã trừ tiền: tiền mất rồi mà bên gọi tưởng thất bại.
        // Đây chính là lý do Charge phải idempotent.
        self.maybe_fail()?;

        Ok(Response::new(ChargeResponse {
            status: match decline_reason {
                None => ChargeStatus::Approved,
                Some(_) => ChargeStatus::Declined,
            }
            .into(),
            decline_reason: decline_reason.unwrap_or_default(),
        }))
    }
}

fn internal(e: sqlx::Error) -> Status {
    tracing::error!(error = %e, "lỗi database");
    Status::internal("lỗi hệ thống")
}

pub async fn serve(
    listener: TcpListener,
    service: PaymentService,
    shutdown: CancellationToken,
) -> anyhow::Result<()> {
    Server::builder()
        .layer(TraceLayer::new_for_grpc().make_span_with(telemetry::request_span))
        .add_service(PaymentsServer::new(service))
        .serve_with_incoming_shutdown(TcpListenerStream::new(listener), shutdown.cancelled_owned())
        .await?;
    Ok(())
}
