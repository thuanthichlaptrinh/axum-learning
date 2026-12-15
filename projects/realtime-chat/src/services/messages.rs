use std::collections::BTreeSet;

use crate::{
    AppState,
    auth::UserRef,
    error::{AppError, AppResult},
    realtime::{ServerEvent, Topic, events::Message},
    repositories::{messages, rooms},
    services::rooms::ensure_member,
};

const MAX_BODY_CHARS: usize = 2_000;
const SEND_MAX: u32 = 10;
const SEND_WINDOW_SECS: u64 = 5;
const MAX_PAGE: i64 = 100;

/// Lưu vào Postgres TRƯỚC, phát đi SAU: tin đã hiện trên màn hình thì chắc chắn đã được lưu.
pub async fn send(
    state: &AppState,
    room_id: i64,
    user: &UserRef,
    body: &str,
    image_url: Option<&str>,
) -> AppResult<Message> {
    let body = body.trim();
    if body.is_empty() && image_url.is_none() {
        return Err(AppError::Invalid("Tin nhắn không được để trống".into()));
    }
    if body.chars().count() > MAX_BODY_CHARS {
        return Err(AppError::Invalid(format!(
            "Tin nhắn tối đa {MAX_BODY_CHARS} ký tự"
        )));
    }
    let allowed = state
        .realtime
        .allow(&format!("send:{}", user.id), SEND_MAX, SEND_WINDOW_SECS)
        .await;
    if !allowed {
        return Err(AppError::TooManyRequests);
    }

    let message = messages::insert(&state.db, room_id, user, body, image_url)
        .await?
        .ok_or(AppError::NotAMember)?;
    state
        .realtime
        .publish(Topic::Room(room_id), ServerEvent::Message(message.clone()))
        .await;
    notify_mentioned(state, &message).await;
    Ok(message)
}

/// Lỗi ở bước thông báo không được làm hỏng việc gửi tin (tin đã gửi xong rồi)
async fn notify_mentioned(state: &AppState, message: &Message) {
    let names = mentions(&message.body);
    if names.is_empty() {
        return;
    }
    match rooms::members_named(&state.db, message.room_id, &names).await {
        Ok(users) => {
            for user in users.iter().filter(|u| u.id != message.user.id) {
                let event = ServerEvent::Mention {
                    message: message.clone(),
                };
                state.realtime.publish(Topic::User(user.id), event).await;
            }
        }
        Err(e) => tracing::warn!(error = %e, "không gửi được thông báo nhắc tên"),
    }
}

/// "chào @an và @binh!" → ["an", "binh"]
fn mentions(body: &str) -> Vec<String> {
    body.split('@')
        .skip(1) // phần trước dấu @ đầu tiên
        .map(|rest| {
            rest.chars()
                .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_')
                .collect::<String>()
        })
        .filter(|name| !name.is_empty())
        .collect::<BTreeSet<_>>() // bỏ trùng
        .into_iter()
        .collect()
}

/// Không lưu, không báo lỗi. Gửi quá dày thì lặng lẽ bỏ qua.
pub async fn typing(state: &AppState, room_id: i64, user: &UserRef) {
    let key = format!("typing:{room_id}:{}", user.id);
    if state.realtime.allow(&key, 1, 2).await {
        let event = ServerEvent::Typing { user: user.clone() };
        state.realtime.publish(Topic::Room(room_id), event).await;
    }
}

/// Tin mới nhất đứng đầu. Lấy trang kế: truyền id của tin cuối cùng vào `before`.
pub async fn history(
    state: &AppState,
    room_id: i64,
    user: &UserRef,
    before: Option<i64>,
    limit: i64,
) -> AppResult<Vec<Message>> {
    ensure_member(state, room_id, user).await?;
    Ok(messages::before(&state.db, room_id, before, limit.clamp(1, MAX_PAGE)).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_unique_mentions() {
        assert_eq!(mentions("chào @an, @binh_2! @an ơi"), ["an", "binh_2"]);
        assert!(mentions("không nhắc ai @ cả").is_empty());
    }
}
