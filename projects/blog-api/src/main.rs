use std::{net::SocketAddr, time::Duration};

use anyhow::Context;
use blog_api::{AppState, app, auth::jwt::JwtKeys, config::Config};
use sqlx::postgres::PgPoolOptions;
use tokio::{net::TcpListener, signal};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Nạp file .env nếu có (tìm từ thư mục hiện tại ngược lên trên).
    // Ở production không có file này, biến môi trường do Docker/Kubernetes cấp.
    dotenvy::dotenv().ok();
    let config = Config::from_env()?;
    init_tracing(config.log_json);

    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        .connect(&config.database_url)
        .await
        .context("không kết nối được Postgres, đã chạy `docker compose up -d --wait` chưa?")?;
    sqlx::migrate!()
        .run(&db)
        .await
        .context("migration thất bại")?;

    let state = AppState {
        db: db.clone(),
        jwt: JwtKeys::new(
            &config.jwt_secret,
            chrono::Duration::minutes(config.jwt_ttl_minutes),
        )?,
    };

    let listener = TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], config.port))).await?;
    tracing::info!("Blog API chạy tại http://localhost:{}", config.port);
    tracing::info!("Swagger UI tại http://localhost:{}/docs", config.port);

    axum::serve(listener, app(state, config.cors_origins))
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    db.close().await;
    Ok(())
}

fn init_tracing(json: bool) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "info,blog_api=debug,tower_http=debug".into());
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    if json {
        builder.json().init(); // cho máy đọc (production)
    } else {
        builder.init(); // cho người đọc (lúc dev)
    }
}

/// Chờ Ctrl+C hoặc SIGTERM (Docker gửi khi dừng container).
/// Server ngừng nhận kết nối mới nhưng xử lý nốt các request đang dở.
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
    tracing::info!("đang tắt server...");
}
