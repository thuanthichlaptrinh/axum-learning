CREATE TABLE users (
    id            BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    -- Chỉ gồm a-z, 0-9, _ để nhắc tên bằng @username không bị mơ hồ
    username      TEXT        NOT NULL UNIQUE CHECK (username ~ '^[a-z0-9_]{2,20}$'),
    password_hash TEXT        NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE rooms (
    id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name       TEXT        NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Bảng nối nhiều-nhiều: một user ở nhiều phòng, một phòng có nhiều user.
-- Khoá chính ghép đảm bảo không ai vào một phòng hai lần.
CREATE TABLE room_members (
    room_id   BIGINT      NOT NULL REFERENCES rooms (id) ON DELETE CASCADE,
    user_id   BIGINT      NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    joined_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (room_id, user_id)
);
CREATE INDEX room_members_user_id_idx ON room_members (user_id);

CREATE TABLE messages (
    id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    room_id    BIGINT      NOT NULL REFERENCES rooms (id) ON DELETE CASCADE,
    user_id    BIGINT      NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    body       TEXT        NOT NULL,
    image_url  TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (body <> '' OR image_url IS NOT NULL) -- không có tin nhắn rỗng
);
-- Phục vụ keyset pagination: WHERE room_id = ? AND id < ? ORDER BY id DESC
CREATE INDEX messages_room_id_id_idx ON messages (room_id, id DESC);
