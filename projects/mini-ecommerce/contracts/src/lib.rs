//! Hợp đồng giữa các service: file .proto (gRPC) và các sự kiện (NATS).
//!
//! Đây là thứ DUY NHẤT về nghiệp vụ mà các service dùng chung. Sửa ở đây là sửa giao tiếp giữa
//! nhiều service đang chạy các phiên bản khác nhau: chỉ thêm field mới, đừng xoá hay đổi nghĩa.

pub mod events;

pub mod payment {
    tonic::include_proto!("shop.payment.v1");
}
