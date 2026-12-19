CREATE TABLE products (
    id    BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name  TEXT   NOT NULL,
    price BIGINT NOT NULL CHECK (price > 0),
    -- Chốt chặn cuối cùng: code có sai thì database cũng không cho bán quá số hàng
    stock INT    NOT NULL CHECK (stock >= 0)
);

CREATE TABLE orders (
    id              UUID PRIMARY KEY,
    user_id         BIGINT      NOT NULL,
    idempotency_key TEXT        NOT NULL,
    -- Dấu vân tay của nội dung request, để phát hiện dùng lại khoá cho một đơn khác
    fingerprint     BYTEA       NOT NULL,
    status          TEXT        NOT NULL DEFAULT 'pending'
                                CHECK (status IN ('pending', 'paid', 'cancelled')),
    total           BIGINT      NOT NULL DEFAULT 0,
    cancel_reason   TEXT,
    card_token      TEXT, -- chỉ giữ trong lúc chờ thanh toán, xong là xoá
    attempts        INT         NOT NULL DEFAULT 0,
    next_attempt_at TIMESTAMPTZ NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, idempotency_key),
    CHECK ((status = 'pending') = (card_token IS NOT NULL))
);

CREATE INDEX orders_of_user ON orders (user_id, created_at DESC);
-- Index một phần: chỉ chứa vài đơn đang chờ, không phải hàng triệu đơn đã xong
CREATE INDEX orders_pending ON orders (next_attempt_at) WHERE status = 'pending';

CREATE TABLE order_items (
    order_id   UUID   NOT NULL REFERENCES orders (id) ON DELETE CASCADE,
    product_id BIGINT NOT NULL REFERENCES products (id),
    quantity   INT    NOT NULL CHECK (quantity > 0),
    unit_price BIGINT NOT NULL, -- giá LÚC MUA, sau này sản phẩm đổi giá cũng không ảnh hưởng
    PRIMARY KEY (order_id, product_id)
);

-- Transactional outbox: sự kiện được ghi CÙNG transaction với thay đổi của đơn hàng,
-- một worker đọc bảng này rồi gửi sang NATS sau. Xem docs/adr/0003-transactional-outbox.md
CREATE TABLE outbox (
    seq          BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    event        JSONB       NOT NULL,
    trace        JSONB       NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    published_at TIMESTAMPTZ
);
CREATE INDEX outbox_unpublished ON outbox (seq) WHERE published_at IS NULL;
