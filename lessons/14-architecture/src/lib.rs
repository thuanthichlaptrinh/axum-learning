//! Bài 14: Chia tầng và Dependency Injection bằng trait.
//! Xem docs/axum-docs/12-production.md (Kiến trúc phân tầng) và 10-testing.md (Mock).
//!
//!   routes  →  OrderService  →  trait ProductRepo  ←  MemoryRepo (chạy thật)
//!   (HTTP)     (nghiệp vụ)      (bản hợp đồng)     ←  FakeRepo   (trong test)
//!
//! Service chỉ biết "có thứ gì đó tìm được sản phẩm", không biết đó là Postgres hay HashMap.
//! Nhờ vậy test được nghiệp vụ mà không cần database, kể cả tình huống "database chết".

use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

// ---------- Tầng dữ liệu ----------

#[derive(Debug, Clone)]
pub struct Product {
    pub price: u64,
    pub stock: u32,
}

#[derive(Debug, thiserror::Error)]
#[error("kho dữ liệu lỗi: {0}")]
pub struct RepoError(pub String);

/// Bản hợp đồng. `#[async_trait]` cần thiết vì `dyn Trait` chưa hỗ trợ async fn trực tiếp.
/// Send + Sync: dùng chung được giữa nhiều thread (Axum bắt buộc).
#[async_trait]
pub trait ProductRepo: Send + Sync {
    async fn find(&self, id: u64) -> Result<Option<Product>, RepoError>;
}

/// Bản chạy thật. Trong dự án thật đây sẽ là PgProductRepo { db: PgPool }.
pub struct MemoryRepo(pub HashMap<u64, Product>);

#[async_trait]
impl ProductRepo for MemoryRepo {
    async fn find(&self, id: u64) -> Result<Option<Product>, RepoError> {
        Ok(self.0.get(&id).cloned())
    }
}

// ---------- Tầng nghiệp vụ: không có HTTP, không có SQL ----------

#[derive(Debug, thiserror::Error)]
pub enum OrderError {
    #[error("Không có sản phẩm {0}")]
    ProductNotFound(u64),
    #[error("Chỉ còn {0} sản phẩm")]
    OutOfStock(u32),
    #[error("Số lượng phải lớn hơn 0")]
    InvalidQuantity,
    #[error(transparent)]
    Repo(#[from] RepoError),
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Quote {
    pub total: u64,
    pub discount: u64,
}

#[derive(Clone)]
pub struct OrderService {
    products: Arc<dyn ProductRepo>, // dyn: kiểu cụ thể được quyết định lúc chạy
}

impl OrderService {
    /// "Tiêm" phụ thuộc từ ngoài vào, thay vì tự tạo bên trong
    pub fn new(products: Arc<dyn ProductRepo>) -> Self {
        Self { products }
    }

    /// Quy tắc: mua từ 10 cái trở lên giảm 10%
    pub async fn quote(&self, product_id: u64, quantity: u32) -> Result<Quote, OrderError> {
        if quantity == 0 {
            return Err(OrderError::InvalidQuantity);
        }
        let product = self
            .products
            .find(product_id)
            .await?
            .ok_or(OrderError::ProductNotFound(product_id))?;
        if quantity > product.stock {
            return Err(OrderError::OutOfStock(product.stock));
        }

        let subtotal = product.price * u64::from(quantity);
        let discount = if quantity >= 10 { subtotal / 10 } else { 0 };
        Ok(Quote {
            total: subtotal - discount,
            discount,
        })
    }
}

// ---------- Tầng HTTP: chỉ phiên dịch HTTP ↔ nghiệp vụ ----------

#[derive(Deserialize)]
struct QuoteInput {
    product_id: u64,
    quantity: u32,
}

/// Lỗi nghiệp vụ được đổi sang status Ở ĐÂY, service không cần biết 404 hay 409 là gì
impl IntoResponse for OrderError {
    fn into_response(self) -> Response {
        let status = match self {
            Self::ProductNotFound(_) => StatusCode::NOT_FOUND,
            Self::OutOfStock(_) => StatusCode::CONFLICT,
            Self::InvalidQuantity => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Repo(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        let message = if status.is_server_error() {
            eprintln!("{self}");
            "Lỗi hệ thống".to_string()
        } else {
            self.to_string()
        };
        (status, Json(json!({ "error": { "message": message } }))).into_response()
    }
}

async fn quote(
    State(orders): State<OrderService>,
    Json(input): Json<QuoteInput>,
) -> Result<Json<Quote>, OrderError> {
    Ok(Json(orders.quote(input.product_id, input.quantity).await?))
}

pub fn app(orders: OrderService) -> Router {
    Router::new()
        .route("/quote", post(quote))
        .with_state(orders)
}

// ---------- Test nghiệp vụ với repo giả ----------

#[cfg(test)]
mod tests {
    use super::*;

    /// Trả về đúng thứ mà test yêu cầu, kể cả lỗi
    struct FakeRepo(Result<Option<Product>, &'static str>);

    #[async_trait]
    impl ProductRepo for FakeRepo {
        async fn find(&self, _: u64) -> Result<Option<Product>, RepoError> {
            self.0.clone().map_err(|e| RepoError(e.into()))
        }
    }

    fn service(result: Result<Option<Product>, &'static str>) -> OrderService {
        OrderService::new(Arc::new(FakeRepo(result)))
    }

    fn pen() -> Product {
        Product {
            price: 1_000,
            stock: 20,
        }
    }

    #[tokio::test]
    async fn discount_starts_at_ten_items() {
        let orders = service(Ok(Some(pen())));
        let nine = orders.quote(1, 9).await.unwrap();
        let ten = orders.quote(1, 10).await.unwrap();
        assert_eq!((nine.total, nine.discount), (9_000, 0));
        assert_eq!((ten.total, ten.discount), (9_000, 1_000));
    }

    #[tokio::test]
    async fn rejects_bad_orders() {
        let orders = service(Ok(Some(pen())));
        assert!(matches!(
            orders.quote(1, 0).await,
            Err(OrderError::InvalidQuantity)
        ));
        assert!(matches!(
            orders.quote(1, 21).await,
            Err(OrderError::OutOfStock(20))
        ));
        assert!(matches!(
            service(Ok(None)).quote(7, 1).await,
            Err(OrderError::ProductNotFound(7))
        ));
    }

    /// Với database thật, tình huống này rất khó dựng. Với repo giả chỉ mất một dòng.
    #[tokio::test]
    async fn database_failure_becomes_500_without_details() {
        let res = service(Err("mất kết nối tới 10.0.0.5"))
            .quote(1, 1)
            .await
            .unwrap_err()
            .into_response();
        assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body = axum::body::to_bytes(res.into_body(), 1024).await.unwrap();
        assert!(!String::from_utf8_lossy(&body).contains("10.0.0.5"));
    }
}

// BÀI TẬP:
// 1. Thêm trait `Discount { fn percent(&self, quantity: u32) -> u64; }` và tiêm vào OrderService,
//    để đổi chính sách giảm giá mà không sửa service.
// 2. Đổi `Arc<dyn ProductRepo>` thành generic `OrderService<R: ProductRepo>`.
//    Được gì (nhanh hơn một chút), mất gì (kiểu R lan ra khắp nơi)?
// 3. Viết PgProductRepo dùng SQLx như bài 08. Service và test có phải sửa dòng nào không?
