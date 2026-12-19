//! ADAPTER phía vào: đổi HTTP/JSON thành lời gọi use case, đổi kết quả thành status code.

use axum::{
    Json, Router,
    extract::{FromRequestParts, Path, State},
    http::{StatusCode, request::Parts},
    routing::get,
};
use serde::Deserialize;
use shop_common::error::{ApiError, ApiJson};
use uuid::Uuid;

use crate::{
    AppState,
    adapters::{
        auth::CurrentUser,
        postgres::{self, Order, Product},
    },
    application::{self, OrderError},
    domain::{Cart, CartError, Line, OrderStatus},
};

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/products", get(products))
        .route("/orders", get(list).post(place))
        .route("/orders/{id}", get(show))
        .with_state(state)
}

async fn products(State(state): State<AppState>) -> Result<Json<Vec<Product>>, ApiError> {
    Ok(Json(postgres::list_products(&state.db).await?))
}

#[derive(Deserialize)]
struct PlaceOrder {
    items: Vec<Line>,
    card_token: String,
}

/// - 201: đã có kết quả cuối cùng, xem `status` là `paid` hay `cancelled`
/// - 202: đã nhận đơn nhưng thanh toán chưa rõ. Hỏi lại GET /orders/{id} sau.
async fn place(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    IdempotencyKey(key): IdempotencyKey,
    ApiJson(input): ApiJson<PlaceOrder>,
) -> Result<(StatusCode, Json<Order>), ApiError> {
    if input.card_token.is_empty() || input.card_token.len() > 100 {
        return Err(ApiError::invalid("card_token phải dài 1 đến 100 ký tự"));
    }
    let cart = Cart::new(input.items)?;
    let order = application::place_order(&state, user_id, &key, &cart, &input.card_token).await?;
    let status = match order.status {
        OrderStatus::Pending => StatusCode::ACCEPTED,
        OrderStatus::Paid | OrderStatus::Cancelled => StatusCode::CREATED,
    };
    Ok((status, Json(order)))
}

async fn list(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<Order>>, ApiError> {
    Ok(Json(postgres::list_orders(&state.db, user_id).await?))
}

/// Đơn của người khác cũng trả 404, không phải 403: đừng tiết lộ là đơn đó có tồn tại
async fn show(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Order>, ApiError> {
    postgres::find_order(&state.db, user_id, id)
        .await?
        .map(Json)
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::NOT_FOUND,
                "NOT_FOUND",
                "Không tìm thấy đơn hàng",
            )
        })
}

/// Client tự sinh một mã cho MỖI LẦN BẤM MUA, và gửi lại đúng mã đó khi thử lại.
struct IdempotencyKey(String);

impl<S: Sync> FromRequestParts<S> for IdempotencyKey {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, ApiError> {
        parts
            .headers
            .get("idempotency-key")
            .and_then(|v| v.to_str().ok())
            .filter(|key| (8..=100).contains(&key.len()))
            .map(|key| Self(key.to_owned()))
            .ok_or_else(|| {
                ApiError::new(
                    StatusCode::BAD_REQUEST,
                    "IDEMPOTENCY_KEY_REQUIRED",
                    "Cần header Idempotency-Key dài 8 đến 100 ký tự, ví dụ một UUID",
                )
            })
    }
}

impl From<CartError> for ApiError {
    fn from(e: CartError) -> Self {
        Self::invalid(e.to_string())
    }
}

impl From<OrderError> for ApiError {
    fn from(e: OrderError) -> Self {
        let (status, code) = match &e {
            OrderError::NoSuchProduct(_) => (StatusCode::UNPROCESSABLE_ENTITY, "NO_SUCH_PRODUCT"),
            OrderError::OutOfStock(_) => (StatusCode::CONFLICT, "OUT_OF_STOCK"),
            OrderError::KeyReused => (StatusCode::UNPROCESSABLE_ENTITY, "IDEMPOTENCY_KEY_REUSED"),
            OrderError::Database(_) => return Self::internal(e),
        };
        Self::new(status, code, e.to_string())
    }
}
