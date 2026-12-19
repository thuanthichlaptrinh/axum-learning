use std::time::Duration;

use anyhow::Context;
use async_nats::jetstream::{self, stream};

/// Kết nối và tạo stream nếu chưa có. Cả bên gửi lẫn bên nhận đều gọi hàm này,
/// nên service nào khởi động trước cũng được.
///
/// `name` vừa là tên stream vừa là tiền tố của subject. Test truyền tên ngẫu nhiên để khỏi đụng nhau.
pub async fn connect(
    url: &str,
    name: &str,
) -> anyhow::Result<(jetstream::Context, stream::Stream)> {
    let client = async_nats::connect(url)
        .await
        .context("không kết nối được NATS, đã `docker compose up -d --wait` chưa?")?;
    let js = jetstream::new(client);
    let stream = js
        .get_or_create_stream(stream::Config {
            name: name.to_owned(),
            subjects: vec![format!("{name}.*")],
            // Outbox có thể gửi trùng sau khi sập. NATS tự bỏ tin trùng id trong khoảng này.
            duplicate_window: Duration::from_secs(120),
            max_age: Duration::from_secs(7 * 24 * 3600),
            ..Default::default()
        })
        .await
        .context("không tạo được stream")?;
    Ok((js, stream))
}

pub fn is_ready(js: &jetstream::Context) -> bool {
    js.client().connection_state() == async_nats::connection::State::Connected
}
