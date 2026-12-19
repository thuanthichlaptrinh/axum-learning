use std::sync::Arc;

use shop_auth::{AppState, app, token::Signer};
use shop_common::{
    config::{or_default, required},
    db, http, shutdown,
    telemetry::Telemetry,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let telemetry = Telemetry::init("auth")?;
    let shutdown = shutdown::on_signal()?;

    let db = db::connect(&required("AUTH_DATABASE_URL")?, 5).await?;
    sqlx::migrate!().run(&db).await?;
    let state = AppState {
        db: db.clone(),
        signer: Arc::new(Signer::from_seed(&required("AUTH_SIGNING_SEED")?)?),
    };

    let ops = http::ops(telemetry.prometheus.clone(), shutdown.clone(), move || {
        let db = db.clone();
        async move { db::is_ready(&db).await }
    });
    tokio::try_join!(
        http::serve(
            or_default("AUTH_PORT", 4001)?,
            http::with_middleware(app(state)),
            shutdown.clone()
        ),
        http::serve(or_default("AUTH_OPS_PORT", 9001)?, ops, shutdown),
    )?;
    telemetry.shutdown().await;
    Ok(())
}
