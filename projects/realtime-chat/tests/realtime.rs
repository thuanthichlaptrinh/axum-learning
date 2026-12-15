//! WebSocket, SSE và phối hợp giữa nhiều instance.

mod common;

use std::time::Duration;

use common::{TestServer, TestUser, new_prefix};
use futures_util::StreamExt;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::time::timeout;

/// Hai instance của cùng một hệ thống, như khi chạy sau nginx
async fn two_instances(db: &PgPool) -> (TestServer, TestServer) {
    let prefix = new_prefix();
    (
        TestServer::start_instance(db, &prefix, "a").await,
        TestServer::start_instance(db, &prefix, "b").await,
    )
}

#[sqlx::test]
async fn users_on_different_instances_chat_with_each_other(db: PgPool) {
    let (a, b) = two_instances(&db).await;
    let an = a.user("an").await;
    let binh = a.user("binh").await;
    let room = a.room("Rust", &[&an, &binh]).await;

    let mut an_ws = a.connect(room, &an).await;
    let mut binh_ws = b.connect(room, &binh).await;

    an_ws.say("  chào Bình  ").await;
    let seen_by_binh = binh_ws.next_of("message").await;
    assert_eq!(seen_by_binh["body"], "chào Bình");
    assert_eq!(seen_by_binh["user"]["username"], "an");
    // Người gửi cũng nhận lại, để biết id và thời gian chính thức
    assert_eq!(an_ws.next_of("message").await, seen_by_binh);

    binh_ws.say("chào An").await;
    // Tin kế tiếp phải là tin của Bình: chứng tỏ tin trước không bị gửi hai lần
    assert_eq!(an_ws.next_of("message").await["body"], "chào An");

    // Đã lưu vào database
    let (_, history) = b.get(&format!("/rooms/{room}/messages"), &binh).await;
    assert_eq!(history.as_array().unwrap().len(), 2);
    assert_eq!(history[1]["id"], seen_by_binh["id"]);
}

#[sqlx::test]
async fn messages_stay_inside_their_room(db: PgPool) {
    let server = TestServer::start(&db).await;
    let an = server.user("an").await;
    let rust = server.room("Rust", &[&an]).await;
    let go = server.room("Go", &[&an]).await;

    let mut rust_ws = server.connect(rust, &an).await;
    let mut go_ws = server.connect(go, &an).await;
    rust_ws.say("phòng Rust").await;
    rust_ws.next_of("message").await;
    go_ws.say("phòng Go").await;
    assert_eq!(go_ws.next_of("message").await["body"], "phòng Go");
}

#[sqlx::test]
async fn connecting_needs_a_fresh_ticket_and_membership(db: PgPool) {
    let server = TestServer::start(&db).await;
    let an = server.user("an").await;
    let stranger = server.user("nguoi_la").await;
    let room = server.room("Rust", &[&an]).await;

    let status = async |room, ticket: &str| server.try_connect(room, ticket).await.err();
    assert_eq!(status(room, "ve-gia").await, Some(401));

    let ticket = server.ticket(&an).await;
    assert_eq!(status(room, &ticket).await, None);
    assert_eq!(status(room, &ticket).await, Some(401)); // vé chỉ dùng một lần

    assert_eq!(
        status(room, &server.ticket(&stranger).await).await,
        Some(403)
    );
    assert_eq!(status(999, &server.ticket(&an).await).await, Some(404));
}

#[sqlx::test]
async fn bad_messages_get_an_error_but_keep_the_connection(db: PgPool) {
    let server = TestServer::start(&db).await;
    let an = server.user("an").await;
    let room = server.room("Rust", &[&an]).await;
    let mut ws = server.connect(room, &an).await;

    for bad in [
        json!({ "type": "khong_co" }),
        json!({ "type": "message", "body": "   " }),
        json!({ "type": "message", "body": "x".repeat(2001) }),
    ] {
        ws.send(bad).await;
        assert_eq!(ws.next_of("error").await["code"], "VALIDATION_ERROR");
    }
    ws.say("vẫn gửi được").await;
    assert_eq!(ws.next_of("message").await["body"], "vẫn gửi được");
}

#[sqlx::test]
async fn spam_is_limited_across_instances(db: PgPool) {
    let (a, b) = two_instances(&db).await;
    let an = a.user("an").await;
    let room = a.room("Rust", &[&an]).await;
    let mut ws_a = a.connect(room, &an).await;
    let mut ws_b = b.connect(room, &an).await;

    // Giới hạn 10 tin / 5 giây, tính chung cả hai kết nối
    for i in 0..6 {
        ws_a.say(&format!("a{i}")).await;
        ws_b.say(&format!("b{i}")).await;
    }
    // Không biết tin nào bị chặn, nhưng đúng là có lỗi ở ít nhất một bên
    let error = tokio::select! {
        e = ws_a.next_of("error") => e,
        e = ws_b.next_of("error") => e,
    };
    assert_eq!(error["code"], "TOO_MANY_REQUESTS");
    let saved: i64 = sqlx::query_scalar("SELECT count(*) FROM messages")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(saved <= 10, "đã lưu {saved} tin");
}

#[sqlx::test]
async fn presence_counts_people_not_tabs(db: PgPool) {
    let (a, b) = two_instances(&db).await;
    let an = a.user("an").await;
    let binh = a.user("binh").await;
    let room = a.room("Rust", &[&an, &binh]).await;
    let online = async || -> Vec<String> {
        let (_, users) = a.get(&format!("/rooms/{room}/online"), &an).await;
        let users = users.as_array().unwrap().iter();
        users
            .map(|u| u["username"].as_str().unwrap().into())
            .collect()
    };

    let mut an_ws = a.connect(room, &an).await;
    assert_eq!(an_ws.next_of("online").await["user"]["username"], "an");

    // Bình mở hai tab, ở instance khác
    let mut tab1 = b.connect(room, &binh).await;
    assert_eq!(an_ws.next_of("online").await["user"]["username"], "binh");
    let tab2 = b.connect(room, &binh).await;
    assert_eq!(online().await, ["an", "binh"]);

    // Đóng một tab: vẫn online
    tab2.close().await;
    tab1.send(json!({ "type": "typing" })).await;
    assert_eq!(an_ws.next().await["type"], "typing"); // không có "offline" hay "online" xen vào
    assert_eq!(online().await, ["an", "binh"]);

    // Đóng nốt: offline
    tab1.close().await;
    assert_eq!(an_ws.next().await["type"], "offline");
    assert_eq!(online().await, ["an"]);
}

#[sqlx::test]
async fn leaving_a_room_closes_every_socket_there(db: PgPool) {
    let (a, b) = two_instances(&db).await;
    let an = a.user("an").await;
    let binh = a.user("binh").await;
    let room = a.room("Rust", &[&an, &binh]).await;
    let mut an_ws = a.connect(room, &an).await;
    let mut binh_ws = b.connect(room, &binh).await;

    // Gọi API ở instance a, socket ở instance b cũng phải đóng
    let path = format!("/rooms/{room}/members/me");
    let res = a.request(Method::DELETE, &path, Some(&binh)).send().await;
    assert_eq!(res.unwrap().status(), StatusCode::NO_CONTENT);

    assert_eq!(u16::from(binh_ws.closed().await.unwrap().code), 1000);
    assert_eq!(an_ws.next_of("left").await["user"]["username"], "binh");
}

#[sqlx::test]
async fn mentions_arrive_over_sse_on_another_instance(db: PgPool) {
    let (a, b) = two_instances(&db).await;
    let an = a.user("an").await;
    let binh = a.user("binh").await;
    let outsider = a.user("nguoi_ngoai").await;
    let room = a.room("Rust", &[&an, &binh]).await;

    let open = async |user: &TestUser| {
        let path = format!("/notifications?ticket={}", b.ticket(user).await);
        let res = b.request(Method::GET, &path, None).send().await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        res.bytes_stream()
    };
    let mut binh_sse = open(&binh).await;
    let mut outsider_sse = open(&outsider).await;

    let mut ws = a.connect(room, &an).await;
    ws.say("@binh @nguoi_ngoai xem này").await;

    let chunk = timeout(Duration::from_secs(5), binh_sse.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let text = String::from_utf8(chunk.to_vec()).unwrap();
    assert!(text.contains("event: mention"), "{text}");
    let data = text.lines().find_map(|l| l.strip_prefix("data: ")).unwrap();
    let event: Value = serde_json::from_str(data).unwrap();
    assert_eq!(event["message"]["body"], "@binh @nguoi_ngoai xem này");

    // Người không ở trong phòng không được biết nội dung, dù bị nhắc tên
    let nothing = timeout(Duration::from_millis(300), outsider_sse.next()).await;
    assert!(nothing.is_err());
}

#[sqlx::test]
async fn shutdown_tells_clients_to_go_elsewhere(db: PgPool) {
    let server = TestServer::start(&db).await;
    let an = server.user("an").await;
    let room = server.room("Rust", &[&an]).await;
    let mut ws = server.connect(room, &an).await;
    let path = format!("/notifications?ticket={}", server.ticket(&an).await);
    let res = server.request(Method::GET, &path, None).send().await;
    let mut sse = res.unwrap().bytes_stream();

    server.state.lifecycle.shutdown.cancel();
    server.state.lifecycle.sockets.close();

    assert_eq!(u16::from(ws.closed().await.unwrap().code), 1001);
    let wait = Duration::from_secs(5);
    let end = timeout(wait, sse.next()).await.expect("SSE phải kết thúc");
    assert!(end.is_none());
    timeout(wait, server.state.lifecycle.sockets.wait())
        .await
        .expect("mọi socket phải dọn dẹp xong");
    // Đã dọn cả trạng thái online
    let online = server.state.realtime.online_user_ids(room).await.unwrap();
    assert!(online.is_empty());
}
