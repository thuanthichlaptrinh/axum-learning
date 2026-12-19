# 13. Observability: log, metric, trace

> **Code chạy được của bài này:** [lessons/16-observability](../../lessons/16-observability/src/main.rs). Bản dùng cho nhiều service: [telemetry.rs](../../projects/mini-ecommerce/common/src/telemetry.rs).

Lên production rồi thì không gắn debugger được nữa. Observability là khả năng trả lời "chuyện gì đang xảy ra bên trong?" chỉ bằng dữ liệu mà app phát ra.

| | Trả lời câu hỏi | Chi phí | Công cụ |
| --- | --- | --- | --- |
| **Metric** | Có vấn đề không? Bao nhiêu? | Rẻ, cố định dù có bao nhiêu request | Prometheus, Grafana |
| **Trace** | Chậm ở bước nào, service nào? | Vừa, thường chỉ lấy mẫu một phần | Jaeger, Tempo |
| **Log** | Chính xác chuyện gì đã xảy ra? | Đắt nhất | Loki, Elasticsearch |

Thứ tự dùng khi có sự cố: **metric** báo động → **trace** chỉ ra chỗ → **log** cho biết lý do.

## Trace: một request đi qua nhiều service

- **Span**: một việc có lúc bắt đầu và kết thúc (một request, một câu SQL, một hàm).
- **Trace**: cây gồm nhiều span, có chung một `trace_id`.

Crate `tracing` đã tạo span sẵn (`#[instrument]`, `TraceLayer`). Chỉ cần thêm một layer gửi chúng đi:

```rust
tracing_subscriber::registry()
    .with(tracing_subscriber::fmt::layer())                       // in ra màn hình
    .with(tracing_opentelemetry::layer().with_tracer(tracer))     // gửi sang Jaeger
    .init();
```

### Nối trace giữa hai service

Trace chỉ nối được nếu bên gọi gửi kèm header `traceparent` (chuẩn W3C):

```
traceparent: 00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01
                └────────── trace id ──────────┘ └── span cha ──┘ └ có ghi lại không
```

- Bên **gọi**: `inject` trace hiện tại vào header.
- Bên **nhận**: `extract` từ header rồi `span.set_parent(...)`, ngay sau khi tạo span và trước khi bước vào nó.

Không chỉ HTTP: gRPC để trong metadata, NATS để trong header của tin. Cách làm giống hệt.

## Metric: ba loại

```rust
metrics::counter!("orders_total").increment(1);                    // chỉ tăng
metrics::gauge!("orders_pending").set(5.0);                        // lên xuống
metrics::histogram!("http_request_duration_seconds").record(0.12); // phân bố
```

**Vì sao cần histogram mà không dùng trung bình?** 99 request mất 10 ms và 1 request mất 10 giây cho trung bình 110 ms, nghe vẫn ổn. p99 thì nói thẳng: cứ 100 khách thì có 1 người chờ 10 giây.

### Bẫy cardinality

Mỗi tổ hợp nhãn khác nhau là một chuỗi số riêng, nằm trong bộ nhớ mãi mãi.

```rust
// SAI: 1 triệu user → 1 triệu chuỗi số, Prometheus sập
counter!("requests", "user_id" => id);
counter!("requests", "path" => uri.path());   // /orders/1, /orders/2, ...
// ĐÚNG: nhãn chỉ có vài chục giá trị
counter!("requests", "route" => "/orders/{id}", "status" => "200");
```

Muốn biết chuyện của một user cụ thể thì tìm trong log hoặc trace.

## Nên đo và báo động cái gì?

**RED** cho mỗi service: **R**ate (số request), **E**rrors (tỉ lệ lỗi), **D**uration (thời gian).

```promql
# Tỉ lệ lỗi 5xx trong 1 phút qua
sum(rate(http_request_duration_seconds_count{status=~"5.."}[1m]))
  / sum(rate(http_request_duration_seconds_count[1m]))
# p99
histogram_quantile(0.99, sum by (le) (rate(http_request_duration_seconds_bucket[1m])))
```

Báo động theo **triệu chứng khách cảm nhận được** (lỗi nhiều, chậm), không theo nguyên nhân (CPU 90% mà khách vẫn mua được hàng thì để sáng mai xem). Ví dụ: [alerts.yml](../../docker/prometheus/alerts.yml).

## Lưu ý

- Log JSON ở production, có `trace_id` trong mỗi dòng: từ một dòng log nhảy thẳng sang trace được.
- Không ghi mật khẩu, token, số thẻ. Dùng `#[instrument(skip(password))]`.
- `/metrics` để ở **cổng riêng**, không đi qua gateway.
- Trace được gửi theo lô. Nhớ gọi `shutdown()` ở cuối `main`, nếu không lô cuối sẽ mất.
- Tải lớn thì chỉ ghi một phần trace: đặt `OTEL_TRACES_SAMPLER=parentbased_traceidratio` và `OTEL_TRACES_SAMPLER_ARG=0.1` (10%).
- Các crate `opentelemetry*` phải cùng đợt phát hành. Lệch phiên bản thì biên dịch được mà trace không hiện.

## Bài tập

1. Chạy lesson 16, tìm trong Jaeger một trace bị lỗi 502. Lỗi bắt đầu từ span nào?
2. Viết câu PromQL tính số request mỗi giây theo từng route.
3. Thêm metric và log `trace_id` vào blog-api.
