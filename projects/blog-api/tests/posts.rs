//! Bài viết: CRUD, quyền sửa/xoá, phân trang.

mod common;

use axum::http::{StatusCode, header};
use common::TestApp;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn create_and_get(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;

    let body = json!({ "title": " Học Axum từ đầu! ", "body": "Nội dung" });
    let res = app.send("POST", "/posts", Some(&an), Some(body)).await;
    assert_eq!(res.status, StatusCode::CREATED, "body: {}", res.body);
    assert_eq!(res.headers[header::LOCATION], "/posts/hoc-axum-tu-dau");
    assert_eq!(res.body["title"], "Học Axum từ đầu!");
    assert_eq!(res.body["author"], json!({ "id": an.id, "name": "An" }));

    // Ai cũng đọc được, không cần token
    let got = app.get("/posts/hoc-axum-tu-dau").await;
    assert_eq!(got.status, StatusCode::OK);
    assert_eq!(got.body, res.body);
}

#[sqlx::test]
async fn create_requires_login_and_valid_input(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;

    let body = json!({ "title": "A", "body": "B" });
    app.send("POST", "/posts", None, Some(body))
        .await
        .assert_error(StatusCode::UNAUTHORIZED, "UNAUTHORIZED");

    let blank = json!({ "title": "  ", "body": "B" });
    app.send("POST", "/posts", Some(&an), Some(blank))
        .await
        .assert_error(StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION_ERROR");
}

#[sqlx::test]
async fn same_title_gets_a_different_slug(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;

    let first = app.post(&an, "Trùng tên").await;
    let second = app.post(&an, "Trùng tên").await;
    assert_eq!(first, "trung-ten");
    assert_ne!(first, second);
    assert!(second.starts_with("trung-ten-"));
}

#[sqlx::test]
async fn missing_post_returns_404(db: PgPool) {
    let app = TestApp::new(db);
    app.get("/posts/khong-co")
        .await
        .assert_error(StatusCode::NOT_FOUND, "NOT_FOUND");
}

#[sqlx::test]
async fn author_can_update_only_given_fields(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;
    let slug = app.post(&an, "Tiêu đề cũ").await;
    let uri = format!("/posts/{slug}");

    let patch = json!({ "title": "Tiêu đề mới" });
    let res = app.send("PATCH", &uri, Some(&an), Some(patch)).await;
    assert_eq!(res.status, StatusCode::OK, "body: {}", res.body);
    assert_eq!(res.body["title"], "Tiêu đề mới");
    assert_eq!(res.body["body"], "Nội dung"); // giữ nguyên
    assert_eq!(res.body["slug"], slug.as_str()); // link cũ vẫn sống
    assert_ne!(res.body["updated_at"], res.body["created_at"]);
}

#[sqlx::test]
async fn only_the_author_can_update_or_delete(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;
    let binh = app.user("Binh").await;
    let uri = format!("/posts/{}", app.post(&an, "Bài của An").await);

    let patch = json!({ "title": "Bị sửa trộm" });
    app.send("PATCH", &uri, Some(&binh), Some(patch))
        .await
        .assert_error(StatusCode::FORBIDDEN, "FORBIDDEN");
    app.send("DELETE", &uri, Some(&binh), None)
        .await
        .assert_error(StatusCode::FORBIDDEN, "FORBIDDEN");
    app.send("DELETE", &uri, None, None)
        .await
        .assert_error(StatusCode::UNAUTHORIZED, "UNAUTHORIZED");

    // Bài vẫn nguyên vẹn
    assert_eq!(app.get(&uri).await.body["title"], "Bài của An");
}

#[sqlx::test]
async fn author_can_delete(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;
    let uri = format!("/posts/{}", app.post(&an, "Xoá tôi").await);

    let res = app.send("DELETE", &uri, Some(&an), None).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(app.get(&uri).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn list_is_paginated_newest_first(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;
    for i in 1..=12 {
        app.post(&an, &format!("Bài {i}")).await;
    }

    let res = app.get("/posts").await;
    assert_eq!(res.body["total"], 12);
    assert_eq!(res.body["page"], 1);
    assert_eq!(res.body["items"].as_array().unwrap().len(), 10);
    assert_eq!(res.body["items"][0]["title"], "Bài 12");

    let res = app.get("/posts?page=2&limit=10").await;
    let items = res.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[1]["title"], "Bài 1");

    let res = app.get("/posts?page=0&limit=9999").await;
    assert_eq!(res.body["page"], 1);
    assert_eq!(res.body["limit"], 100);

    // Trang rất xa không được làm tràn số
    let res = app.get("/posts?page=4294967295&limit=100").await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["items"], json!([]));

    app.get("/posts?page=abc")
        .await
        .assert_error(StatusCode::BAD_REQUEST, "INVALID_REQUEST");
}

#[sqlx::test]
async fn list_filters_by_author(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;
    let binh = app.user("Binh").await;
    app.post(&an, "Của An").await;
    app.post(&binh, "Của Bình").await;

    let res = app.get(&format!("/posts?author_id={}", binh.id)).await;
    assert_eq!(res.body["total"], 1);
    assert_eq!(res.body["items"][0]["title"], "Của Bình");
}
