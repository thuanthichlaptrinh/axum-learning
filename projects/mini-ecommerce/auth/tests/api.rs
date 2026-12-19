use std::sync::Arc;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use serde_json::{Value, json};
use shop_auth::{
    AppState, app,
    token::{AUDIENCE, Claims, ISSUER, Signer},
};
use sqlx::PgPool;
use tower::ServiceExt;

fn test_app(db: PgPool) -> Router {
    let signer = Arc::new(Signer::from_seed(&"07".repeat(32)).unwrap());
    app(AppState { db, signer })
}

async fn send(app: &Router, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[sqlx::test]
async fn token_can_be_verified_with_the_public_key_only(db: PgPool) {
    let app = test_app(db);
    let account = json!({ "email": "an@example.com", "password": "matkhau123" });
    let (status, user) = send(&app, "POST", "/auth/register", account.clone()).await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, login) = send(&app, "POST", "/auth/login", account).await;
    assert_eq!(status, StatusCode::OK);

    // Từ đây đóng vai một service khác: chỉ có token và khoá công khai tải về
    let token = login["access_token"].as_str().unwrap();
    let (_, jwks) = send(&app, "GET", "/.well-known/jwks.json", Value::Null).await;
    let jwks: JwkSet = serde_json::from_value(jwks).unwrap();
    let jwk = jwks
        .find(&decode_header(token).unwrap().kid.unwrap())
        .unwrap();

    let mut validation = Validation::new(Algorithm::EdDSA);
    validation.set_issuer(&[ISSUER]);
    validation.set_audience(&[AUDIENCE]);
    let claims = decode::<Claims>(token, &DecodingKey::from_jwk(jwk).unwrap(), &validation)
        .unwrap()
        .claims;
    assert_eq!(claims.sub, user["id"].to_string());
}

#[sqlx::test]
async fn bad_accounts_are_rejected(db: PgPool) {
    let app = test_app(db);
    let account = |email: &str, password: &str| json!({ "email": email, "password": password });
    let register = async |body| send(&app, "POST", "/auth/register", body).await;
    let login = async |body| send(&app, "POST", "/auth/login", body).await;

    assert_eq!(
        register(account("an@x.vn", "matkhau123")).await.0,
        StatusCode::CREATED
    );
    assert_eq!(
        register(account("AN@x.vn", "matkhau123")).await.0,
        StatusCode::CONFLICT
    );
    for bad in [
        account("khong-phai-email", "matkhau123"),
        account("b@x.vn", "ngan"),
    ] {
        assert_eq!(register(bad).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }

    // Sai mật khẩu và không có tài khoản phải trả lời GIỐNG HỆT nhau
    let wrong_password = login(account("an@x.vn", "sai-mat-khau")).await;
    let no_account = login(account("ai-do@x.vn", "sai-mat-khau")).await;
    assert_eq!(wrong_password.0, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong_password, no_account);
}
