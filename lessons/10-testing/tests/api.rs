//! Integration test: gọi cả Router nhưng không mở cổng mạng.
//! Mỗi test theo 3 bước: chuẩn bị → gọi → kiểm tra (Arrange, Act, Assert).

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use lesson_10_testing::{AppState, Clock, app};
use serde_json::{Value, json};
use tower::ServiceExt; // thêm hàm .oneshot() cho Router

// ---------- Đồ giả và helper ----------

/// Đồng hồ giả: luôn trả về giờ mình chọn
struct FakeClock(u8);

impl Clock for FakeClock {
    fn hour(&self) -> u8 {
        self.0
    }
}

/// Mỗi test dựng app riêng, nên các test không ảnh hưởng nhau dù chạy song song
fn app_at(hour: u8) -> Router {
    app(AppState::new(FakeClock(hour)))
}

async fn send(app: &Router, req: Request<Body>) -> (StatusCode, String) {
    // oneshot tiêu thụ router nên phải clone. Clone rẻ và vẫn dùng chung state.
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

fn get(uri: &str) -> Request<Body> {
    Request::builder().uri(uri).body(Body::empty()).unwrap()
}

fn post_json(uri: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

// ---------- Test ----------

#[tokio::test]
async fn greet_uses_the_clock() {
    let (status, body) = send(&app_at(8), get("/greet/An")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "Chào buổi sáng, An");

    let (_, body) = send(&app_at(20), get("/greet/An")).await;
    assert_eq!(body, "Chào buổi tối, An");
}

#[tokio::test]
async fn added_note_appears_in_list() {
    let app = app_at(8);

    let (status, _) = send(&app, post_json("/notes", json!({ "text": "Học test" }))).await;
    assert_eq!(status, StatusCode::CREATED);

    let (_, body) = send(&app, get("/notes")).await;
    let notes: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(notes, json!([{ "text": "Học test" }]));
}

// Test cả trường hợp lỗi, không chỉ trường hợp đẹp
#[tokio::test]
async fn empty_note_is_rejected_and_not_saved() {
    let app = app_at(8);

    let (status, _) = send(&app, post_json("/notes", json!({ "text": "  " }))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (_, body) = send(&app, get("/notes")).await;
    assert_eq!(body, "[]");
}

#[tokio::test]
async fn wrong_method_returns_405() {
    let req = Request::builder()
        .method("DELETE")
        .uri("/notes")
        .body(Body::empty())
        .unwrap();
    let (status, _) = send(&app_at(8), req).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}

// BÀI TẬP:
// 1. Sửa `12..=17` thành `13..=17` trong lib.rs, chạy test và đọc thông báo lỗi. Rồi sửa lại.
// 2. Viết test: POST /notes thiếu field `text` phải trả 422.
// 3. Thêm DELETE /notes (xoá hết). Viết test TRƯỚC, thấy đỏ, rồi mới viết code cho xanh (TDD).
