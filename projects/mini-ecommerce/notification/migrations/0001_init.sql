-- event_id là khoá chính: nhận trùng một sự kiện thì chỉ ghi được một lần
CREATE TABLE notifications (
    event_id   UUID PRIMARY KEY,
    user_id    BIGINT      NOT NULL,
    body       TEXT        NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
