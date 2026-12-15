//! Phần REST: tài khoản, phòng, lịch sử, ảnh.

mod common;

use common::{PNG, TestServer, TestUser};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

fn code(body: &Value) -> &str {
    body["error"]["code"].as_str().unwrap_or("(không có)")
}

#[sqlx::test]
async fn register_and_login(db: PgPool) {
    let server = TestServer::start(&db).await;
    let account = json!({ "username": "an_1", "password": "matkhau123" });

    let (status, body) = server.post("/auth/register", None, account.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let (status, body) = server.post("/auth/register", None, account.clone()).await;
    assert_eq!((status, code(&body)), (StatusCode::CONFLICT, "CONFLICT"));

    let bad = json!({ "username": "Có Dấu", "password": "matkhau123" });
    let (status, _) = server.post("/auth/register", None, bad).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (status, body) = server.post("/auth/login", None, account).await;
    assert_eq!(status, StatusCode::OK);
    let user = TestUser {
        id: 0,
        name: "an_1".into(),
        token: body["access_token"].as_str().unwrap().into(),
    };
    assert_eq!(server.get("/rooms", &user).await.0, StatusCode::OK);
}

#[sqlx::test]
async fn login_is_rate_limited_per_account(db: PgPool) {
    let server = TestServer::start(&db).await;
    let login = |name: &str| json!({ "username": name, "password": "doan-mo" });

    for _ in 0..10 {
        let (status, _) = server.post("/auth/login", None, login("an")).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let (status, body) = server.post("/auth/login", None, login("an")).await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::TOO_MANY_REQUESTS, "TOO_MANY_REQUESTS")
    );
    // Người khác không bị ảnh hưởng
    let (status, _) = server.post("/auth/login", None, login("binh")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn room_membership(db: PgPool) {
    let server = TestServer::start(&db).await;
    let an = server.user("an").await;
    let binh = server.user("binh").await;
    let room = server.room("Rust", &[&an]).await;

    let (status, body) = server
        .post("/rooms", Some(&binh), json!({ "name": "Rust" }))
        .await;
    assert_eq!((status, code(&body)), (StatusCode::CONFLICT, "CONFLICT"));

    let (_, rooms) = server.get("/rooms", &binh).await;
    assert_eq!(rooms[0]["joined"], false);

    // Người ngoài không xem được gì
    for path in ["messages", "online"] {
        let (status, body) = server.get(&format!("/rooms/{room}/{path}"), &binh).await;
        assert_eq!(
            (status, code(&body)),
            (StatusCode::FORBIDDEN, "NOT_A_MEMBER")
        );
    }
    let (status, _) = server.get("/rooms/999/messages", &an).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Vào hai lần cũng không sao
    let me = format!("/rooms/{room}/members/me");
    for _ in 0..2 {
        let res = server.request(Method::POST, &me, Some(&binh)).send().await;
        assert_eq!(res.unwrap().status(), StatusCode::NO_CONTENT);
    }
    let (status, _) = server.get(&format!("/rooms/{room}/messages"), &binh).await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test]
async fn history_uses_keyset_pagination(db: PgPool) {
    let server = TestServer::start(&db).await;
    let an = server.user("an").await;
    let room = server.room("Rust", &[&an]).await;
    for i in 1..=5 {
        sqlx::query("INSERT INTO messages (room_id, user_id, body) VALUES ($1, $2, $3)")
            .bind(room)
            .bind(an.id)
            .bind(format!("tin {i}"))
            .execute(&db)
            .await
            .unwrap();
    }
    let bodies = |page: &Value| -> Vec<String> {
        let items = page.as_array().unwrap();
        items
            .iter()
            .map(|m| m["body"].as_str().unwrap().into())
            .collect()
    };

    let path = format!("/rooms/{room}/messages?limit=2");
    let (_, first) = server.get(&path, &an).await;
    assert_eq!(bodies(&first), ["tin 5", "tin 4"]);

    let (_, second) = server
        .get(&format!("{path}&before={}", first[1]["id"]), &an)
        .await;
    assert_eq!(bodies(&second), ["tin 3", "tin 2"]);

    let (_, last) = server
        .get(&format!("{path}&before={}", second[1]["id"]), &an)
        .await;
    assert_eq!(bodies(&last), ["tin 1"]);
}

#[sqlx::test]
async fn upload_image(db: PgPool) {
    let server = TestServer::start(&db).await;
    let an = server.user("an").await;
    let binh = server.user("binh").await;
    let room = server.room("Rust", &[&an]).await;
    let mut socket = server.connect(room, &an).await;

    let (status, message) = server.upload(room, &an, PNG).await;
    assert_eq!(status, StatusCode::CREATED, "{message}");
    let url = message["image_url"].as_str().unwrap();
    assert!(url.starts_with("/uploads/") && url.ends_with(".png")); // không dùng tên của client

    // Người trong phòng thấy ngay, và tải được ảnh
    assert_eq!(socket.next_of("message").await["image_url"], url);
    let res = server.request(Method::GET, url, None).send().await.unwrap();
    assert_eq!(res.headers()["content-type"], "image/png");
    assert_eq!(res.headers()["x-content-type-options"], "nosniff");
    assert_eq!(res.bytes().await.unwrap(), PNG);

    let (status, body) = server.upload(room, &an, b"<script>").await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::UNSUPPORTED_MEDIA_TYPE, "UNSUPPORTED_IMAGE")
    );
    let (status, _) = server.upload(room, &binh, PNG).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = server.upload(room, &an, vec![0; 6 * 1024 * 1024]).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[sqlx::test]
async fn rejected_uploads_leave_no_files_behind(db: PgPool) {
    let server = TestServer::start(&db).await;
    let an = server.user("an").await;
    let room = server.room("Rust", &[&an]).await;

    let mut accepted = 0;
    for _ in 0..15 {
        if server.upload(room, &an, PNG).await.0 == StatusCode::CREATED {
            accepted += 1;
        }
    }
    assert!(accepted < 15, "phải có lần bị giới hạn tốc độ");
    let files = std::fs::read_dir(&server.state.settings.upload_dir).unwrap();
    assert_eq!(files.count(), accepted);
}

#[sqlx::test]
async fn operations_endpoints(db: PgPool) {
    let server = TestServer::start(&db).await;
    let an = server.user("an").await;
    server.get("/rooms/7/online", &an).await;

    for path in ["/", "/docs/", "/health", "/ready"] {
        let res = server.request(Method::GET, path, None).send().await;
        assert_eq!(res.unwrap().status(), StatusCode::OK, "{path}");
    }
    let res = server.request(Method::GET, "/metrics", None).send().await;
    let text = res.unwrap().text().await.unwrap();
    assert!(text.contains(r#"route="/rooms/{id}/online",status="404""#));

    server.state.lifecycle.shutdown.cancel();
}
