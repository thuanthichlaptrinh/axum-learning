//! Integration test: gọi Router trực tiếp bằng `oneshot`, không cần mở cổng mạng.
//! Chạy: cargo test -p todo-api

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
};
use serde_json::{Value, json};
use todo_api::{AppState, app};
use tower::ServiceExt; // cho .oneshot()

// ---------- Helper ----------

struct TestResponse {
    status: StatusCode,
    headers: HeaderMap,
    body: Value,
}

fn new_app() -> Router {
    app(AppState::new())
}

async fn send(app: &Router, req: Request<Body>) -> TestResponse {
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    // Body rỗng hoặc không phải JSON → Null
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    TestResponse {
        status,
        headers,
        body,
    }
}

fn get(uri: &str) -> Request<Body> {
    Request::builder().uri(uri).body(Body::empty()).unwrap()
}

fn delete(uri: &str) -> Request<Body> {
    Request::builder()
        .method("DELETE")
        .uri(uri)
        .body(Body::empty())
        .unwrap()
}

fn json_req(method: &str, uri: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

async fn create_todo(app: &Router, title: &str) -> Value {
    let res = send(app, json_req("POST", "/todos", json!({ "title": title }))).await;
    assert_eq!(res.status, StatusCode::CREATED);
    res.body
}

// ---------- Health và fallback ----------

#[tokio::test]
async fn health_returns_ok() {
    let res = send(&new_app(), get("/health")).await;
    assert_eq!(res.status, StatusCode::OK);
}

#[tokio::test]
async fn unknown_route_returns_json_404() {
    let res = send(&new_app(), get("/khong-ton-tai")).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.body["error"]["code"], "NOT_FOUND");
}

// ---------- Create ----------

#[tokio::test]
async fn create_returns_201_with_location() {
    let app = new_app();
    let res = send(
        &app,
        json_req("POST", "/todos", json!({ "title": "  Học Axum  " })),
    )
    .await;

    assert_eq!(res.status, StatusCode::CREATED);
    assert_eq!(res.headers[header::LOCATION], "/todos/1");
    assert_eq!(res.body["id"], 1);
    assert_eq!(res.body["title"], "Học Axum"); // đã trim
    assert_eq!(res.body["completed"], false);
}

#[tokio::test]
async fn create_with_empty_title_returns_422() {
    let res = send(
        &new_app(),
        json_req("POST", "/todos", json!({ "title": "   " })),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["code"], "VALIDATION_ERROR");
}

#[tokio::test]
async fn create_with_too_long_title_returns_422() {
    let title = "a".repeat(201);
    let res = send(
        &new_app(),
        json_req("POST", "/todos", json!({ "title": title })),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn create_with_missing_field_returns_422_json() {
    let res = send(&new_app(), json_req("POST", "/todos", json!({}))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["code"], "INVALID_REQUEST");
}

#[tokio::test]
async fn create_with_invalid_json_returns_400_json() {
    let req = Request::builder()
        .method("POST")
        .uri("/todos")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{ không phải json"))
        .unwrap();
    let res = send(&new_app(), req).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(res.body["error"]["code"], "INVALID_REQUEST");
}

#[tokio::test]
async fn create_without_content_type_returns_415() {
    let req = Request::builder()
        .method("POST")
        .uri("/todos")
        .body(Body::from(r#"{"title":"x"}"#))
        .unwrap();
    let res = send(&new_app(), req).await;
    assert_eq!(res.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

// ---------- Read ----------

#[tokio::test]
async fn get_existing_todo() {
    let app = new_app();
    create_todo(&app, "Một").await;

    let res = send(&app, get("/todos/1")).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["title"], "Một");
}

#[tokio::test]
async fn get_missing_todo_returns_404() {
    let res = send(&new_app(), get("/todos/999")).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.body["error"]["code"], "NOT_FOUND");
}

#[tokio::test]
async fn get_with_invalid_id_returns_400_json() {
    let res = send(&new_app(), get("/todos/abc")).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(res.body["error"]["code"], "INVALID_REQUEST");
}

// ---------- List: phân trang và lọc ----------

#[tokio::test]
async fn list_is_paginated() {
    let app = new_app();
    for i in 1..=15 {
        create_todo(&app, &format!("Todo {i}")).await;
    }

    let res = send(&app, get("/todos")).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["total"], 15);
    assert_eq!(res.body["page"], 1);
    assert_eq!(res.body["limit"], 10);
    assert_eq!(res.body["items"].as_array().unwrap().len(), 10);

    let res = send(&app, get("/todos?page=2&limit=10")).await;
    let items = res.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 5);
    assert_eq!(items[0]["id"], 11);
}

#[tokio::test]
async fn list_limit_is_clamped() {
    let app = new_app();
    let res = send(&app, get("/todos?limit=1000")).await;
    assert_eq!(res.body["limit"], 100);

    let res = send(&app, get("/todos?page=0&limit=0")).await;
    assert_eq!(res.body["page"], 1);
    assert_eq!(res.body["limit"], 1);
}

#[tokio::test]
async fn list_filters_by_completed() {
    let app = new_app();
    create_todo(&app, "A").await;
    create_todo(&app, "B").await;
    send(
        &app,
        json_req("PATCH", "/todos/2", json!({ "completed": true })),
    )
    .await;

    let res = send(&app, get("/todos?completed=true")).await;
    assert_eq!(res.body["total"], 1);
    assert_eq!(res.body["items"][0]["id"], 2);

    let res = send(&app, get("/todos?completed=false")).await;
    assert_eq!(res.body["total"], 1);
    assert_eq!(res.body["items"][0]["id"], 1);
}

#[tokio::test]
async fn list_with_invalid_query_returns_400() {
    let res = send(&new_app(), get("/todos?completed=abc")).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(res.body["error"]["code"], "INVALID_REQUEST");
}

// ---------- Update ----------

#[tokio::test]
async fn patch_updates_only_given_fields() {
    let app = new_app();
    create_todo(&app, "Cũ").await;

    let res = send(
        &app,
        json_req("PATCH", "/todos/1", json!({ "completed": true })),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["title"], "Cũ");
    assert_eq!(res.body["completed"], true);

    let res = send(
        &app,
        json_req("PATCH", "/todos/1", json!({ "title": "Mới" })),
    )
    .await;
    assert_eq!(res.body["title"], "Mới");
    assert_eq!(res.body["completed"], true);
}

#[tokio::test]
async fn patch_missing_todo_returns_404() {
    let res = send(
        &new_app(),
        json_req("PATCH", "/todos/9", json!({ "completed": true })),
    )
    .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn patch_with_empty_title_returns_422() {
    let app = new_app();
    create_todo(&app, "A").await;
    let res = send(&app, json_req("PATCH", "/todos/1", json!({ "title": "" }))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
}

// ---------- Delete ----------

#[tokio::test]
async fn delete_then_get_returns_404() {
    let app = new_app();
    create_todo(&app, "Xoá tôi").await;

    let res = send(&app, delete("/todos/1")).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);

    let res = send(&app, get("/todos/1")).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    let res = send(&app, delete("/todos/1")).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
}
