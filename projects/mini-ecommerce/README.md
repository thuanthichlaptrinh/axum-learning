# Project 4: Mini E-commerce

Cửa hàng nhỏ gồm 4 service. Project cuối của lộ trình (giai đoạn Senior): gRPC, message queue, saga, outbox, trace xuyên service, Kubernetes.

Câu hỏi trung tâm của cả project: **kho hàng nằm ở database này, tiền nằm ở service khác, mạng thì lúc nào cũng có thể đứt. Làm sao để không bao giờ bán quá số hàng, và không bao giờ thu tiền hai lần?**

```
                       ┌──────────┐   JWKS (khoá công khai)
 khách ──► gateway ──► │   auth   │ ◄─────────────┐
           (nginx)     └──────────┘               │
              │                             ┌───────────┐   gRPC    ┌─────────┐
              └───────────────────────────► │   order   │ ────────► │ payment │
                                            └───────────┘           └─────────┘
                                              │ outbox
                                              ▼
                                            NATS ──► notification
```

| Service | Cổng | Việc | Nói chuyện bằng |
| --- | --- | --- | --- |
| [auth](auth/src/lib.rs) | 4001 | Tài khoản, ký JWT bằng khoá riêng | HTTP |
| [order](order/src/lib.rs) | 4002 | Sản phẩm, giữ hàng, đơn hàng | HTTP vào, gRPC và NATS ra |
| [payment](payment/src/lib.rs) | 4003 | Giả lập cổng thanh toán, gây lỗi theo ý muốn | gRPC |
| [notification](notification/src/lib.rs) | | Nghe sự kiện, báo cho khách | NATS |

Mỗi service có thêm một cổng vận hành (9001 đến 9004) với `/health`, `/ready`, `/metrics`.

## Chạy

Chạy ở **thư mục gốc** của repo. Cần bật Docker Desktop trước.

```bash
# Làm một lần. Đã có .env từ trước thì chép thêm các biến còn thiếu từ .env.example
cp .env.example .env
echo "AUTH_SIGNING_SEED=$(openssl rand -hex 32)" >> .env

# Chạy tất cả: 4 service, gateway, Postgres, NATS, Jaeger, Prometheus
docker compose --profile shop up -d --build --wait
```

Lần build đầu mất vài phút và cần khoảng 3 GB trống trong ổ đĩa của Docker (xem bằng `docker system df`).

| Địa chỉ | Là gì |
| --- | --- |
| <http://localhost:8090> | Gateway: gọi API ở đây |
| <http://localhost:16686> | Jaeger: xem trace |
| <http://localhost:59090> | Prometheus: metric và báo động |

### Mua thử

```bash
B=http://localhost:8090; J='content-type: application/json'
curl -s $B/auth/register -H "$J" -d '{"email":"an@example.com","password":"matkhau123"}'
TOKEN=$(curl -s $B/auth/login -H "$J" -d '{"email":"an@example.com","password":"matkhau123"}' | jq -r .access_token)

curl -s $B/products | jq
curl -s $B/orders -H "authorization: Bearer $TOKEN" -H "idempotency-key: $(uuidgen)" -H "$J" \
  -d '{"items":[{"product_id":1,"quantity":2}],"card_token":"tok_ok"}' | jq

docker compose logs notification | grep "đã thông báo"
```

Thẻ thử: `tok_ok` được duyệt, `tok_declined` bị từ chối. Sau đó mở Jaeger, chọn service **order**, và tìm trace của lần mua: nó đi từ order sang payment, qua NATS, tới tận notification.

### Chạy bằng cargo (khi đang sửa code)

```bash
docker compose --profile obs up -d --wait
# Mỗi lệnh một terminal. Muốn có trace thì đặt thêm OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:54317
cargo run -p shop-auth
cargo run -p shop-payment
cargo run -p shop-order
cargo run -p shop-notification
```

Khi đó gọi thẳng `localhost:4001` (auth) và `localhost:4002` (order), không có gateway.

## Phá thử

Đây là phần đáng làm nhất. Chạy từng kịch bản, **đoán trước** kết quả rồi mới xem.

```bash
load() { cargo run -q --release -p shop-order --example load -- http://localhost:8090 "$@"; }
```

| Kịch bản | Lệnh | Điều cần thấy |
| --- | --- | --- |
| Bình thường | `load 2000 50` | Sổ sách khớp. 200 người tranh 20 vé thì đúng 20 người mua được |
| Payment lỗi 40% | `PAYMENT_FAIL_PERCENT=40 docker compose --profile shop up -d payment` rồi `load 2000 50` | Có đơn 202, lát sau tự xong, sổ sách vẫn khớp |
| Payment chết | `docker compose stop payment`, mua hàng, rồi `docker compose start payment` | Trả 202 chỉ sau chưa tới 0,1 giây, khoảng 30 giây sau đơn tự thành `paid` |
| NATS chết | `docker compose stop nats`, mua hàng, rồi `docker compose start nats` | Mua vẫn được, thông báo đến muộn chứ không mất |
| Auth chết | `docker compose stop auth` | Người đã đăng nhập vẫn mua được |
| Hai server order | `docker compose --profile shop up -d --scale order=2` rồi `docker compose restart shop-gateway` | Không đơn nào bị xử lý hai lần |

Vé concert chỉ có 20 cái, bán hết là hết. Muốn có lại: `docker compose exec db psql -U app shop_order -c "UPDATE products SET stock = 20 WHERE id = 3"`.

## API

🔒 = cần header `Authorization: Bearer <token>`

| Method | Path | Mô tả | Thành công |
| --- | --- | --- | --- |
| POST | `/auth/register` | `{ email, password }` | 201 |
| POST | `/auth/login` | Nhận `access_token`, sống 15 phút | 200 |
| GET | `/products` | Sản phẩm và tồn kho | 200 |
| POST | `/orders` 🔒 | Mua hàng, bắt buộc có header `Idempotency-Key` | 201 hoặc 202 |
| GET | `/orders` 🔒 | 50 đơn gần nhất của tôi | 200 |
| GET | `/orders/{id}` 🔒 | Một đơn của tôi | 200 |

- **201**: đã có kết quả. Xem `status` là `paid` hay `cancelled` (thẻ bị từ chối).
- **202**: đã giữ hàng nhưng chưa rõ kết quả thanh toán. Hỏi lại `GET /orders/{id}` sau vài giây.

| `code` | Status | Khi nào |
| --- | --- | --- |
| `IDEMPOTENCY_KEY_REQUIRED` | 400 | Thiếu header, hoặc không dài 8 đến 100 ký tự |
| `UNAUTHORIZED` | 401 | Thiếu token, token sai hoặc hết hạn |
| `INVALID_CREDENTIALS` | 401 | Sai email hoặc mật khẩu |
| `NOT_FOUND` | 404 | Không có đơn này, hoặc là đơn của người khác |
| `CONFLICT` | 409 | Email đã được đăng ký |
| `OUT_OF_STOCK` | 409 | Không đủ hàng |
| `VALIDATION_ERROR` | 422 | Giỏ hàng rỗng, quá 20 sản phẩm, số lượng ngoài 1 đến 100 |
| `NO_SUCH_PRODUCT` | 422 | Không có sản phẩm này |
| `IDEMPOTENCY_KEY_REUSED` | 422 | Khoá đã dùng cho một đơn khác nội dung |
| `UNAVAILABLE` | 503 | Order chưa tải được khoá công khai từ auth |

## Cấu trúc

```
contracts/       # payment.proto và các sự kiện: hợp đồng giữa các service
common/          # hạ tầng dùng chung: trace, metric, retry, circuit breaker
auth/            # ký JWT (token.rs), đăng ký, đăng nhập
payment/         # server gRPC, idempotent theo order_id
notification/    # consumer NATS, lọc tin trùng bằng khoá chính
order/
├── src/domain.rs            # quy tắc thuần tuý: giỏ hàng, trạng thái
├── src/application.rs       # saga, và trait PaymentGateway
├── src/adapters/            # http, postgres, payment_grpc, auth, worker (outbox và reconcile)
├── tests/saga.rs            # lỗi giữa chừng, gọi lặp, tranh nhau mua
├── tests/integrations.rs    # chạy với service payment, auth và NATS thật
└── examples/load.rs         # load test, kèm đối chiếu sổ sách
docs/adr/        # vì sao lại thiết kế như vậy
k8s/             # triển khai lên Kubernetes
Dockerfile       # một file cho cả 4 service
```

## Nên đọc code theo thứ tự nào?

1. `contracts/`: các service hứa với nhau điều gì.
2. `order/src/application.rs`: sơ đồ saga ở đầu file, rồi `place_order`.
3. `order/src/adapters/postgres.rs`: `create_order` và `settle`. Mỗi câu SQL ở đây đều có lý do.
4. `payment/src/lib.rs`: `Charge` idempotent bằng cách nào.
5. `order/src/adapters/worker.rs`: outbox và reconcile.
6. `notification/src/lib.rs`: nhận tin có thể bị trùng.
7. `order/tests/saga.rs`: mỗi test là một cách hệ thống có thể hỏng.
8. `docs/adr/`: vì sao không làm cách khác.

## Milestone

Code ở đây là **lời giải mẫu**. Hãy tự viết lại trong một crate riêng, chỉ mở code mẫu khi bí.

- [ ] **M1: Order và kho hàng, chưa có thanh toán** (docs 19). Xong khi: có test 20 người tranh 5 món, đúng 5 người mua được.
- [ ] **M2: Idempotency key** (docs 14). Xong khi: 10 request giống hệt nhau cùng lúc chỉ tạo một đơn.
- [ ] **M3: Payment qua gRPC** (docs 15, lesson 18). Xong khi: gọi `Charge` 10 lần chỉ trừ tiền một lần; thẻ bị từ chối thì hàng về kho.
- [ ] **M4: Chịu lỗi** (docs 14, lesson 17). Xong khi: tắt payment vẫn nhận đơn, bật lại thì đơn tự xong.
- [ ] **M5: Outbox và notification** (docs 16, lesson 20). Xong khi: tắt NATS rồi bật lại, không mất thông báo nào.
- [ ] **M6: Auth riêng** (docs 18). Xong khi: order kiểm tra được token mà không giữ bí mật nào.
- [ ] **M7: Observability** (docs 13, lesson 16). Xong khi: một trace trong Jaeger đi qua đủ order, payment, notification.
- [ ] **M8: Deploy và đo tải** (docs 17, 20). Xong khi: CI xanh, load test lúc payment lỗi 40% mà sổ sách vẫn khớp, và bạn viết được một ADR của riêng mình.

## Load test

Kết quả tham khảo, mọi thứ chạy trong Docker Desktop (4 CPU, 3 GB RAM) trên một máy Mac, 50 người mua cùng lúc:

| | Đơn/giây | p50 | p99 | Chờ thanh toán (202) |
| --- | --- | --- | --- | --- |
| Bình thường | khoảng 150 | 280 ms | 0,8 đến 1 giây | 0 |
| Payment lỗi 40%, 2 server order | khoảng 220 | 170 ms | 0,8 giây | 33 trên 800, xong hết sau 48 giây |

Cả hai lần sổ sách đều khớp. Đừng kết luận là "lỗi nhiều lại nhanh hơn": hai lần đo khác nhau cả số server lẫn số đơn.

**Vì sao chỉ có 150 đơn/giây?** Load test cho mọi người mua **cùng một sản phẩm**, nên mọi đơn phải xếp hàng chờ khoá của một dòng trong bảng `products`. Tự kiểm chứng trong lúc load test đang chạy:

```bash
docker compose exec db psql -U app shop_order -c "SELECT wait_event_type, wait_event, count(*)
  FROM pg_stat_activity WHERE datname = 'shop_order' AND state <> 'idle' GROUP BY 1, 2"
```

Hầu hết là `Lock / transactionid`. Thêm server order không giúp được nhiều. Hướng sửa: giữ khoá ngắn hơn (gộp các câu SQL sau lệnh trừ kho), hoặc chia kho của món bán chạy thành nhiều dòng. Đây là bài tập hay cho M8.

## Kubernetes

Manifest nằm ở [k8s/](k8s). Chưa bao gồm Postgres và NATS: ở production thường dùng bản do cloud quản lý, hoặc cài bằng operator.

```bash
kubectl kustomize projects/mini-ecommerce/k8s      # xem trước, không cần cluster

# Trên cluster của bạn (Kubernetes 1.30 trở lên, vì dùng preStop sleep)
kubectl create namespace shop
kubectl create secret generic shop-auth -n shop \
  --from-literal=database-url='postgres://...' --from-literal=signing-seed="$(openssl rand -hex 32)"
for s in order payment notification; do
  kubectl create secret generic shop-$s -n shop --from-literal=database-url='postgres://...'
done
kubectl apply -k projects/mini-ecommerce/k8s
```

Image do [release.yml](../../.github/workflows/release.yml) build khi bạn đẩy một tag `v*`. Tên miền trong `ingress.yaml` là ví dụ, cần đổi.

## Giới hạn hiện tại

- Payment là giả lập. Cổng thật còn có webhook, hoàn tiền, đối soát cuối ngày.
- Đơn `pending` được hỏi lại mãi mãi, chưa có bước chuyển cho con người xử lý.
- Bảng `outbox` chưa có job dọn các dòng cũ.
- Các service nội bộ gọi nhau không mã hoá. Production cần mTLS (thường do service mesh lo).
- Chưa có refresh token: hết 15 phút là phải đăng nhập lại.

## Hướng mở rộng (tự làm)

- Huỷ đơn đã trả tiền: thêm rpc `Refund`, và nghĩ xem nó idempotent theo cái gì.
- Thêm service `analytics` nghe cùng sự kiện để đếm doanh thu theo ngày, **không sửa một dòng nào ở order**.
- Giữ hàng có hạn 15 phút, hết hạn thì trả lại kho.
- Đổi khoá ký JWT mà không ai bị đăng xuất.
