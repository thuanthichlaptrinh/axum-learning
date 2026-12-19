# 1. Tách thành bốn service

Trạng thái: chấp nhận

## Bối cảnh

Một cửa hàng nhỏ thế này làm bằng một chương trình duy nhất là hợp lý nhất. Nhưng mục tiêu của project là **học** các vấn đề chỉ xuất hiện khi có nhiều service.

## Quyết định

Tách theo lý do cụ thể, không tách theo bảng dữ liệu:

- **auth**: giữ mật khẩu và khoá ký. Cách ly để các phần khác có bị tấn công cũng không lộ.
- **payment**: nói chuyện với bên ngoài, hay chậm và hay lỗi.
- **notification**: làm sau cũng được, chết cũng không được ảnh hưởng việc bán hàng.
- **order**: phần còn lại. Sản phẩm và đơn hàng **ở chung**, vì giữ hàng và tạo đơn phải nằm trong một transaction.

Mỗi service một database riêng. Không service nào đọc bảng của service khác.

## Hệ quả

- Được: payment sập vẫn nhận đơn. Thêm service nghe sự kiện mà không phải sửa order.
- Mất: không còn transaction chung, phải dùng saga và outbox. Debug cần trace. Bốn thứ phải deploy thay vì một.
- Với một nhóm vài người làm sản phẩm thật, hãy bắt đầu bằng **một** chương trình chia thành nhiều crate.
