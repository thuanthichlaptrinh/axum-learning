# syntax=docker/dockerfile:1
# Build từ thư mục GỐC của repo (vì đây là workspace):
#   docker build -f projects/blog-api/Dockerfile -t blog-api .

# ---------- Tầng 1: biên dịch. Nặng, nhưng không có mặt trong image cuối ----------
FROM rust:1-slim-bookworm AS builder
WORKDIR /app
COPY . .
# Cache mount: giữ lại dependency đã tải và đã build giữa các lần build.
# Thư mục target nằm trong cache nên phải copy binary ra ngoài.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked -p blog-api \
    && cp target/release/blog-api /usr/local/bin/blog-api

# ---------- Tầng 2: chỉ chứa binary. Không shell, không chạy bằng root ----------
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=builder /usr/local/bin/blog-api /usr/local/bin/blog-api
EXPOSE 3000
# Migration đã được nhúng vào binary (sqlx::migrate!) nên không cần copy
CMD ["blog-api"]
