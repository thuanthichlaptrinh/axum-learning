//! Đăng ký, đăng nhập, /me, và các thứ chung của app.
//! `#[sqlx::test]` tạo một database riêng cho từng test, chạy migration, rồi xoá khi test xanh.

mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use chrono::Duration;
use common::{TestApp, TestUser, jwt};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn register_login_me(db: PgPool) {
    let app = TestApp::new(db);

    let res = app
        .send(
            "POST",
            "/auth/register",
            None,
            Some(json!({ "email": "An@Example.com", "name": " An ", "password": "matkhau123" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "body: {}", res.body);
    assert_eq!(res.body["email"], "an@example.com"); // đổi sang chữ thường
    assert_eq!(res.body["name"], "An"); // cắt khoảng trắng
    assert!(res.body.get("password_hash").is_none());

    let res = app
        .send(
            "POST",
            "/auth/login",
            None,
            Some(json!({ "email": "AN@example.com", "password": "matkhau123" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "body: {}", res.body);
    assert_eq!(res.body["token_type"], "Bearer");
    let user = TestUser {
        id: 0, // không dùng tới
        token: res.body["access_token"].as_str().unwrap().to_string(),
    };

    let res = app.send("GET", "/me", Some(&user), None).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["email"], "an@example.com");
}

#[sqlx::test]
async fn register_duplicate_email_returns_409(db: PgPool) {
    let app = TestApp::new(db);
    app.user("An").await;

    // Khác chữ hoa/thường vẫn là trùng
    let body = json!({ "email": "AN@EXAMPLE.COM", "name": "An", "password": "matkhau123" });
    let res = app.send("POST", "/auth/register", None, Some(body)).await;
    res.assert_error(StatusCode::CONFLICT, "CONFLICT");
}

#[sqlx::test]
async fn register_reports_every_invalid_field(db: PgPool) {
    let app = TestApp::new(db);
    let body = json!({ "email": "sai", "name": "  ", "password": "123" });
    let res = app.send("POST", "/auth/register", None, Some(body)).await;

    res.assert_error(StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION_ERROR");
    assert_eq!(
        res.body["error"]["fields"],
        json!({
            "email": ["Email không hợp lệ"],
            "name": ["Không được để trống"],
            "password": ["Mật khẩu từ 8 đến 128 ký tự"],
        })
    );
}

#[sqlx::test]
async fn wrong_email_and_wrong_password_look_the_same(db: PgPool) {
    let app = TestApp::new(db);
    let account = json!({ "email": "an@example.com", "name": "An", "password": "matkhau123" });
    app.send("POST", "/auth/register", None, Some(account))
        .await;

    let wrong_password = json!({ "email": "an@example.com", "password": "saimatkhau" });
    let wrong_email = json!({ "email": "khongco@example.com", "password": "matkhau123" });

    let a = app
        .send("POST", "/auth/login", None, Some(wrong_password))
        .await;
    let b = app
        .send("POST", "/auth/login", None, Some(wrong_email))
        .await;
    a.assert_error(StatusCode::UNAUTHORIZED, "INVALID_CREDENTIALS");
    assert_eq!(a.status, b.status);
    assert_eq!(a.body, b.body);
}

#[sqlx::test]
async fn me_requires_a_valid_token(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;

    let res = app.get("/me").await;
    res.assert_error(StatusCode::UNAUTHORIZED, "UNAUTHORIZED");

    let expired = TestUser {
        id: an.id,
        token: jwt(Duration::hours(-1)).sign(an.id).unwrap(),
    };
    let res = app.send("GET", "/me", Some(&expired), None).await;
    res.assert_error(StatusCode::UNAUTHORIZED, "UNAUTHORIZED");
}

#[sqlx::test]
async fn token_of_missing_user_returns_401(db: PgPool) {
    let app = TestApp::new(db);
    let ghost = TestUser {
        id: 999,
        token: jwt(Duration::minutes(5)).sign(999).unwrap(),
    };
    let res = app.send("GET", "/me", Some(&ghost), None).await;
    res.assert_error(StatusCode::UNAUTHORIZED, "UNAUTHORIZED");
}

#[sqlx::test]
async fn update_me_changes_name(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;

    let res = app
        .send("PATCH", "/me", Some(&an), Some(json!({ "name": "An Mới" })))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["name"], "An Mới");
}

#[sqlx::test]
async fn public_profile_hides_email(db: PgPool) {
    let app = TestApp::new(db);
    let an = app.user("An").await;

    let res = app.get(&format!("/users/{}", an.id)).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["name"], "An");
    assert!(res.body.get("email").is_none());

    app.get("/users/999")
        .await
        .assert_error(StatusCode::NOT_FOUND, "NOT_FOUND");
    app.get("/users/abc")
        .await
        .assert_error(StatusCode::BAD_REQUEST, "INVALID_REQUEST");
}

// ---------- Những thứ chung của app ----------

#[sqlx::test]
async fn health_ready_and_docs(db: PgPool) {
    let app = TestApp::new(db.clone());
    assert_eq!(app.get("/health").await.status, StatusCode::OK);
    assert_eq!(app.get("/ready").await.status, StatusCode::OK);

    let spec = app.get("/api-docs/openapi.json").await;
    assert_eq!(spec.status, StatusCode::OK);
    assert!(spec.body["paths"]["/posts/{slug}"]["patch"].is_object());

    db.close().await; // giả lập mất database
    assert_eq!(app.get("/health").await.status, StatusCode::OK);
    assert_eq!(
        app.get("/ready").await.status,
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[sqlx::test]
async fn internal_errors_do_not_leak_details(db: PgPool) {
    let app = TestApp::new(db.clone());
    db.close().await;

    let res = app.get("/posts").await;
    res.assert_error(StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR");
    assert_eq!(res.body["error"]["message"], "Lỗi hệ thống");
}

#[sqlx::test]
async fn unknown_route_returns_json_404_with_request_id(db: PgPool) {
    let res = TestApp::new(db).get("/khong-co").await;
    res.assert_error(StatusCode::NOT_FOUND, "NOT_FOUND");
    assert!(res.headers.contains_key("x-request-id"));
}

#[sqlx::test]
async fn malformed_and_oversized_bodies_return_json_errors(db: PgPool) {
    let app = TestApp::new(db);
    let login = |body: String| {
        Request::builder()
            .method("POST")
            .uri("/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .unwrap()
    };

    let res = app.send_raw(login("{ sai".into())).await;
    res.assert_error(StatusCode::BAD_REQUEST, "INVALID_REQUEST");

    let huge = json!({ "email": "a", "password": "x".repeat(300 * 1024) });
    let res = app.send_raw(login(huge.to_string())).await;
    res.assert_error(StatusCode::PAYLOAD_TOO_LARGE, "INVALID_REQUEST");
}
