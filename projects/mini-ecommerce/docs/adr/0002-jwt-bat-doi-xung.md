# 2. Ký JWT bằng khoá bất đối xứng, công bố qua JWKS

Trạng thái: chấp nhận

## Bối cảnh

Order cần biết ai đang gọi. Có ba cách:

1. Mỗi request, order hỏi auth "token này của ai?". Luôn chính xác, nhưng auth chết là cả hệ thống chết.
2. HS256: order và auth dùng chung một secret. Đơn giản, nhưng order **cũng ký được token**. Lộ ở order là giả được mọi người dùng.
3. EdDSA: auth giữ khoá riêng, công bố khoá công khai. Order chỉ kiểm tra được, không tạo được.

## Quyết định

Chọn cách 3, với Ed25519. Order tải khoá từ `/.well-known/jwks.json` một lần rồi giữ lại. Gặp `kid` lạ thì tải lại, tối đa 10 giây một lần.

## Hệ quả

- Được: auth chết thì người đã đăng nhập vẫn mua được. Đổi khoá được mà không phải deploy lại order.
- Mất: không thu hồi được token trước khi hết hạn, nên token chỉ sống 15 phút. Order vừa khởi động mà auth đang chết thì trả 503 cho tới khi tải được khoá.
