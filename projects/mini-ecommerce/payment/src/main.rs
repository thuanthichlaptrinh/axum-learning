use std::time::Duration;

use shop_common::{
    config::{or_default, required},
    db, http, shutdown,
    telemetry::Telemetry,
};
use shop_payment::{Chaos, PaymentService, serve};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let telemetry = Telemetry::init("payment")?;
    let shutdown = shutdown::on_signal()?;

    let db = db::connect(&required("PAYMENT_DATABASE_URL")?, 10).await?;
    sqlx::migrate!().run(&db).await?;
    let service = PaymentService {
        db: db.clone(),
        chaos: Chaos {
            fail_percent: or_default("PAYMENT_FAIL_PERCENT", 0)?,
            latency: Duration::from_millis(or_default("PAYMENT_LATENCY_MS", 0)?),
        },
    };

    let ops = http::ops(telemetry.prometheus.clone(), shutdown.clone(), move || {
        let db = db.clone();
        async move { db::is_ready(&db).await }
    });
    let port = or_default("PAYMENT_PORT", 4003)?;
    let listener = TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!("gRPC đang nghe cổng {port}");
    tokio::try_join!(
        serve(listener, service, shutdown.clone()),
        http::serve(or_default("PAYMENT_OPS_PORT", 9003)?, ops, shutdown),
    )?;
    telemetry.shutdown().await;
    Ok(())
}
