//! Test chạy qua mạng thật: WebSocket không test được bằng `oneshot`.
//! Mỗi TestServer là một server thật ở cổng ngẫu nhiên, dùng Postgres và Redis thật.
#![allow(dead_code)]

use std::{sync::Arc, time::Duration};

use futures_util::{SinkExt, StreamExt};
use realtime_chat::{
    AppState, Lifecycle, Settings, app, auth::JwtKeys, metrics::Metrics, realtime::Realtime,
    repositories::users,
};
use reqwest::{Method, RequestBuilder, Response, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Error as WsError, Message, protocol::CloseFrame},
};

pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnoi dung anh gia";

pub struct TestServer {
    pub addr: String,
    pub state: AppState,
}

#[derive(Clone)]
pub struct TestUser {
    pub id: i64,
    pub name: String,
    pub token: String,
}

/// Prefix ngẫu nhiên để các test chạy song song không giẫm lên nhau trong Redis
pub fn new_prefix() -> String {
    format!("test-{}", uuid::Uuid::new_v4())
}

impl TestServer {
    pub async fn start(db: &PgPool) -> Self {
        Self::start_instance(db, &new_prefix(), "test").await
    }

    /// Hai server cùng db và cùng prefix = hai instance của một hệ thống
    pub async fn start_instance(db: &PgPool, prefix: &str, instance: &str) -> Self {
        dotenvy::dotenv().ok();
        let redis = std::env::var("REDIS_URL").expect("test cần REDIS_URL (xem .env.example)");
        let upload_dir = std::env::temp_dir().join(prefix);
        tokio::fs::create_dir_all(&upload_dir).await.unwrap();

        let state = AppState {
            db: db.clone(),
            jwt: JwtKeys::new("secret-chi-dung-trong-test-123456789").unwrap(),
            realtime: Realtime::connect(&redis, prefix).await.unwrap(),
            metrics: Metrics::default(),
            lifecycle: Lifecycle::default(),
            settings: Arc::new(Settings {
                upload_dir,
                instance: instance.into(),
            }),
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let router = app(state.clone());
        let shutdown = state.lifecycle.shutdown.clone();
        tokio::spawn(async move {
            axum::serve(listener, router)
                .with_graceful_shutdown(shutdown.cancelled_owned())
                .await
                .unwrap();
        });
        Self { addr, state }
    }

    /// Tạo user thẳng trong DB cho nhanh. Luồng đăng ký thật có test riêng.
    pub async fn user(&self, name: &str) -> TestUser {
        let user = users::insert(&self.state.db, name, "khong-phai-hash")
            .await
            .unwrap();
        TestUser {
            id: user.id,
            name: name.into(),
            token: self.state.jwt.sign(&user).unwrap(),
        }
    }

    pub fn request(&self, method: Method, path: &str, user: Option<&TestUser>) -> RequestBuilder {
        let req = reqwest::Client::new().request(method, format!("http://{}{path}", self.addr));
        match user {
            Some(user) => req.bearer_auth(&user.token),
            None => req,
        }
    }

    pub async fn get(&self, path: &str, user: &TestUser) -> (StatusCode, Value) {
        read(self.request(Method::GET, path, Some(user)).send().await).await
    }

    pub async fn post(
        &self,
        path: &str,
        user: Option<&TestUser>,
        body: Value,
    ) -> (StatusCode, Value) {
        read(
            self.request(Method::POST, path, user)
                .json(&body)
                .send()
                .await,
        )
        .await
    }

    /// Tạo phòng có sẵn các thành viên, trả về id
    pub async fn room(&self, name: &str, members: &[&TestUser]) -> i64 {
        let (status, room) = self
            .post("/rooms", Some(members[0]), json!({ "name": name }))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{room}");
        let id = room["id"].as_i64().unwrap();
        for user in &members[1..] {
            let path = format!("/rooms/{id}/members/me");
            let res = self.request(Method::POST, &path, Some(user)).send().await;
            assert_eq!(res.unwrap().status(), StatusCode::NO_CONTENT);
        }
        id
    }

    pub async fn ticket(&self, user: &TestUser) -> String {
        let (status, body) = self.post("/tickets", Some(user), json!({})).await;
        assert_eq!(status, StatusCode::OK);
        body["ticket"].as_str().unwrap().into()
    }

    pub async fn upload(
        &self,
        room: i64,
        user: &TestUser,
        bytes: impl Into<Vec<u8>>,
    ) -> (StatusCode, Value) {
        let part = reqwest::multipart::Part::bytes(bytes.into()).file_name("../../evil.html");
        let form = reqwest::multipart::Form::new().part("file", part);
        let path = format!("/rooms/{room}/images");
        read(
            self.request(Method::POST, &path, Some(user))
                .multipart(form)
                .send()
                .await,
        )
        .await
    }

    /// Mở WebSocket và đọc xong tin `welcome`
    pub async fn connect(&self, room: i64, user: &TestUser) -> Socket {
        let mut socket = self
            .try_connect(room, &self.ticket(user).await)
            .await
            .unwrap();
        let welcome = socket.next().await;
        assert_eq!(welcome["type"], "welcome");
        socket
    }

    /// Err(status) nếu server từ chối nâng cấp
    pub async fn try_connect(&self, room: i64, ticket: &str) -> Result<Socket, u16> {
        let url = format!("ws://{}/rooms/{room}/ws?ticket={ticket}", self.addr);
        match connect_async(url).await {
            Ok((ws, _)) => Ok(Socket(ws)),
            Err(WsError::Http(res)) => Err(res.status().as_u16()),
            Err(e) => panic!("lỗi WebSocket: {e}"),
        }
    }
}

pub async fn read(res: reqwest::Result<Response>) -> (StatusCode, Value) {
    let res = res.unwrap();
    let status = res.status();
    (status, res.json().await.unwrap_or(Value::Null))
}

pub struct Socket(WebSocketStream<MaybeTlsStream<TcpStream>>);

impl Socket {
    pub async fn send(&mut self, event: Value) {
        self.0
            .send(Message::Text(event.to_string().into()))
            .await
            .unwrap();
    }

    pub async fn say(&mut self, body: &str) {
        self.send(json!({ "type": "message", "body": body })).await;
    }

    /// Tin JSON kế tiếp, bỏ qua Ping/Pong
    pub async fn next(&mut self) -> Value {
        loop {
            match self.next_raw().await {
                Some(Message::Text(text)) => return serde_json::from_str(&text).unwrap(),
                Some(Message::Ping(_) | Message::Pong(_)) => {}
                other => panic!("mong nhận tin JSON nhưng được: {other:?}"),
            }
        }
    }

    /// Đọc tới khi gặp loại sự kiện này, bỏ qua các loại khác (online, typing...)
    pub async fn next_of(&mut self, kind: &str) -> Value {
        loop {
            let event = self.next().await;
            if event["type"] == kind {
                return event;
            }
        }
    }

    /// Đọc tới khi server đóng kết nối
    pub async fn closed(&mut self) -> Option<CloseFrame> {
        loop {
            match self.next_raw().await {
                Some(Message::Close(frame)) => return frame,
                Some(_) => {}
                None => return None,
            }
        }
    }

    pub async fn close(mut self) {
        self.0.close(None).await.unwrap();
    }

    async fn next_raw(&mut self) -> Option<Message> {
        timeout(Duration::from_secs(5), self.0.next())
            .await
            .expect("chờ 5 giây mà không có tin nào")
            .map(|msg| msg.unwrap())
    }
}
