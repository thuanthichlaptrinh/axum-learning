//! Service order: giữ hàng, thu tiền, báo tin. Chia theo kiến trúc hexagonal (ports & adapters):
//!
//! ```text
//!  adapters (vào)         lõi                          adapters (ra)
//!  http.rs ─────► application.rs ──► domain.rs    ┌──► postgres.rs
//!  worker.rs ───►      │                          │
//!                      └── trait PaymentGateway ──┴──► payment_grpc.rs
//! ```
//!
//! Lõi không biết HTTP hay gRPC là gì. Vì sao Postgres không đứng sau một trait?
//! Xem docs/adr/0004-hexagonal-vua-du.md

pub mod adapters;
pub mod application;
pub mod domain;

use std::sync::Arc;

use sqlx::PgPool;

use crate::{adapters::auth::TokenVerifier, application::PaymentGateway};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub payments: Arc<dyn PaymentGateway>,
    pub tokens: Arc<TokenVerifier>,
}
