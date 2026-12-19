# 15. gRPC và microservice

> **Code chạy được của bài này:** [lessons/18-grpc](../../lessons/18-grpc/src/main.rs), chạy bằng `cargo run -p lesson-18-grpc`.

## Khi nào nên tách service?

Microservice đổi sự phức tạp trong code lấy sự phức tạp **giữa các tiến trình**: mạng lỗi, dữ liệu lệch nhau, khó debug. Đừng bắt đầu bằng microservice. Hãy tách khi có lý do cụ thể:

- Các nhóm giẫm chân nhau khi deploy.
- Một phần cần tài nguyên rất khác (xử lý ảnh, AI).
- Một phần cần cách ly vì bảo mật (giữ khoá, giữ thẻ).

Chưa có lý do nào thì dùng **modular monolith**: một chương trình, nhiều crate trong cùng workspace, ranh giới rõ ràng. Sau này tách ra dễ.

Dấu hiệu tách sai: hai service **luôn phải deploy cùng nhau**, hoặc đọc chung một database.

## gRPC và REST

| | REST + JSON | gRPC |
| --- | --- | --- |
| Hợp đồng | Tài liệu, tuỳ ý thức | File `.proto`, sai là không biên dịch được |
| Dữ liệu | Text, dễ đọc | Nhị phân, nhỏ và nhanh hơn |
| Trình duyệt gọi trực tiếp | Được | Không (cần grpc-web) |
| Streaming | SSE, WebSocket | Có sẵn, cả hai chiều |
| Hợp với | API công khai | Giữa các service nội bộ |

## Tonic

Tonic chạy trên Hyper và Tower, **cùng nền tảng với Axum**. Middleware Tower dùng được cho cả hai.

```proto
service Inventory {
  rpc GetStock(GetStockRequest) returns (Stock);
}
message Stock {
  int64 product_id = 1;
  int32 quantity = 2;
}
```

`build.rs` sinh code trước khi biên dịch. Repo này dùng `protox` (viết bằng Rust) nên không phải cài `protoc`:

```rust
let descriptors = protox::compile(["proto/inventory.proto"], ["proto"])?;
tonic_prost_build::compile_fds(descriptors)?;
```

Server implement một trait, client gọi như hàm thường:

```rust
#[tonic::async_trait]
impl Inventory for InventoryService {
    async fn get_stock(&self, req: Request<GetStockRequest>) -> Result<Response<Stock>, Status> { ... }
}

let mut request = Request::new(GetStockRequest { product_id: 1 });
request.set_timeout(Duration::from_secs(1));   // LUÔN đặt: mặc định là chờ mãi mãi
let stock = client.get_stock(request).await?.into_inner();
```

## Đổi mã lỗi

| gRPC | HTTP | Nên retry? |
| --- | --- | --- |
| `INVALID_ARGUMENT` | 400 | Không |
| `UNAUTHENTICATED` | 401 | Không |
| `PERMISSION_DENIED` | 403 | Không |
| `NOT_FOUND` | 404 | Không |
| `FAILED_PRECONDITION` | 409 | Không |
| `UNAVAILABLE` | 503 | Có |
| `DEADLINE_EXCEEDED` | 504 | Có, nếu idempotent |

Khi client tự hết kiên nhẫn, Tonic báo `CANCELLED` chứ không phải `DEADLINE_EXCEEDED`. Xử lý cả hai.

## Sửa `.proto` mà không làm hỏng ai

Server mới và client cũ sẽ chạy **cùng lúc** trong vài phút mỗi lần deploy.

- ✅ Thêm field với số mới, thêm rpc mới.
- ❌ Đổi số của field, đổi kiểu, dùng lại số cũ. Xoá field thì ghi `reserved 3;`.
- proto3 không phân biệt "không gửi" với "gửi giá trị 0". Enum luôn để giá trị 0 là `UNSPECIFIED`.

## Bẫy cân bằng tải

gRPC giữ **một** kết nối HTTP/2 và gửi mọi request trên đó. Load balancer tầng TCP (gồm cả Service của Kubernetes) chỉ chia **kết nối**, nên mọi request đổ dồn vào một server. Cách xử lý: service mesh (Linkerd, Istio), proxy hiểu HTTP/2 (Envoy, nginx `grpc_pass`), hoặc `Channel::balance_list` trong Tonic.

## Bài tập

1. Làm 3 bài tập ở cuối lesson 18.
2. Đọc [payment_grpc.rs](../../projects/mini-ecommerce/order/src/adapters/payment_grpc.rs): lỗi nào không được thử lại, vì sao?
