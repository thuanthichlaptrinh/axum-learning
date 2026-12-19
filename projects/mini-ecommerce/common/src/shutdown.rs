use tokio::signal::unix::{SignalKind, signal};
use tokio_util::sync::CancellationToken;

/// Token bị huỷ khi nhận Ctrl+C hoặc SIGTERM (Docker và Kubernetes gửi cái này).
/// Phát cho mọi server và worker trong chương trình, để tất cả cùng dừng.
pub fn on_signal() -> anyhow::Result<CancellationToken> {
    let token = CancellationToken::new();
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    tokio::spawn({
        let token = token.clone();
        async move {
            tokio::select! {
                _ = interrupt.recv() => {}
                _ = terminate.recv() => {}
            }
            tracing::info!("nhận tín hiệu tắt");
            token.cancel();
        }
    });
    Ok(token)
}
