CREATE TABLE posts (
    id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    author_id  BIGINT      NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    slug       TEXT        NOT NULL UNIQUE,
    title      TEXT        NOT NULL,
    body       TEXT        NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Postgres KHÔNG tự tạo index cho khoá ngoại. Index này phục vụ GET /posts?author_id=
CREATE INDEX posts_author_id_idx ON posts (author_id);
-- Phục vụ ORDER BY created_at DESC, id DESC của trang danh sách
CREATE INDEX posts_created_at_idx ON posts (created_at DESC, id DESC);
