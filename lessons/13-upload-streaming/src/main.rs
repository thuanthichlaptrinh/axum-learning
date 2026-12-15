//! Bài 13: Upload file bằng Multipart và streaming.
//! Xem docs/axum-docs/02-handler-extractor.md (extractor đọc body) và 03-response.md.
//!
//! Chạy:  cargo run -p lesson-13-upload-streaming      (chạy ở thư mục gốc của repo)
//! Thử:
//!   curl -i -F 'note=tài liệu' -F 'file=@README.md' localhost:3000/upload
//!   curl -i localhost:3000/files/<tên trả về ở trên>
//!   curl -i localhost:3000/files/..%2fCargo.toml          (404: không cho đọc file ngoài thư mục)
//!   mkfile 60m /tmp/to.bin && curl -i -F 'file=@/tmp/to.bin' localhost:3000/upload; rm /tmp/to.bin   (413)
//!
//! File được lưu ở thư mục tạm của hệ điều hành, đường dẫn in ra khi khởi động.

use std::path::{Path as FsPath, PathBuf};

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, State, multipart::Field},
    http::{StatusCode, header},
    response::IntoResponse,
    routing::{get, post},
};
use serde_json::{Value, json};
use tokio::{fs::File, io::AsyncWriteExt};
use tokio_util::io::ReaderStream;
use uuid::Uuid;

const MAX_UPLOAD: usize = 50 * 1024 * 1024;

type ApiError = (StatusCode, String);

fn internal(e: impl std::fmt::Display) -> ApiError {
    tracing::error!("lỗi ghi file: {e}");
    (StatusCode::INTERNAL_SERVER_ERROR, "Lỗi hệ thống".into())
}

/// Một form multipart gồm nhiều "field": có field là chữ, có field là file.
async fn upload(
    State(dir): State<PathBuf>,
    mut form: Multipart, // đọc body nên phải đứng cuối
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let mut note = None;
    let mut saved = None;

    // next_field() đọc lần lượt, field trước chưa đọc xong thì chưa có field sau
    while let Some(field) = form
        .next_field()
        .await
        .map_err(|e| (e.status(), e.body_text()))?
    {
        match field.name() {
            Some("note") => {
                note = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| (e.status(), e.body_text()))?,
                );
            }
            Some("file") => saved = Some(save(&dir, field).await?),
            _ => {} // bỏ qua field lạ
        }
    }

    let (name, size) = saved.ok_or((StatusCode::BAD_REQUEST, "thiếu field `file`".into()))?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "name": name, "size": size, "note": note })),
    ))
}

/// Ghi file theo từng mẩu (chunk). File 50 MB cũng chỉ tốn vài chục KB RAM,
/// còn `field.bytes()` sẽ nạp cả 50 MB vào bộ nhớ.
async fn save(dir: &FsPath, mut field: Field<'_>) -> Result<(String, u64), ApiError> {
    // KHÔNG dùng field.file_name() làm tên file: client có thể gửi "../../.ssh/authorized_keys"
    let name = Uuid::new_v4().to_string();
    let path = dir.join(&name);
    let mut file = File::create(&path).await.map_err(internal)?;
    let mut size = 0;

    let result = async {
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|e| (e.status(), e.body_text()))?
        {
            size += chunk.len() as u64;
            file.write_all(&chunk).await.map_err(internal)?;
        }
        // Ghi nốt phần còn trong bộ đệm, nếu không file có thể bị cụt
        file.flush().await.map_err(internal)
    }
    .await;

    if let Err(e) = result {
        // Client ngắt giữa chừng hoặc file quá lớn → dọn file dở dang
        let _ = tokio::fs::remove_file(&path).await;
        return Err(e);
    }
    Ok((name, size))
}

/// Tải về cũng theo từng mẩu: ReaderStream biến file thành Stream, Body gửi dần stream đó.
async fn download(
    State(dir): State<PathBuf>,
    Path(name): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let not_found = || (StatusCode::NOT_FOUND, "không có file này".to_string());

    // Tên hợp lệ luôn là UUID do server tạo. Parse được UUID thì chắc chắn không chứa "../"
    let name: Uuid = name.parse().map_err(|_| not_found())?;
    let file = File::open(dir.join(name.to_string()))
        .await
        .map_err(|_| not_found())?;

    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            // attachment: bắt trình duyệt tải về, không chạy thử nội dung (tránh XSS qua file HTML)
            (header::CONTENT_DISPOSITION, "attachment"),
        ],
        Body::from_stream(ReaderStream::new(file)),
    ))
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    tracing_subscriber::fmt::init();

    let dir = std::env::temp_dir().join("lesson-13-uploads");
    tokio::fs::create_dir_all(&dir).await?;
    println!("File được lưu tại {}", dir.display());

    let app = Router::new()
        // Mặc định Axum chỉ cho body tối đa 2 MB. Chỉ nới cho đúng route cần thiết.
        .route(
            "/upload",
            post(upload).layer(DefaultBodyLimit::max(MAX_UPLOAD)),
        )
        .route("/files/{name}", get(download))
        .with_state(dir);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    println!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app).await
}

// BÀI TẬP:
// 1. Chỉ nhận ảnh PNG: kiểm tra 8 byte đầu là 89 50 4E 47 0D 0A 1A 0A, sai thì trả 415.
//    Vì sao không nên tin header Content-Type do client gửi?
// 2. Cho phép upload nhiều file trong một request, trả về danh sách tên.
// 3. Thêm header Content-Length cho download (gợi ý: file.metadata().await).
