# 20. Deploy: Docker, CI/CD, Kubernetes

> **File thật trong repo:** [Dockerfile](../../projects/mini-ecommerce/Dockerfile), [ci.yml](../../.github/workflows/ci.yml), [release.yml](../../.github/workflows/release.yml), [k8s/](../../projects/mini-ecommerce/k8s).

## Docker

```dockerfile
FROM rust:1-slim-bookworm AS builder       # có compiler, hơn 1 GB
RUN --mount=type=cache,target=/app/target cargo build --release --locked ...

FROM gcr.io/distroless/cc-debian12:nonroot AS order    # không shell, không root
COPY --from=builder /out/shop-order /usr/local/bin/app
```

- `--locked`: build đúng phiên bản trong `Cargo.lock`.
- `--mount=type=cache`: giữ lại phần đã biên dịch giữa các lần build.
- Một Dockerfile, nhiều `target`: bốn service dùng chung một bước biên dịch.

Cache của Rust rất to. Ổ đĩa ảo của Docker đầy thì **mọi container đang chạy đều gặp lỗi**, kể cả database. Kiểm tra bằng `docker system df`, dọn cache build bằng `docker builder prune`.

## CI và CD

- **CI** (mỗi lần push): fmt, clippy, test kèm coverage, `cargo deny`, kiểm tra YAML của Kubernetes, build thử image.
- **CD** (khi đẩy tag `v*`): build image thật, đưa lên registry.

```bash
git tag v0.1.0 && git push origin v0.1.0
```

Coverage cho biết code nào **chưa** được test. Nó không cho biết test có tốt không: test chạy qua mọi dòng mà không `assert` gì vẫn được 100%. Muốn biết test có bắt được lỗi không thì cố tình làm hỏng code rồi xem có test nào đỏ (công cụ tự động: `cargo-mutants`).

## Kubernetes trong 2 phút

| Đối tượng | Việc |
| --- | --- |
| Pod | Một (nhóm) container đang chạy, có thể bị xoá bất cứ lúc nào |
| Deployment | "Luôn giữ 2 Pod như thế này", thay bản mới dần dần |
| Service | Một địa chỉ cố định trỏ tới các Pod đang sẵn sàng |
| Ingress | Cửa vào từ internet, chia theo đường dẫn |
| ConfigMap, Secret | Cấu hình |
| HorizontalPodAutoscaler | Tải tăng thì thêm Pod |

### Probe: ba câu hỏi khác nhau

| Probe | Hỏi | Sai thì |
| --- | --- | --- |
| `startupProbe` | Khởi động xong chưa? | Chờ tiếp, quá hạn mới khởi động lại |
| `livenessProbe` | Còn sống không? | **Khởi động lại** |
| `readinessProbe` | Nhận request được chưa? | Ngừng gửi request tới |

**Lỗi hay gặp nhất:** cho liveness kiểm tra database. Database chập chờn một phút là Kubernetes khởi động lại **toàn bộ** Pod cùng lúc, biến sự cố nhỏ thành sập hẳn. Liveness chỉ kiểm tra chính tiến trình đó.

### Tắt êm khi thay bản mới

Kubernetes gửi SIGTERM và gỡ Pod khỏi Service **cùng lúc**, không theo thứ tự. Vài request cuối vẫn bay tới một server đã ngừng nhận.

```yaml
lifecycle:
  preStop:
    sleep: { seconds: 5 }   # chờ các node cập nhật, rồi mới SIGTERM
```

Sau đó `with_graceful_shutdown` xử lý nốt các request dở dang, tất cả trong `terminationGracePeriodSeconds` (30 giây).

### Tài nguyên

- `requests`: Kubernetes dùng để xếp chỗ.
- `limits.memory`: vượt là bị giết (OOMKilled).
- Không đặt `limits.cpu` cho API: chạm trần là bị bóp nghẹt, request chậm đi mà biểu đồ CPU vẫn trông bình thường.

### Migration khi có nhiều Pod

`sqlx::migrate!` tự khoá trong Postgres, nên nhiều Pod cùng khởi động cũng chỉ một Pod chạy. Nhưng trong lúc deploy, **code cũ chạy với bảng mới**. Muốn đổi tên cột thì làm nhiều lần deploy: thêm cột mới → ghi cả hai → chuyển dữ liệu → đọc cột mới → xoá cột cũ.

## Thử trên máy

```bash
kubectl kustomize projects/mini-ecommerce/k8s     # xem YAML cuối cùng, không cần cluster
brew install kind && kind create cluster          # một cluster nhỏ chạy trong Docker
```

## Bài tập

1. Cài `kind`, triển khai mini-ecommerce theo phần Kubernetes trong [README](../../projects/mini-ecommerce/README.md#kubernetes).
2. Vừa chạy load test vừa `kubectl rollout restart deployment/order -n shop`. Có request nào lỗi không? Bỏ `preStop` rồi thử lại.
