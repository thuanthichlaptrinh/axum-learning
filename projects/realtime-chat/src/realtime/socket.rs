//! Vòng đời của một kết nối WebSocket.

use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message as WsMessage, WebSocket, close_code};
use tokio::time::{Instant, MissedTickBehavior, interval, timeout};
use uuid::Uuid;

use super::{ServerEvent, Topic, events::ClientEvent, store::PRESENCE_TTL_SECS};
use crate::{
    AppState,
    auth::UserRef,
    error::{AppError, AppResult},
    services::messages,
};

const PING_EVERY: Duration = Duration::from_secs(PRESENCE_TTL_SECS as u64 / 3);
/// Không thấy gì từ client (kể cả Pong) trong chừng này thì coi như đã mất kết nối.
/// Rút dây mạng không gửi gói "tạm biệt" nào, nên chỉ có cách này để phát hiện.
const DEAD_AFTER: Duration = Duration::from_secs(PRESENCE_TTL_SECS as u64);
const SEND_TIMEOUT: Duration = Duration::from_secs(10);

/// Lý do kết thúc, quyết định gửi gì cho client trước khi đóng
enum End {
    ClientGone,
    LeftRoom,
    ServerShutdown,
}

pub async fn run(mut socket: WebSocket, state: AppState, room_id: i64, user: UserRef) {
    let conn = Uuid::new_v4();
    let room = Topic::Room(room_id);
    // Subscribe trước, báo online sau: để không lỡ tin nào giữa hai bước
    let mut events = state.realtime.subscribe(room);

    let welcome = ServerEvent::Welcome {
        instance: state.settings.instance.clone(),
    };
    if send(&mut socket, &welcome).await.is_err() {
        return;
    }
    check_in(&state, room_id, &user, conn).await;

    let mut ping = interval(PING_EVERY);
    ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
    ping.tick().await; // tick đầu tiên đến ngay lập tức, bỏ qua
    let mut last_seen = Instant::now();

    let end = loop {
        tokio::select! {
            incoming = socket.recv() => {
                let text = match incoming {
                    Some(Ok(WsMessage::Text(text))) => Some(text),
                    Some(Ok(WsMessage::Close(_)) | Err(_)) | None => break End::ClientGone,
                    Some(Ok(_)) => None, // Pong, Ping, Binary: chỉ chứng tỏ client còn sống
                };
                last_seen = Instant::now();
                if let Some(text) = text
                    && let Err(e) = handle(&state, room_id, &user, &text).await
                {
                    // Lỗi của một tin không làm đứt kết nối, chỉ báo lại cho người gửi
                    let detail = e.detail();
                    let error = ServerEvent::Error {
                        code: detail.code.into(),
                        message: detail.message,
                    };
                    if send(&mut socket, &error).await.is_err() {
                        break End::ClientGone;
                    }
                }
            }
            event = events.recv() => {
                let Some(event) = event else { break End::ServerShutdown };
                if matches!(&event, ServerEvent::Left { user: u } if u.id == user.id) {
                    break End::LeftRoom;
                }
                if send(&mut socket, &event).await.is_err() {
                    break End::ClientGone;
                }
            }
            _ = ping.tick() => {
                if last_seen.elapsed() > DEAD_AFTER
                    || send_raw(&mut socket, WsMessage::Ping(Default::default())).await.is_err()
                {
                    break End::ClientGone;
                }
                check_in(&state, room_id, &user, conn).await;
            }
            () = state.lifecycle.shutdown.cancelled() => break End::ServerShutdown,
        }
    };

    let close = match end {
        End::ClientGone => None,
        End::LeftRoom => Some((close_code::NORMAL, "đã rời phòng")),
        // 1001 "going away": client biết nên tự kết nối lại (sang instance khác)
        End::ServerShutdown => Some((close_code::AWAY, "server đang khởi động lại")),
    };
    if let Some((code, reason)) = close {
        let frame = CloseFrame {
            code,
            reason: reason.into(),
        };
        let _ = send_raw(&mut socket, WsMessage::Close(Some(frame))).await;
    }

    match state.realtime.mark_offline(room_id, user.id, conn).await {
        Ok(true) => {
            state
                .realtime
                .publish(room, ServerEvent::Offline { user })
                .await;
        }
        Ok(false) => {} // còn tab khác đang mở
        Err(e) => tracing::warn!(error = %e, "không cập nhật được trạng thái offline"),
    }
}

/// Điểm danh với Redis, báo cho phòng nếu user vừa online
async fn check_in(state: &AppState, room_id: i64, user: &UserRef, conn: Uuid) {
    match state.realtime.mark_online(room_id, user.id, conn).await {
        Ok(true) => {
            let event = ServerEvent::Online { user: user.clone() };
            state.realtime.publish(Topic::Room(room_id), event).await;
        }
        Ok(false) => {}
        Err(e) => tracing::warn!(error = %e, "không cập nhật được trạng thái online"),
    }
}

async fn handle(state: &AppState, room_id: i64, user: &UserRef, text: &str) -> AppResult<()> {
    let event: ClientEvent = serde_json::from_str(text)
        .map_err(|e| AppError::Invalid(format!("tin không đúng định dạng: {e}")))?;
    match event {
        ClientEvent::Message { body } => {
            messages::send(state, room_id, user, &body, None).await?;
        }
        ClientEvent::Typing => messages::typing(state, room_id, user).await,
    }
    Ok(())
}

async fn send(socket: &mut WebSocket, event: &ServerEvent) -> Result<(), ()> {
    let json = serde_json::to_string(event).expect("ServerEvent luôn ra được JSON");
    send_raw(socket, WsMessage::Text(json.into())).await
}

/// Có giới hạn thời gian: client treo máy không được giữ chân task này mãi mãi
async fn send_raw(socket: &mut WebSocket, msg: WsMessage) -> Result<(), ()> {
    match timeout(SEND_TIMEOUT, socket.send(msg)).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(()),
    }
}
