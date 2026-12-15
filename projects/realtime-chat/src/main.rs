use std::{net::SocketAddr, sync::Arc, time::Duration};

use anyhow::Context;
use realtime_chat::{
    AppState, Lifecycle, Settings, app, auth::JwtKeys, config::Config, metrics::Metrics,
    realtime::Realtime,
};
use sqlx::{Postgres, migrate::MigrateDatabase, postgres::PgPoolOptions};
use tokio::{net::TcpListener, signal, time::timeout};
use tracing_subscriber::EnvFilter;

const DRAIN_TIMEOUT: Duration = Duration::from_secs(10);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let config = Config::from_env()?;
    init_tracing(config.log_json);

    ensure_database(&config.database_url).await?;
    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        .connect(&config.database_url)
        .await
        .context("không kết nối được Postgres")?;
    sqlx::migrate!()
        .run(&db)
        .await
        .context("migration thất bại")?;
    tokio::fs::create_dir_all(&config.upload_dir)
        .await
        .with_context(|| format!("không tạo được {}", config.upload_dir.display()))?;

    let lifecycle = Lifecycle::default();
    let state = AppState {
        db: db.clone(),
        jwt: JwtKeys::new(&config.jwt_secret)?,
        realtime: Realtime::connect(&config.redis_url, "chat").await?,
        metrics: Metrics::default(),
        lifecycle: lifecycle.clone(),
        settings: Arc::new(Settings {
            upload_dir: config.upload_dir,
            instance: config.instance.clone(),
        }),
    };

    let listener = TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], config.port))).await?;
    tracing::info!(
        "Realtime Chat ({}) chạy tại http://localhost:{}",
        config.instance,
        config.port
    );

    let shutdown = lifecycle.shutdown.clone();
    let server = axum::serve(listener, app(state)).with_graceful_shutdown(async move {
        shutdown_signal().await;
        tracing::info!("đang tắt: ngừng nhận kết nối mới, báo cho các WebSocket");
        shutdown.cancel(); // mọi socket gửi Close(1001), mọi luồng SSE kết thúc
    });

    // Server kết thúc khi mọi request HTTP xong. WebSocket đã tách khỏi HTTP nên chờ riêng.
    server.await?;
    lifecycle.sockets.close();
    if timeout(DRAIN_TIMEOUT, lifecycle.sockets.wait())
        .await
        .is_err()
    {
        tracing::warn!(
            "còn {} WebSocket chưa đóng xong, bỏ qua",
            lifecycle.sockets.len()
        );
    }
    db.close().await;
    tracing::info!("đã tắt");
    Ok(())
}

/// Tự tạo database `chat` nếu chưa có, để không phải xoá volume Postgres đang dùng.
/// Ở production, database thường do hạ tầng tạo sẵn và app không có quyền này.
async fn ensure_database(url: &str) -> anyhow::Result<()> {
    let exists = async || {
        Postgres::database_exists(url)
            .await
            .context("không kết nối được Postgres, đã `docker compose up -d --wait` chưa?")
    };
    if !exists().await?
        && let Err(e) = Postgres::create_database(url).await
        && !exists().await?
    {
        // Nếu giờ đã có thì là instance khác vừa tạo cùng lúc, không phải lỗi
        return Err(e).context("không tạo được database");
    }
    Ok(())
}

fn init_tracing(json: bool) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "info,realtime_chat=debug,tower_http=debug".into());
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    if json {
        builder.json().init();
    } else {
        builder.init();
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c().await.expect("không cài được Ctrl+C");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("không cài được SIGTERM")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
}
