//! Bình luận: tạo, phân trang, quyền xoá.

mod common;

use axum::http::StatusCode;
use common::{TestApp, TestUser};
use serde_json::json;
use sqlx::PgPool;

/// Viết bình luận, trả về đường dẫn để xoá nó
async fn comment(app: &TestApp, user: &TestUser, slug: &str, body: &str) -> String {
    let res = app
        .send(
            "POST",
            &format!("/posts/{slug}/comments"),
            Some(user),
            Some(json!({ "body": body })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "body: {}", res.body);
    format!("/comments/{}", res.body["id"])
}

#[sqlx::test]
async fn comments_are_listed_oldest_first(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;
    let binh = app.user("Binh").await;
    let slug = app.post(&an, "Bài viết").await;
    let other = app.post(&an, "Bài khác").await;

    comment(&app, &binh, &slug, "Một").await;
    comment(&app, &an, &slug, "Hai").await;
    comment(&app, &an, &other, "Không liên quan").await;

    let res = app.get(&format!("/posts/{slug}/comments?limit=1")).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["total"], 2); // chỉ đếm bình luận của bài này
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(res.body["items"][0]["body"], "Một");
    assert_eq!(res.body["items"][0]["author"]["name"], "Binh");
}

#[sqlx::test]
async fn commenting_needs_login_content_and_an_existing_post(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;
    let uri = format!("/posts/{}/comments", app.post(&an, "Bài viết").await);
    let body = || Some(json!({ "body": "Chào" }));

    app.send("POST", &uri, None, body())
        .await
        .assert_error(StatusCode::UNAUTHORIZED, "UNAUTHORIZED");
    app.send("POST", &uri, Some(&an), Some(json!({ "body": " " })))
        .await
        .assert_error(StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION_ERROR");
    app.send("POST", "/posts/khong-co/comments", Some(&an), body())
        .await
        .assert_error(StatusCode::NOT_FOUND, "NOT_FOUND");
    app.get("/posts/khong-co/comments")
        .await
        .assert_error(StatusCode::NOT_FOUND, "NOT_FOUND");
}

#[sqlx::test]
async fn comment_author_and_post_author_can_delete(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await; // tác giả bài viết
    let binh = app.user("Binh").await; // người bình luận
    let chi = app.user("Chi").await; // người ngoài
    let slug = app.post(&an, "Bài viết").await;
    let first = comment(&app, &binh, &slug, "Một").await;
    let second = comment(&app, &binh, &slug, "Hai").await;

    app.send("DELETE", &first, Some(&chi), None)
        .await
        .assert_error(StatusCode::FORBIDDEN, "FORBIDDEN");

    let res = app.send("DELETE", &first, Some(&binh), None).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let res = app.send("DELETE", &second, Some(&an), None).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);

    app.send("DELETE", &first, Some(&binh), None)
        .await
        .assert_error(StatusCode::NOT_FOUND, "NOT_FOUND");
}

#[sqlx::test]
async fn deleting_a_post_deletes_its_comments(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;
    let slug = app.post(&an, "Bài viết").await;
    let uri = comment(&app, &an, &slug, "Một").await;

    app.send("DELETE", &format!("/posts/{slug}"), Some(&an), None)
        .await;
    app.send("DELETE", &uri, Some(&an), None)
        .await
        .assert_error(StatusCode::NOT_FOUND, "NOT_FOUND");
}
