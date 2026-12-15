# syntax=docker/dockerfile:1
# Build từ thư mục GỐC của repo. Giải thích từng bước ở projects/blog-api/Dockerfile.
FROM rust:1-slim-bookworm AS builder
WORKDIR /app
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked -p realtime-chat \
    && cp target/release/realtime-chat /usr/local/bin/realtime-chat \
    && mkdir -p /data/uploads

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=builder /usr/local/bin/realtime-chat /usr/local/bin/realtime-chat
# Image chạy bằng user nonroot, nên thư mục lưu ảnh phải thuộc về user đó
COPY --from=builder --chown=nonroot:nonroot /data /data
ENV UPLOAD_DIR=/data/uploads
EXPOSE 3000
CMD ["realtime-chat"]
