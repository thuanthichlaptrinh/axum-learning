# syntax=docker/dockerfile:1
# Build từ thư mục GỐC của repo. Một Dockerfile cho cả 4 service:
#   docker build -f projects/mini-ecommerce/Dockerfile --target order -t shop-order .
FROM rust:1-slim-bookworm AS builder
WORKDIR /app
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
        -p shop-auth -p shop-order -p shop-payment -p shop-notification \
    && mkdir /out \
    && cp target/release/shop-auth target/release/shop-order \
          target/release/shop-payment target/release/shop-notification /out/

# distroless: không shell, không trình quản lý gói. Kẻ xấu có vào được cũng không có gì để dùng.
FROM gcr.io/distroless/cc-debian12:nonroot AS base

FROM base AS auth
COPY --from=builder /out/shop-auth /usr/local/bin/app
CMD ["app"]

FROM base AS payment
COPY --from=builder /out/shop-payment /usr/local/bin/app
CMD ["app"]

FROM base AS notification
COPY --from=builder /out/shop-notification /usr/local/bin/app
CMD ["app"]

FROM base AS order
COPY --from=builder /out/shop-order /usr/local/bin/app
CMD ["app"]
