//! Hai endpoint giữ kết nối lâu dài: WebSocket và SSE.
//! Cả hai KHÔNG được đặt dưới TimeoutLayer.

use std::convert::Infallible;

use axum::{
    Router,
    extract::{State, ws::WebSocketUpgrade},
    response::{
        Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{any, get},
};
use futures_util::{Stream, StreamExt, stream};
use serde::Deserialize;
use utoipa::IntoParams;

use crate::{
    AppState,
    auth::UserRef,
    error::{AppError, AppResult, ErrorBody},
    extract::{AppPath, AppQuery},
    realtime::{Topic, socket},
    services,
};

const MAX_WS_MESSAGE: usize = 16 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/rooms/{id}/ws", any(room_socket))
        .route("/notifications", get(notifications))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TicketQuery {
    /// Lấy từ POST /tickets
    pub ticket: String,
}

async fn redeem(state: &AppState, query: &TicketQuery) -> AppResult<UserRef> {
    state
        .realtime
        .redeem_ticket(&query.ticket)
        .await?
        .ok_or(AppError::Unauthorized)
}

/// WebSocket của một phòng. Mọi kiểm tra nằm TRƯỚC on_upgrade, để lỗi còn trả về
/// được bằng status HTTP bình thường.
pub async fn room_socket(
    State(state): State<AppState>,
    AppPath(room_id): AppPath<i64>,
    AppQuery(query): AppQuery<TicketQuery>,
    ws: WebSocketUpgrade,
) -> AppResult<Response> {
    let user = redeem(&state, &query).await?;
    services::rooms::ensure_member(&state, room_id, &user).await?;

    // Token giữ chỗ trong TaskTracker: server chờ socket này đóng xong mới tắt hẳn
    let guard = state.lifecycle.sockets.token();
    Ok(ws
        .max_message_size(MAX_WS_MESSAGE)
        .on_upgrade(async move |socket| {
            socket::run(socket, state, room_id, user).await;
            drop(guard);
        }))
}

/// Thông báo khi có người nhắc tên bạn, ở bất kỳ phòng nào (Server-Sent Events)
#[utoipa::path(get, path = "/notifications", tag = "realtime", params(TicketQuery), responses(
    (status = 200, description = "Luồng sự kiện `mention`", content_type = "text/event-stream"),
    (status = 401, body = ErrorBody),
))]
pub async fn notifications(
    State(state): State<AppState>,
    AppQuery(query): AppQuery<TicketQuery>,
) -> AppResult<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    let user = redeem(&state, &query).await?;
    let subscription = state.realtime.subscribe(Topic::User(user.id));

    // unfold: biến "gọi recv() lặp đi lặp lại" thành một Stream
    let events = stream::unfold(subscription, async |mut sub| {
        let event = sub.recv().await?;
        Some((event, sub))
    })
    .filter_map(async |event| {
        let json = serde_json::to_value(&event).ok()?;
        let name = json["type"].as_str()?.to_owned();
        Some(Ok(Event::default().event(name).data(json.to_string())))
    })
    // Không có dòng này thì response SSE không bao giờ kết thúc và server không tắt được
    .take_until(state.lifecycle.shutdown.cancelled_owned());

    Ok(Sse::new(events).keep_alive(KeepAlive::default()))
}
