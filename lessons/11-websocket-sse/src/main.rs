//! Bài 11: WebSocket và SSE. Xem docs/axum-docs/11-websocket-sse.md
//!
//! Chạy:  cargo run -p lesson-11-websocket-sse
//! Thử:
//!   Mở http://localhost:3000 ở HAI tab trình duyệt rồi chat với nhau.
//!   curl -N localhost:3000/clock            (SSE chỉ là một response HTTP không bao giờ kết thúc)
//!
//! Echo, dán vào Console của trình duyệt (F12) khi đang mở trang trên:
//!   const ws = new WebSocket("ws://localhost:3000/echo");
//!   ws.onmessage = (e) => console.log(e.data);
//!   ws.onopen = () => ws.send("xin chào");

use std::{
    convert::Infallible,
    time::{Duration, Instant},
};

use axum::{
    Router,
    extract::{
        Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::{
        Html, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{any, get},
};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast::{self, error::RecvError};
use tokio_stream::{Stream, StreamExt, wrappers::IntervalStream};

/// Gửi từ server xuống trình duyệt dưới dạng JSON
#[derive(Clone, Serialize)]
struct ChatMessage {
    kind: &'static str, // "text" hoặc "system"
    from: String,
    text: String,
}

#[derive(Clone)]
struct AppState {
    /// Kênh phát thanh: một người gửi vào, MỌI người đang subscribe đều nhận được
    room: broadcast::Sender<ChatMessage>,
    started: Instant,
}

// ---------- 1. Echo: WebSocket đơn giản nhất ----------

async fn echo(ws: WebSocketUpgrade) -> Response {
    // Lúc này vẫn là HTTP. on_upgrade trả về status 101 (Switching Protocols),
    // sau đó Axum chạy hàm bên trong với kết nối hai chiều.
    ws.on_upgrade(|mut socket| async move {
        while let Some(Ok(msg)) = socket.recv().await {
            if let Message::Text(text) = msg
                && socket
                    .send(Message::Text(format!("echo: {text}").into()))
                    .await
                    .is_err()
            {
                break; // gửi lỗi nghĩa là client đã đi mất
            }
        }
    })
}

// ---------- 2. Phòng chat ----------

#[derive(Deserialize)]
struct Join {
    name: String,
}

async fn chat(
    ws: WebSocketUpgrade,
    Query(join): Query<Join>,
    State(state): State<AppState>,
) -> Response {
    ws.max_message_size(4 * 1024) // không cho client gửi tin khổng lồ
        .on_upgrade(move |socket| chat_loop(socket, join.name, state.room))
}

async fn chat_loop(mut socket: WebSocket, name: String, room: broadcast::Sender<ChatMessage>) {
    // Subscribe TRƯỚC khi báo "đã vào", để chính mình cũng thấy thông báo đó
    let mut inbox = room.subscribe();
    let system = |text: String| ChatMessage {
        kind: "system",
        from: String::new(),
        text,
    };
    // send() chỉ lỗi khi không có ai subscribe, bỏ qua được
    let _ = room.send(system(format!("{name} đã vào phòng")));

    loop {
        // select!: chờ CẢ HAI việc, việc nào xong trước thì xử lý trước
        tokio::select! {
            // Trình duyệt gửi lên → phát cho cả phòng
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    let _ = room.send(ChatMessage {
                        kind: "text",
                        from: name.clone(),
                        text: text.to_string(),
                    });
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => break, // client rời đi
                Some(Ok(_)) => {} // Ping, Pong, Binary
            },
            // Có người trong phòng nói → đẩy xuống trình duyệt này
            outgoing = inbox.recv() => match outgoing {
                Ok(msg) => {
                    let json = serde_json::to_string(&msg).expect("ChatMessage luôn ra được JSON");
                    if socket.send(Message::Text(json.into())).await.is_err() {
                        break;
                    }
                }
                // Client quá chậm, kênh đã bỏ bớt n tin cũ để không phình bộ nhớ
                Err(RecvError::Lagged(n)) => eprintln!("{name} bị lỡ {n} tin"),
                Err(RecvError::Closed) => break,
            },
        }
    }

    let _ = room.send(system(format!("{name} đã rời phòng")));
}

// ---------- 3. SSE: server đẩy một chiều ----------

/// Infallible = "không bao giờ lỗi". Stream này luôn tạo được sự kiện.
async fn clock(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream =
        IntervalStream::new(tokio::time::interval(Duration::from_secs(1))).map(move |_| {
            let secs = state.started.elapsed().as_secs();
            Ok(Event::default().event("tick").data(secs.to_string()))
        });
    // keep_alive: gửi dòng trống định kỳ để proxy không tưởng kết nối đã chết
    Sse::new(stream).keep_alive(KeepAlive::default())
}

#[tokio::main]
async fn main() {
    // 100: giữ tối đa 100 tin chưa đọc cho client chậm nhất
    let (room, _) = broadcast::channel(100);

    let app = Router::new()
        .route("/", get(async || Html(include_str!("index.html"))))
        .route("/echo", any(echo))
        .route("/chat", any(chat))
        .route("/clock", get(clock))
        .with_state(AppState {
            room,
            started: Instant::now(),
        });

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app).await.unwrap();
}

// BÀI TẬP:
// 1. Không cho tên rỗng: trả 400 TRƯỚC khi gọi on_upgrade.
// 2. Thêm nhiều phòng: /chat?name=An&room=rust. Gợi ý: HashMap<String, broadcast::Sender<_>>
//    bọc trong Arc<Mutex<..>>. Xem lời giải ở projects/realtime-chat/src/realtime/hub.rs.
// 3. Viết SSE /progress gửi 0, 10, 20... 100 rồi kết thúc (gợi ý: .take(11)).
