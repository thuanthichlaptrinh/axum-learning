use std::time::Duration;

use anyhow::Context;
use sqlx::{PgPool, Postgres, migrate::MigrateDatabase, postgres::PgPoolOptions};

/// Mỗi service một database riêng, không service nào đọc bảng của service khác.
/// Tự tạo database nếu chưa có cho tiện lúc học. Production thì hạ tầng tạo sẵn.
pub async fn connect(url: &str, max_connections: u32) -> anyhow::Result<PgPool> {
    let exists = async || {
        Postgres::database_exists(url)
            .await
            .context("không kết nối được Postgres, đã `docker compose up -d --wait` chưa?")
    };
    if !exists().await?
        && let Err(e) = Postgres::create_database(url).await
        && !exists().await?
    {
        return Err(e).context("không tạo được database");
    }
    PgPoolOptions::new()
        .max_connections(max_connections)
        // Hết kết nối thì báo lỗi sau 3 giây, thay vì để request xếp hàng tới 30 giây
        .acquire_timeout(Duration::from_secs(3))
        .connect(url)
        .await
        .context("không kết nối được Postgres")
}

pub async fn is_ready(db: &PgPool) -> bool {
    sqlx::query("SELECT 1").execute(db).await.is_ok()
}
