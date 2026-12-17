//! Mọi thứ liên quan tới Redis: pub/sub, vé kết nối, giới hạn tốc độ, trạng thái online.
//! Dữ liệu ở đây đều là tạm thời, mất cũng không sao. Dữ liệu thật nằm ở Postgres.

use std::{collections::BTreeSet, time::Duration};

use anyhow::Context;
use chrono::Utc;
use futures_util::StreamExt;
use redis::{AsyncCommands, RedisResult, aio::ConnectionManager, aio::PubSub};
use uuid::Uuid;

use super::{
    ServerEvent, Topic,
    events::Envelope,
    hub::{Hub, Subscription},
};
use crate::auth::UserRef;

const TICKET_TTL_SECS: u64 = 30;
/// Socket phải "điểm danh" lại trước khi hết hạn này, nếu không sẽ bị coi là offline.
/// Nhờ vậy instance sập đột ngột cũng không để lại user online ma.
pub const PRESENCE_TTL_SECS: i64 = 60;

#[derive(Clone)]
pub struct Realtime {
    /// Tự kết nối lại khi đứt. Clone rẻ, mọi bản clone dùng chung một kết nối.
    redis: ConnectionManager,
    hub: Hub,
    /// Đứng trước mọi key, để nhiều app (hoặc nhiều test) dùng chung một Redis
    prefix: String,
}

impl Realtime {
    /// Kết nối, subscribe xong rồi mới trả về: từ lúc này không lỡ tin nào.
    pub async fn connect(url: &str, prefix: &str) -> anyhow::Result<Self> {
        let client = redis::Client::open(url).context("REDIS_URL không hợp lệ")?;
        let this = Self {
            redis: client
                .get_connection_manager()
                .await
                .context("không kết nối được Redis, đã `docker compose up -d --wait` chưa?")?,
            hub: Hub::default(),
            prefix: prefix.to_owned(),
        };

        let channel = this.key("events");
        let pubsub = subscribe(&client, &channel).await?;
        tokio::spawn(relay(client, channel, pubsub, this.clone()));
        Ok(this)
    }

    fn key(&self, name: &str) -> String {
        format!("{}:{name}", self.prefix)
    }

    pub async fn ping(&self) -> RedisResult<()> {
        self.redis.clone().ping().await
    }

    // ---------- Pub/sub ----------

    pub fn subscribe(&self, topic: Topic) -> Subscription {
        self.hub.subscribe(topic)
    }

    /// Phát cho mọi instance, kể cả chính mình (instance này cũng nhận lại từ Redis,
    /// nên KHÔNG gửi thẳng vào hub, nếu không client sẽ thấy tin hai lần).
    pub async fn publish(&self, topic: Topic, event: ServerEvent) {
        let envelope = Envelope { topic, event };
        let json = serde_json::to_string(&envelope).expect("Envelope luôn ra được JSON");
        let sent: RedisResult<()> = self.redis.clone().publish(self.key("events"), json).await;
        if let Err(e) = sent {
            // Redis chết: người ở cùng instance vẫn chat được, instance khác tạm thời không thấy.
            // Tin nhắn đã nằm trong Postgres nên không mất.
            tracing::error!(error = %e, "không publish được, chỉ gửi trong instance này");
            self.hub.send(envelope.topic, envelope.event);
        }
    }

    // ---------- Vé kết nối ----------

    /// Trình duyệt không gắn được header Authorization vào WebSocket và EventSource.
    /// Đặt JWT lên URL thì nó sẽ nằm lại trong log của proxy, nên ta đổi JWT lấy một
    /// "vé" chỉ dùng một lần, hết hạn sau 30 giây: có lộ cũng vô dụng.
    pub async fn issue_ticket(&self, user: &UserRef) -> RedisResult<String> {
        let ticket = Uuid::new_v4().simple().to_string();
        let json = serde_json::to_string(user).expect("UserRef luôn ra được JSON");
        let key = self.key(&format!("ticket:{ticket}"));
        let _: () = self
            .redis
            .clone()
            .set_ex(key, json, TICKET_TTL_SECS)
            .await?;
        Ok(ticket)
    }

    /// GETDEL: đọc và xoá trong một bước, hai request cùng lúc chỉ một cái dùng được vé
    pub async fn redeem_ticket(&self, ticket: &str) -> RedisResult<Option<UserRef>> {
        let key = self.key(&format!("ticket:{ticket}"));
        let json: Option<String> = self.redis.clone().get_del(key).await?;
        Ok(json.and_then(|json| serde_json::from_str(&json).ok()))
    }

    // ---------- Giới hạn tốc độ ----------

    /// Cho phép tối đa `max` lần trong mỗi `window_secs` giây (fixed window).
    /// Đếm trong Redis nên đúng cả khi các request rơi vào nhiều instance khác nhau.
    pub async fn allow(&self, name: &str, max: u32, window_secs: u64) -> bool {
        let key = self.key(&format!("limit:{name}"));
        let result: RedisResult<(u32,)> = redis::pipe()
            .atomic() // MULTI/EXEC: hai lệnh chạy liền nhau, không bị chen ngang
            .cmd("SET")
            .arg(&key)
            .arg(0)
            .arg("EX")
            .arg(window_secs)
            .arg("NX") // chỉ tạo nếu chưa có → không gia hạn cửa sổ đang chạy
            .ignore()
            .incr(&key, 1)
            .query_async(&mut self.redis.clone())
            .await;
        match result {
            Ok((count,)) => count <= max,
            Err(e) => {
                // Fail-open: thà tạm mất giới hạn còn hơn cả app ngừng chạy theo Redis
                tracing::warn!(error = %e, "không kiểm tra được giới hạn tốc độ");
                true
            }
        }
    }

    // ---------- Online / offline ----------
    // Mỗi phòng là một sorted set: thành viên "user_id:connection_id", điểm = lúc hết hạn.
    // Một người mở 3 tab có 3 dòng, chỉ offline khi cả 3 dòng biến mất.

    /// Điểm danh (lần đầu hoặc gia hạn). Trả về true nếu user vừa chuyển từ offline sang online.
    pub async fn mark_online(&self, room: i64, user: i64, conn: Uuid) -> RedisResult<bool> {
        let was_online = self.online_user_ids(room).await?.contains(&user);
        let key = self.key(&format!("online:{room}"));
        let expires = Utc::now().timestamp() + PRESENCE_TTL_SECS;
        let _: () = redis::pipe()
            .zadd(&key, format!("{user}:{conn}"), expires)
            .ignore()
            .expire(&key, PRESENCE_TTL_SECS * 2) // phòng bỏ trống thì key tự biến mất
            .ignore()
            .query_async(&mut self.redis.clone())
            .await?;
        Ok(!was_online)
    }

    /// Trả về true nếu đây là kết nối cuối cùng của user trong phòng
    pub async fn mark_offline(&self, room: i64, user: i64, conn: Uuid) -> RedisResult<bool> {
        let key = self.key(&format!("online:{room}"));
        let _: () = self
            .redis
            .clone()
            .zrem(key, format!("{user}:{conn}"))
            .await?;
        Ok(!self.online_user_ids(room).await?.contains(&user))
    }

    pub async fn online_user_ids(&self, room: i64) -> RedisResult<BTreeSet<i64>> {
        let key = self.key(&format!("online:{room}"));
        let mut redis = self.redis.clone();
        let now = Utc::now().timestamp();
        let _: () = redis.zrembyscore(&key, "-inf", now).await?; // dọn dòng hết hạn
        let members: Vec<String> = redis.zrange(&key, 0, -1).await?;
        Ok(members
            .iter()
            .filter_map(|m| m.split_once(':')?.0.parse().ok())
            .collect())
    }
}

async fn subscribe(client: &redis::Client, channel: &str) -> RedisResult<PubSub> {
    // Kết nối đã SUBSCRIBE thì không chạy lệnh khác được, nên phải dùng kết nối riêng
    let mut pubsub = client.get_async_pubsub().await?;
    pubsub.subscribe(channel).await?;
    Ok(pubsub)
}

/// Chạy suốt đời server: nhận tin từ Redis, đưa vào hub. Đứt thì tự nối lại.
async fn relay(client: redis::Client, channel: String, mut pubsub: PubSub, realtime: Realtime) {
    loop {
        let mut messages = pubsub.into_on_message();
        while let Some(msg) = messages.next().await {
            let envelope = msg
                .get_payload::<String>()
                .map_err(anyhow::Error::from)
                .and_then(|json| Ok(serde_json::from_str::<Envelope>(&json)?));
            match envelope {
                Ok(Envelope { topic, event }) => realtime.hub.send(topic, event),
                // Ví dụ instance bản mới gửi loại sự kiện mà bản cũ chưa biết
                Err(e) => tracing::warn!(error = %e, "bỏ qua tin không đọc được từ Redis"),
            }
        }

        tracing::error!("mất kết nối Redis pub/sub, đang nối lại");
        pubsub = loop {
            match subscribe(&client, &channel).await {
                Ok(pubsub) => break pubsub,
                Err(_) => tokio::time::sleep(Duration::from_secs(1)).await,
            }
        };
        // Kết nối chạy lệnh chỉ biết mình đã đứt khi có người dùng: lệnh đầu tiên sẽ lỗi rồi
        // nó mới nối lại. Để ta hứng lỗi đó, thay vì để request tải lại của client dính phải.
        while realtime.ping().await.is_err() {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        tracing::info!("đã nối lại Redis");
        // Pub/sub không lưu tin: những gì gửi trong lúc đứt đã mất, nên nhờ client tải lại
        realtime.hub.send_all(&ServerEvent::Resync);
    }
}
