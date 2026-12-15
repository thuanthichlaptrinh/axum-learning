//! Load test: mở nhiều WebSocket cùng lúc vào một phòng rồi đo thời gian tin tới nơi.
//!
//!   ulimit -n 10000     # macOS mặc định chỉ cho mở 256 file/kết nối mỗi tiến trình
//!   cargo run --release -p realtime-chat --example load -- http://localhost:3000 1000
//!
//! Server cũng phải chạy với ulimit đủ lớn.

use std::time::{Duration, Instant};

use anyhow::{Context, ensure};
use futures_util::{SinkExt, StreamExt, stream};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};

const MESSAGES: usize = 10;
const CONNECTING_AT_ONCE: usize = 50;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let base = args.next().unwrap_or("http://localhost:3000".into());
    let clients: usize = args.next().unwrap_or("1000".into()).parse()?;
    let http = reqwest::Client::new();

    // Tài khoản và phòng mới cho mỗi lần chạy
    let run = uuid::Uuid::new_v4().simple().to_string();
    let account = json!({ "username": format!("load_{}", &run[..8]), "password": "matkhau123" });
    let post = async |path: &str, token: &str, body: &Value| -> anyhow::Result<Value> {
        let req = http
            .post(format!("{base}{path}"))
            .bearer_auth(token)
            .json(body);
        Ok(req.send().await?.error_for_status()?.json().await?)
    };
    post("/auth/register", "", &account).await?;
    let login = post("/auth/login", "", &account).await?;
    let token = login["access_token"].as_str().context("thiếu token")?;
    let room = post("/rooms", token, &json!({ "name": format!("load {run}") })).await?;
    let ws_url = format!("{}/rooms/{}/ws", base.replacen("http", "ws", 1), room["id"]);

    // 1. Mở kết nối, mỗi lúc tối đa 50 cái
    let started = Instant::now();
    let sockets: Vec<_> = stream::iter(0..clients)
        .map(async |_| -> anyhow::Result<_> {
            let body = post("/tickets", token, &json!({})).await?;
            let ticket = body["ticket"].as_str().context("thiếu ticket")?;
            Ok(connect_async(format!("{ws_url}?ticket={ticket}")).await?.0)
        })
        .buffer_unordered(CONNECTING_AT_ONCE)
        .collect()
        .await;
    let mut sockets = sockets.into_iter().collect::<anyhow::Result<Vec<_>>>()?;
    println!("mở {clients} kết nối trong {:.1?}", started.elapsed());

    // 2. Mỗi kết nối một task, báo về mỗi khi nhận được tin nhắn
    let (mut sender, rest) = sockets.pop().context("cần ít nhất 1 kết nối")?.split();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let watch = |tx: mpsc::UnboundedSender<Instant>| {
        async move |msg: Message| {
            if let Message::Text(text) = msg
                && text.contains(r#""type":"message""#)
            {
                let _ = tx.send(Instant::now());
            }
        }
    };
    let on_msg = watch(tx.clone());
    tokio::spawn(async move {
        let mut rest = rest;
        while let Some(Ok(msg)) = rest.next().await {
            on_msg(msg).await;
        }
    });
    for mut socket in sockets {
        let on_msg = watch(tx.clone());
        tokio::spawn(async move {
            while let Some(Ok(msg)) = socket.next().await {
                on_msg(msg).await;
            }
        });
    }
    tokio::time::sleep(Duration::from_secs(1)).await;

    // 3. Gửi từng tin, chờ TẤT CẢ kết nối nhận được rồi mới gửi tin tiếp
    let mut latencies = Vec::with_capacity(clients * MESSAGES);
    for i in 0..MESSAGES {
        let body = json!({ "type": "message", "body": format!("tin {i}") }).to_string();
        let sent = Instant::now();
        sender.send(Message::Text(body.into())).await?;
        for _ in 0..clients {
            let at = tokio::time::timeout(Duration::from_secs(10), rx.recv())
                .await
                .context("có kết nối không nhận được tin sau 10 giây")?
                .context("mọi kết nối đã đóng")?;
            latencies.push(at - sent);
        }
        tokio::time::sleep(Duration::from_millis(600)).await; // dưới giới hạn 10 tin / 5 giây
    }

    latencies.sort();
    ensure!(latencies.len() == clients * MESSAGES);
    let percentile = |p: usize| latencies[(latencies.len() - 1) * p / 100];
    println!("giao {} lượt tin, không thiếu lượt nào", latencies.len());
    println!(
        "độ trễ: p50 {:.1?}, p95 {:.1?}, p99 {:.1?}, chậm nhất {:.1?}",
        percentile(50),
        percentile(95),
        percentile(99),
        percentile(100)
    );
    Ok(())
}
