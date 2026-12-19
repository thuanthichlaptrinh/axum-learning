use shop_common::{
    config::{or_default, required},
    db, http, nats, shutdown,
    telemetry::Telemetry,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let telemetry = Telemetry::init("notification")?;
    let shutdown = shutdown::on_signal()?;

    let db = db::connect(&required("NOTIFICATION_DATABASE_URL")?, 5).await?;
    sqlx::migrate!().run(&db).await?;
    let (js, stream) = nats::connect(&required("NATS_URL")?, "orders").await?;

    let ops = http::ops(telemetry.prometheus.clone(), shutdown.clone(), {
        let db = db.clone();
        move || {
            let (db, js) = (db.clone(), js.clone());
            async move { nats::is_ready(&js) && db::is_ready(&db).await }
        }
    });
    tokio::try_join!(
        shop_notification::run(db, stream, shutdown.clone()),
        http::serve(or_default("NOTIFICATION_OPS_PORT", 9004)?, ops, shutdown),
    )?;
    telemetry.shutdown().await;
    Ok(())
}
