//! Bài 18: gRPC với Tonic. Hai service nói chuyện với nhau bằng hợp đồng .proto.
//! Xem docs/axum-docs/15-grpc.md
//!
//!   curl ──HTTP/JSON──► gateway (Axum, cổng 3000) ──gRPC──► inventory (Tonic, cổng 50051)
//!
//! Thực tế đây là hai chương trình riêng. Ở đây chạy chung một tiến trình cho dễ thử.
//!
//! Chạy:  cargo run -p lesson-18-grpc
//! Thử:
//!   curl -i localhost:3000/stock/1        (200)
//!   curl -i localhost:3000/stock/99       (404, đổi từ gRPC NOT_FOUND)
//!   curl -i localhost:3000/stock/0        (400, đổi từ gRPC INVALID_ARGUMENT)
//!   curl -i localhost:3000/stock/13       (504: sản phẩm này cố tình trả lời chậm, quá deadline)
//!   curl -N localhost:3000/stock/1/watch  (stream: mỗi nửa giây một dòng)
//! Test:  cargo test -p lesson-18-grpc

use std::{collections::HashMap, time::Duration};

use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::{Value, json};
use tokio::{net::TcpListener, time::sleep};
use tokio_stream::{Stream, StreamExt, wrappers::TcpListenerStream};
use tonic::{
    Code, Request, Status,
    transport::{Channel, Endpoint, Server},
};

/// Code sinh ra từ proto/inventory.proto. Muốn đọc: tìm file lesson.inventory.v1.rs trong target/
mod pb {
    tonic::include_proto!("lesson.inventory.v1");
}
use pb::{
    GetStockRequest, Stock,
    inventory_client::InventoryClient,
    inventory_server::{Inventory, InventoryServer},
};

// ============================================================
// Phần 1: server gRPC. Implement trait mà build.rs đã sinh ra
// ============================================================

struct InventoryService {
    stock: HashMap<i64, i32>,
}

impl InventoryService {
    fn find(&self, product_id: i64) -> Result<Stock, Status> {
        if product_id <= 0 {
            return Err(Status::invalid_argument("product_id phải lớn hơn 0"));
        }
        // Status của gRPC tương đương StatusCode của HTTP, nhưng là một bộ mã khác
        let quantity = *self
            .stock
            .get(&product_id)
            .ok_or_else(|| Status::not_found(format!("không có sản phẩm {product_id}")))?;
        Ok(Stock {
            product_id,
            quantity,
        })
    }
}

type StockStream = std::pin::Pin<Box<dyn Stream<Item = Result<Stock, Status>> + Send>>;

#[tonic::async_trait]
impl Inventory for InventoryService {
    async fn get_stock(
        &self,
        request: Request<GetStockRequest>,
    ) -> Result<tonic::Response<Stock>, Status> {
        let stock = self.find(request.into_inner().product_id)?;
        if stock.product_id == 13 {
            sleep(Duration::from_secs(5)).await; // giả vờ bị chậm
        }
        Ok(tonic::Response::new(stock))
    }

    type WatchStockStream = StockStream;

    async fn watch_stock(
        &self,
        request: Request<GetStockRequest>,
    ) -> Result<tonic::Response<StockStream>, Status> {
        let stock = self.find(request.into_inner().product_id)?;
        let updates = tokio_stream::iter(0..5)
            .throttle(Duration::from_millis(500))
            .map(move |sold| {
                Ok(Stock {
                    quantity: stock.quantity - sold, // mỗi nhịp bán mất một cái
                    ..stock
                })
            });
        Ok(tonic::Response::new(Box::pin(updates)))
    }
}

/// Nhận listener có sẵn để test chọn được cổng ngẫu nhiên
async fn serve_grpc(listener: TcpListener) -> Result<(), tonic::transport::Error> {
    let service = InventoryService {
        stock: HashMap::from([(1, 100), (2, 5), (13, 7)]),
    };
    Server::builder()
        .add_service(InventoryServer::new(service))
        .serve_with_incoming(TcpListenerStream::new(listener))
        .await
}

// ============================================================
// Phần 2: gateway. Nhận JSON, gọi gRPC, đổi lỗi gRPC thành lỗi HTTP
// ============================================================

struct GrpcError(Status);

impl From<Status> for GrpcError {
    fn from(status: Status) -> Self {
        Self(status)
    }
}

impl IntoResponse for GrpcError {
    fn into_response(self) -> Response {
        let status = match self.0.code() {
            Code::InvalidArgument => StatusCode::BAD_REQUEST,
            Code::NotFound => StatusCode::NOT_FOUND,
            // Tonic client báo Cancelled khi chính nó hết kiên nhẫn chờ
            Code::DeadlineExceeded | Code::Cancelled => StatusCode::GATEWAY_TIMEOUT,
            Code::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
            _ => StatusCode::BAD_GATEWAY,
        };
        // Lỗi của client thì nói rõ. Lỗi hạ tầng thì ghi log, không kể chi tiết ra ngoài.
        let message = if status.is_client_error() {
            self.0.message().to_owned()
        } else {
            tracing::error!(error = %self.0, "gọi inventory thất bại");
            "service kho hàng đang có vấn đề".to_owned()
        };
        (status, Json(json!({ "error": { "message": message } }))).into_response()
    }
}

/// Client clone rẻ: mọi bản clone dùng chung một kết nối HTTP/2, nhiều lời gọi chạy song song trên đó
type Client = InventoryClient<Channel>;

async fn stock(
    State(mut client): State<Client>,
    Path(product_id): Path<i64>,
) -> Result<Json<Value>, GrpcError> {
    let mut request = Request::new(GetStockRequest { product_id });
    // Deadline được gửi kèm (header grpc-timeout), nên server cũng biết đường mà dừng sớm.
    // Luôn đặt deadline: mặc định của gRPC là chờ MÃI MÃI.
    request.set_timeout(Duration::from_secs(1));

    let stock = client.get_stock(request).await?.into_inner();
    Ok(Json(json!({
        "product_id": stock.product_id,
        "quantity": stock.quantity,
    })))
}

async fn watch(
    State(mut client): State<Client>,
    Path(product_id): Path<i64>,
) -> Result<Body, GrpcError> {
    let stream = client
        .watch_stock(GetStockRequest { product_id })
        .await?
        .into_inner();
    // Stream gRPC → body HTTP, từng phần tử một, không gom vào bộ nhớ
    Ok(Body::from_stream(stream.map(|item| {
        item.map(|s| Bytes::from(format!("còn {}\n", s.quantity)))
    })))
}

fn gateway(inventory_url: &str) -> anyhow::Result<Router> {
    // connect_lazy: chưa kết nối ngay, lần gọi đầu tiên mới kết nối, đứt thì tự nối lại.
    // Nhờ vậy gateway khởi động được kể cả khi inventory chưa sẵn sàng.
    let channel = Endpoint::from_shared(inventory_url.to_owned())?
        .connect_timeout(Duration::from_secs(1))
        .connect_lazy();
    Ok(Router::new()
        .route("/stock/{id}", get(stock))
        .route("/stock/{id}/watch", get(watch))
        .with_state(InventoryClient::new(channel)))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter("info").init();
    let grpc = TcpListener::bind("127.0.0.1:50051").await?;
    let http = TcpListener::bind("0.0.0.0:3000").await?;
    tracing::info!("gateway: http://localhost:3000, inventory: gRPC ở cổng 50051");

    let app = gateway("http://127.0.0.1:50051")?;
    // Một trong hai dừng thì dừng cả chương trình
    tokio::select! {
        result = serve_grpc(grpc) => result?,
        result = axum::serve(http, app).into_future() => result?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Server gRPC thật trên cổng ngẫu nhiên
    async fn client() -> Client {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(serve_grpc(listener));
        InventoryClient::connect(url).await.unwrap()
    }

    async fn status_of(client: &Client, id: i64) -> StatusCode {
        stock(State(client.clone()), Path(id))
            .await
            .into_response()
            .status()
    }

    #[tokio::test]
    async fn maps_grpc_errors_to_http() {
        let client = client().await;
        assert_eq!(status_of(&client, 1).await, StatusCode::OK);
        assert_eq!(status_of(&client, 99).await, StatusCode::NOT_FOUND);
        assert_eq!(status_of(&client, 0).await, StatusCode::BAD_REQUEST);
        assert_eq!(status_of(&client, 13).await, StatusCode::GATEWAY_TIMEOUT);
    }

    #[tokio::test]
    async fn streams_every_update() {
        let request = GetStockRequest { product_id: 2 };
        let stream = client()
            .await
            .watch_stock(request)
            .await
            .unwrap()
            .into_inner();
        let quantities: Vec<i32> = stream.map(|s| s.unwrap().quantity).collect().await;
        assert_eq!(quantities, [5, 4, 3, 2, 1]);
    }

    #[tokio::test]
    async fn gateway_starts_without_inventory() {
        let channel = Endpoint::from_static("http://127.0.0.1:1").connect_lazy();
        let client = InventoryClient::new(channel);
        assert_eq!(status_of(&client, 1).await, StatusCode::SERVICE_UNAVAILABLE);
    }
}

// BÀI TẬP:
// 1. Thêm rpc Reserve(product_id, quantity). Không đủ hàng thì trả FAILED_PRECONDITION → HTTP 409.
// 2. Thêm field `string warehouse = 3` vào Stock nhưng chỉ sửa server. Client cũ có hỏng không?
// 3. Viết interceptor cho server: thiếu metadata `x-service-token` thì trả UNAUTHENTICATED.
