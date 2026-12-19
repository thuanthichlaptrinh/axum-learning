-- order_id là khoá chính: database tự đảm bảo một đơn chỉ có tối đa một lần trừ tiền
CREATE TABLE payments (
    order_id       UUID PRIMARY KEY,
    amount         BIGINT      NOT NULL CHECK (amount > 0),
    decline_reason TEXT, -- NULL nghĩa là đã trừ tiền thành công
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);
