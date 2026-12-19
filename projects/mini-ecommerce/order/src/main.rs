use std::sync::Arc;

use shop_common::{
    config::{or_default, required},
    db, http, nats, shutdown,
    telemetry::Telemetry,
};
use shop_order::{
    AppState,
    adapters::{
        auth::TokenVerifier,
        http::app,
        payment_grpc::GrpcPayments,
        worker::{reconcile_orders, relay_outbox},
    },
};

const STREAM: &str = "orders";

/// Nơi DUY NHẤT biết bản thật của từng thành phần là gì ("composition root")
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let telemetry = Telemetry::init("order")?;
    let shutdown = shutdown::on_signal()?;

    let db = db::connect(&required("ORDER_DATABASE_URL")?, 20).await?;
    sqlx::migrate!().run(&db).await?;
    let (js, _) = nats::connect(&required("NATS_URL")?, STREAM).await?;
    let state = AppState {
        db: db.clone(),
        payments: Arc::new(GrpcPayments::new(&required("PAYMENT_URL")?)?),
        tokens: Arc::new(TokenVerifier::new(&required("AUTH_URL")?)?),
    };

    // Payment và NATS chết thì vẫn "ready": đơn được giữ ở pending và outbox, gửi sau.
    // Chỉ có database là không thể thiếu.
    let ops = http::ops(telemetry.prometheus.clone(), shutdown.clone(), {
        let db = db.clone();
        move || {
            let db = db.clone();
            async move { db::is_ready(&db).await }
        }
    });
    // Một phần lỗi (ví dụ cổng đã bị chiếm) thì dừng tất cả. Nhận lệnh tắt thì chờ tất cả dừng êm.
    tokio::try_join!(
        http::serve(
            or_default("ORDER_PORT", 4002)?,
            http::with_middleware(app(state.clone())),
            shutdown.clone()
        ),
        http::serve(or_default("ORDER_OPS_PORT", 9002)?, ops, shutdown.clone()),
        relay_outbox(db, js, STREAM.into(), shutdown.clone()),
        reconcile_orders(state, shutdown),
    )?;
    telemetry.shutdown().await;
    Ok(())
}
