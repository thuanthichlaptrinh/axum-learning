//! Helper dùng chung cho các file test.
//! Đặt ở common/mod.rs (không phải common.rs) để cargo không coi nó là một file test.
#![allow(dead_code)] // mỗi file test chỉ dùng một phần helper

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
};
use blog_api::{AppState, app, auth::jwt::JwtKeys, repositories::users};
use chrono::Duration;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const TEST_SECRET: &str = "secret-chi-dung-trong-test-123456789";

pub struct TestApp {
    router: Router,
    state: AppState,
}

pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
}

impl TestResponse {
    /// Kiểm tra status và mã lỗi cùng lúc
    #[track_caller] // báo lỗi tại dòng gọi hàm này, không phải tại đây
    pub fn assert_error(&self, status: StatusCode, code: &str) {
        assert_eq!(self.status, status, "body: {}", self.body);
        assert_eq!(self.body["error"]["code"], code);
    }
}

/// User có sẵn trong DB, kèm token để gọi API
pub struct TestUser {
    pub id: i64,
    pub token: String,
}

impl TestApp {
    pub fn new(db: PgPool) -> Self {
        let state = AppState {
            db,
            jwt: jwt(Duration::minutes(5)),
        };
        Self {
            router: app(state.clone(), vec![]),
            state,
        }
    }

    /// Tạo user thẳng trong DB, bỏ qua bước hash mật khẩu cho nhanh.
    /// Luồng đăng ký thật đã có test riêng ở tests/auth.rs.
    pub async fn user(&self, name: &str) -> TestUser {
        let email = format!("{name}@example.com").to_lowercase();
        let user = users::insert(&self.state.db, &email, name, "khong-phai-hash")
            .await
            .unwrap();
        TestUser {
            id: user.id,
            token: self.state.jwt.sign(user.id).unwrap(),
        }
    }

    /// Viết một bài, trả về slug
    pub async fn post(&self, author: &TestUser, title: &str) -> String {
        let res = self
            .send(
                "POST",
                "/posts",
                Some(author),
                Some(json!({ "title": title, "body": "Nội dung" })),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "body: {}", res.body);
        res.body["slug"].as_str().unwrap().to_string()
    }

    pub async fn get(&self, uri: &str) -> TestResponse {
        self.send("GET", uri, None, None).await
    }

    pub async fn send(
        &self,
        method: &str,
        uri: &str,
        user: Option<&TestUser>,
        body: Option<Value>,
    ) -> TestResponse {
        let mut req = Request::builder().method(method).uri(uri);
        if let Some(user) = user {
            req = req.header(header::AUTHORIZATION, format!("Bearer {}", user.token));
        }
        let req = match body {
            Some(json) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json.to_string())),
            None => req.body(Body::empty()),
        };
        self.send_raw(req.unwrap()).await
    }

    pub async fn send_raw(&self, req: Request<Body>) -> TestResponse {
        let res = self.router.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
        TestResponse {
            status,
            headers,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }
}

pub fn jwt(ttl: Duration) -> JwtKeys {
    JwtKeys::new(TEST_SECRET, ttl).unwrap()
}
