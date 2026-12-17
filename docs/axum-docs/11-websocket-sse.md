# 11. WebSocket và Server-Sent Events

> **Code chạy được của bài này:** [lessons/11-websocket-sse](../../lessons/11-websocket-sse/src/main.rs), chạy bằng `cargo run -p lesson-11-websocket-sse`. Bản đầy đủ (auth, lịch sử, nhiều server): [projects/realtime-chat](../../projects/realtime-chat/README.md).

| | WebSocket | SSE |
| --- | --- | --- |
| Chiều dữ liệu | Hai chiều | Server → client |
| Giao thức | Nâng cấp từ HTTP | HTTP thường |
| Tự kết nối lại | Phải tự viết | Trình duyệt tự làm |
| Dùng cho | Chat, game, cộng tác realtime | Thông báo, tiến độ, feed, stream kết quả AI |

## WebSocket

```toml
axum = { version = "0.8", features = ["ws"] }
futures-util = "0.3"
```

### Echo server

```rust
use axum::{
    extract::ws::{Message, WebSocket, WebSocketUpgrade},
    response::Response,
    routing::any,
    Router,
};

async fn ws_handler(ws: WebSocketUpgrade) -> Response {
    // Handler HTTP chỉ "nâng cấp" kết nối, phần xử lý thật nằm trong callback
    ws.on_upgrade(handle_socket)
}

async fn handle_socket(mut socket: WebSocket) {
    while let Some(Ok(msg)) = socket.recv().await {
        match msg {
            Message::Text(text) => {
                if socket.send(Message::Text(format!("echo: {text}").into())).await.is_err() {
                    break; // client đã ngắt
                }
            }
            Message::Close(_) => break,
            _ => {} // Binary, Ping, Pong
        }
    }
}

let app = Router::new().route("/ws", any(ws_handler));
```

Test nhanh trên console của trình duyệt:

```js
const ws = new WebSocket("ws://localhost:3000/ws");
ws.onmessage = (e) => console.log(e.data);
ws.onopen = () => ws.send("xin chào");
```

> Từ Axum 0.8, `Message::Text` chứa `Utf8Bytes` thay vì `String`. Dùng `.into()` để chuyển từ `String`/`&str`, và `text.as_str()` để đọc.

### Xác thực WebSocket

Trình duyệt **không cho gắn header tuỳ ý** khi mở WebSocket. Các cách thường dùng:

- Gửi token qua query: `/ws?token=...`, rồi lấy bằng `Query` trước khi `on_upgrade`. Dễ làm nhất, nhưng URL thường bị ghi vào log của proxy, và token sẽ nằm luôn ở đó.
- Đổi token lấy **vé dùng một lần**: gọi `POST /tickets` (có header `Authorization` như thường), nhận về vé sống 30 giây, rồi mở `/ws?ticket=...`. Vé có lộ trong log cũng vô dụng. [realtime-chat](../../projects/realtime-chat/src/realtime/store.rs) dùng cách này.
- Dùng cookie (trình duyệt tự gửi kèm).
- Gửi token trong message đầu tiên sau khi kết nối.

```rust
async fn ws_handler(
    ws: WebSocketUpgrade,
    Query(q): Query<WsAuth>,
    State(state): State<AppState>,
) -> Result<Response, AppError> {
    let claims = state.jwt.verify(&q.token).map_err(|_| AppError::Unauthorized)?;
    Ok(ws.on_upgrade(move |socket| handle_socket(socket, state, claims.sub)))
}
```

### Phòng chat: broadcast tới nhiều client

Ý tưởng: dùng `tokio::sync::broadcast`. Mỗi client có một task **đọc** từ socket để gửi vào channel, và một task **ghi** nhận từ channel để đẩy ra socket.

```rust
use futures_util::{SinkExt, StreamExt};
use tokio::sync::broadcast;

#[derive(Clone)]
struct AppState {
    tx: broadcast::Sender<String>,
}

async fn chat_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(move |socket| chat(socket, state))
}

async fn chat(socket: WebSocket, state: AppState) {
    // Tách socket thành 2 nửa: gửi và nhận
    let (mut sender, mut receiver) = socket.split();
    let mut rx = state.tx.subscribe();

    // Task 1: channel → client
    let mut send_task = tokio::spawn(async move {
        while let Ok(msg) = rx.recv().await {
            if sender.send(Message::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    // Task 2: client → channel
    let tx = state.tx.clone();
    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(Message::Text(text))) = receiver.next().await {
            let _ = tx.send(text.to_string());
        }
    });

    // Một bên kết thúc thì huỷ bên còn lại
    tokio::select! {
        _ = &mut send_task => recv_task.abort(),
        _ = &mut recv_task => send_task.abort(),
    }
}

// main
let (tx, _) = broadcast::channel(100);
let app = Router::new()
    .route("/chat", any(chat_handler))
    .with_state(AppState { tx });
```

### Mở rộng nhiều server

`broadcast` chỉ hoạt động trong một tiến trình. Chạy nhiều instance thì cần **Redis pub/sub**, NATS hoặc Kafka để phát message giữa các server:

```
client A ── server 1 ──PUBLISH──► Redis ──► server 1 ──► client A
                                       └──► server 2 ──► client B
```

Mỗi server giữ một `broadcast` cho các client của nó, và một kết nối `SUBSCRIBE` tới Redis để đổ tin vào `broadcast` đó. Redis pub/sub **không lưu tin**: server nào đang mất kết nối thì lỡ luôn. Vì vậy hãy lưu tin vào database trước rồi mới phát, và cho client tải lại lịch sử sau khi nối lại.

### Phát hiện client đã mất

Rút dây mạng thì không có gói "tạm biệt" nào được gửi, nên server không biết client đã đi. Cách làm: gửi `Message::Ping` đều đặn, trình duyệt tự trả `Pong`. Lâu quá không thấy gì thì đóng kết nối.

## Server-Sent Events (SSE)

```toml
futures-util = "0.3"
tokio-stream = "0.1"
```

```rust
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::stream::{self, Stream};
use std::{convert::Infallible, time::Duration};
use tokio_stream::StreamExt as _;

async fn sse_handler() -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    // Mỗi giây gửi một sự kiện
    let stream = stream::repeat_with(|| Event::default().data(chrono::Utc::now().to_rfc3339()))
        .map(Ok)
        .throttle(Duration::from_secs(1));

    Sse::new(stream).keep_alive(KeepAlive::default())
}

let app = Router::new().route("/events", get(sse_handler));
```

Phía client:

```js
const es = new EventSource("/events");
es.onmessage = (e) => console.log(e.data);
```

### SSE kết hợp broadcast (thông báo realtime)

```rust
use tokio_stream::wrappers::BroadcastStream;

async fn notifications(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = BroadcastStream::new(state.tx.subscribe())
        .filter_map(|msg| msg.ok())                 // bỏ qua lỗi Lagged
        .map(|msg| Ok(Event::default().event("notification").data(msg)));

    Sse::new(stream).keep_alive(KeepAlive::default())
}
```

`Event` hỗ trợ `.event("tên")`, `.id("...")`, `.json_data(&value)` (gửi JSON).

## Lưu ý khi deploy

- Reverse proxy (Nginx) phải cấu hình cho phép nâng cấp WebSocket (`Upgrade`, `Connection` header) và tắt buffering cho SSE (`proxy_buffering off`).
- `TimeoutLayer` sẽ cắt kết nối dài. Đừng áp dụng nó cho route WebSocket/SSE.
- Nginx chờ 60 giây mới bỏ cuộc với một server đã chết. Đặt `proxy_connect_timeout` ngắn (ví dụ `2s`) để client nối lại nhanh sang server khác. Xem [docker/nginx.conf](../../docker/nginx.conf).
- `with_graceful_shutdown` **không chờ** WebSocket (kết nối đã tách khỏi HTTP), và ngược lại sẽ **chờ mãi** một response SSE không bao giờ kết thúc. Cần tự báo cho cả hai biết server đang tắt, ví dụ bằng `CancellationToken`.
- `KeepAlive` giúp giữ kết nối SSE không bị proxy đóng vì "im lặng" quá lâu.

## Bài tập

1. Làm phòng chat broadcast ở trên, có thêm tên người gửi.
2. Bắt buộc JWT qua query khi kết nối `/chat`.
3. Làm endpoint SSE báo tiến độ một job chạy nền (0% → 100%).
