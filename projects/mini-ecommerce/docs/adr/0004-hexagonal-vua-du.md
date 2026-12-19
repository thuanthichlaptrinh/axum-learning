# 4. Hexagonal, nhưng không đặt trait trước Postgres

Trạng thái: chấp nhận

## Bối cảnh

Hexagonal "đúng sách" yêu cầu mọi thứ bên ngoài đều đứng sau một trait, kể cả database. Lợi ích thường được nêu là đổi database dễ dàng và test không cần database.

## Quyết định

- **Payment có trait** (`PaymentGateway`). Có hai bản hiện thực thật: gRPC và bản giả trong test. Bản giả dựng được tình huống rất khó tạo bằng đồ thật: "không rõ kết quả", rồi sống lại.
- **Postgres không có trait.** Tính đúng đắn của order nằm **trong** SQL: `stock >= $2`, `ON CONFLICT`, `AND status = 'pending'`, thứ tự khoá dòng. Một bản giả bằng `HashMap` sẽ xanh trong khi SQL thật sai. `#[sqlx::test]` cho mỗi test một database thật, cả bộ chạy chưa tới 3 giây.

## Hệ quả

- Được: ít lớp gián tiếp, và test kiểm tra đúng thứ dễ sai nhất.
- Mất: `application.rs` biết tới `PgPool`. Muốn đổi database khác thì phải viết lại, nhưng phần SQL đằng nào cũng phải viết lại.
- Chạy test cần Docker.
