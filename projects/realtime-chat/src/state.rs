use std::{path::PathBuf, sync::Arc};

use axum::extract::FromRef;
use sqlx::PgPool;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use crate::{auth::JwtKeys, metrics::Metrics, realtime::Realtime};

#[derive(Clone, FromRef)]
pub struct AppState {
    pub db: PgPool,
    pub jwt: JwtKeys,
    pub realtime: Realtime,
    pub metrics: Metrics,
    pub lifecycle: Lifecycle,
    pub settings: Arc<Settings>,
}

pub struct Settings {
    pub upload_dir: PathBuf,
    pub instance: String,
}

/// Dùng để tắt server êm: Axum không tự chờ các WebSocket đang mở,
/// nên ta tự đếm chúng bằng `sockets` và báo chúng dừng bằng `shutdown`.
#[derive(Clone, Default)]
pub struct Lifecycle {
    pub shutdown: CancellationToken,
    pub sockets: TaskTracker,
}
