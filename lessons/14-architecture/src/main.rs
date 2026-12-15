//! Chạy:  cargo run -p lesson-14-architecture
//! Test:  cargo test -p lesson-14-architecture      (phần chính, code nằm ở lib.rs)
//!
//! Thử:
//!   curl -i localhost:3000/quote -H 'content-type: application/json' -d '{"product_id":1,"quantity":10}'    (200, giảm 10%)
//!   curl -i localhost:3000/quote -H 'content-type: application/json' -d '{"product_id":9,"quantity":1}'     (404)
//!   curl -i localhost:3000/quote -H 'content-type: application/json' -d '{"product_id":1,"quantity":99}'    (409)

use std::{collections::HashMap, sync::Arc};

use lesson_14_architecture::{MemoryRepo, OrderService, Product, app};

#[tokio::main]
async fn main() {
    // Nơi DUY NHẤT biết kiểu cụ thể. Đổi sang Postgres thì chỉ sửa ở đây.
    let repo = MemoryRepo(HashMap::from([(
        1,
        Product {
            price: 5_000,
            stock: 20,
        },
    )]));
    let orders = OrderService::new(Arc::new(repo));

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app(orders)).await.unwrap();
}
