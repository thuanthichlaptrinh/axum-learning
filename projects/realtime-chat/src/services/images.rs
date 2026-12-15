use anyhow::Context;
use uuid::Uuid;

use crate::{
    AppState,
    auth::UserRef,
    error::{AppError, AppResult},
    realtime::events::Message,
    services::messages,
};

/// Lưu ảnh rồi gửi thành một tin nhắn.
/// Tên file do server đặt, không bao giờ dùng tên client gửi lên.
pub async fn send(
    state: &AppState,
    room_id: i64,
    user: &UserRef,
    bytes: &[u8],
) -> AppResult<Message> {
    let ext = image_extension(bytes).ok_or(AppError::UnsupportedImage)?;
    let name = format!("{}.{ext}", Uuid::new_v4());
    let path = state.settings.upload_dir.join(&name);
    tokio::fs::write(&path, bytes)
        .await
        .context("không ghi được file ảnh")?;

    let url = format!("/uploads/{name}");
    let result = messages::send(state, room_id, user, "", Some(&url)).await;
    if result.is_err() {
        // Gửi quá nhanh, vừa rời phòng... → đừng để lại file rác chiếm ổ đĩa
        let _ = tokio::fs::remove_file(&path).await;
    }
    result
}

/// Nhìn vào nội dung (magic bytes), không tin Content-Type hay đuôi file do client khai báo
fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some("png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("webp"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_images_by_content() {
        assert_eq!(image_extension(b"\x89PNG\r\n\x1a\n..."), Some("png"));
        assert_eq!(
            image_extension(b"RIFF\x01\x02\x03\x04WEBPVP8 "),
            Some("webp")
        );
        assert_eq!(image_extension(b"<script>alert(1)</script>"), None);
        assert_eq!(image_extension(b""), None);
    }
}
