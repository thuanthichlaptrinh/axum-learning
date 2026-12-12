-- Mỗi file trong thư mục này chạy đúng MỘT lần, theo thứ tự số ở đầu tên file.
-- Đã chạy rồi thì đừng sửa, hãy tạo file mới (0002_..., 0003_...).
CREATE TABLE accounts (
    id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    owner      TEXT        NOT NULL UNIQUE,
    -- CHECK: lớp bảo vệ cuối cùng, kể cả khi code có bug thì số dư cũng không âm
    balance    BIGINT      NOT NULL DEFAULT 0 CHECK (balance >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO accounts (owner, balance) VALUES ('An', 100), ('Bình', 50);
