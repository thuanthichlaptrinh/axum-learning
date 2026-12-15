//! Hub: chia tin cho các kết nối đang mở TRONG instance này.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use tokio::sync::broadcast;

use super::{ServerEvent, Topic};

/// Số tin tối đa chờ một client chậm. Vượt quá thì client bị `Lagged` và phải tải lại,
/// thay vì để bộ nhớ server phình ra vì một người mạng yếu.
const BUFFER: usize = 256;

type Topics = HashMap<Topic, broadcast::Sender<ServerEvent>>;

#[derive(Clone, Default)]
pub struct Hub(Arc<Mutex<Topics>>);

impl Hub {
    pub fn subscribe(&self, topic: Topic) -> Subscription {
        let receiver = self
            .topics()
            .entry(topic)
            .or_insert_with(|| broadcast::channel(BUFFER).0)
            .subscribe();
        Subscription {
            receiver: Some(receiver),
            topic,
            hub: self.clone(),
        }
    }

    /// Không có ai nghe topic này ở instance này thì bỏ qua
    pub fn send(&self, topic: Topic, event: ServerEvent) {
        if let Some(sender) = self.topics().get(&topic) {
            let _ = sender.send(event);
        }
    }

    pub fn send_all(&self, event: &ServerEvent) {
        for sender in self.topics().values() {
            let _ = sender.send(event.clone());
        }
    }

    // std::sync::Mutex là đủ: chỉ giữ khoá trong chốc lát, không có .await ở giữa
    fn topics(&self) -> MutexGuard<'_, Topics> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Giữ một chỗ nghe. Khi bị drop thì tự dọn topic nếu không còn ai nghe,
/// nếu không HashMap sẽ phình mãi theo số phòng từng được mở.
pub struct Subscription {
    receiver: Option<broadcast::Receiver<ServerEvent>>, // Option để drop được trước khi dọn
    topic: Topic,
    hub: Hub,
}

impl Subscription {
    /// Lỡ tin (Lagged) được đổi thành `Resync` để client tự tải lại lịch sử
    pub async fn recv(&mut self) -> Option<ServerEvent> {
        match self.receiver.as_mut()?.recv().await {
            Ok(event) => Some(event),
            Err(broadcast::error::RecvError::Lagged(_)) => Some(ServerEvent::Resync),
            Err(broadcast::error::RecvError::Closed) => None,
        }
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        // Khoá trước rồi mới drop receiver, để không chen ngang với subscribe() ở thread khác
        let mut topics = self.hub.topics();
        self.receiver = None;
        if topics
            .get(&self.topic)
            .is_some_and(|sender| sender.receiver_count() == 0)
        {
            topics.remove(&self.topic);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn delivers_only_to_the_topic() {
        let hub = Hub::default();
        let mut one = hub.subscribe(Topic::Room(1));
        let mut two = hub.subscribe(Topic::Room(2));

        let welcome = ServerEvent::Welcome {
            instance: "x".into(),
        };
        hub.send(Topic::Room(1), welcome.clone());
        hub.send(Topic::Room(2), ServerEvent::Resync);
        assert_eq!(one.recv().await, Some(welcome));
        assert_eq!(two.recv().await, Some(ServerEvent::Resync));
    }

    #[tokio::test]
    async fn slow_subscriber_is_told_to_resync() {
        let hub = Hub::default();
        let mut slow = hub.subscribe(Topic::Room(1));
        let event = ServerEvent::Welcome {
            instance: "x".into(),
        };
        for _ in 0..=BUFFER {
            hub.send(Topic::Room(1), event.clone());
        }
        assert_eq!(slow.recv().await, Some(ServerEvent::Resync));
    }

    #[tokio::test]
    async fn topic_is_removed_after_the_last_subscriber() {
        let hub = Hub::default();
        let a = hub.subscribe(Topic::User(1));
        let b = hub.subscribe(Topic::User(1));
        drop(a);
        assert_eq!(hub.topics().len(), 1);
        drop(b);
        assert_eq!(hub.topics().len(), 0);
    }
}
