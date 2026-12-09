//! Bài 08: Async và Tokio (bài tập kèm lời giải và giải thích)
//!
//! Chạy test: cargo test -p rust-08-async-tokio
//! Muốn tự luyện lại: xoá thân một hàm, thay bằng `todo!()` rồi viết lại cho test xanh.
//! Lý thuyết: docs/rust-docs/08-async-tokio.md

use std::{sync::Arc, time::Duration};

use tokio::{
    sync::{Mutex, mpsc},
    time::{sleep, timeout},
};

/// Bài 1: Hàm async cơ bản.
///
/// Ý chính: `async fn` trả về một Future. Gọi `fake_fetch(1, 100)` CHƯA chạy gì;
/// phải `.await` thì mới chạy.
pub async fn fake_fetch(id: u64, delay_ms: u64) -> String {
    // tokio::time::sleep: chờ KHÔNG chặn thread. Trong lúc chờ, các task khác vẫn chạy.
    // (std::thread::sleep thì chặn cả thread, không bao giờ dùng trong code async)
    sleep(Duration::from_millis(delay_ms)).await;
    format!("data-{id}")
}

/// Bài 2: Tuần tự.
///
/// Ý chính: `.await` trong vòng lặp nghĩa là chờ xong cái này rồi mới bắt đầu cái sau.
/// 3 id × 100ms = 300ms.
pub async fn fetch_sequential(ids: &[u64], delay_ms: u64) -> Vec<String> {
    // with_capacity: cấp phát sẵn đủ chỗ, tránh Vec phải nới rộng nhiều lần
    let mut results = Vec::with_capacity(ids.len());
    for &id in ids {
        // `&id`: pattern gỡ &, để id là u64
        results.push(fake_fetch(id, delay_ms).await);
    }
    results
}

/// Bài 3: Đồng thời.
///
/// Ý chính: BẮT ĐẦU tất cả trước, CHỜ sau. Mọi task chạy cùng lúc nên
/// 3 id × 100ms vẫn chỉ mất khoảng 100ms.
pub async fn fetch_concurrent(ids: &[u64], delay_ms: u64) -> Vec<String> {
    // Bước 1: spawn tất cả. tokio::spawn nhận một Future và chạy nó như task nền,
    // trả về JoinHandle (vé để lấy kết quả sau). Task bắt đầu chạy NGAY.
    let handles: Vec<_> = ids
        .iter()
        // fake_fetch(id, delay_ms) tạo Future; truyền thẳng vào spawn.
        // Future này sở hữu id, delay_ms (u64 là Copy) nên thoả điều kiện 'static.
        .map(|&id| tokio::spawn(fake_fetch(id, delay_ms)))
        .collect();

    // Bước 2: chờ từng handle THEO THỨ TỰ, nên kết quả giữ đúng thứ tự ids.
    // Lúc chờ handle đầu tiên thì các task kia cũng đang chạy song song rồi.
    let mut results = Vec::with_capacity(handles.len());
    for h in handles {
        // h.await trả Result: Err nếu task bị panic
        results.push(h.await.expect("task bị panic"));
    }
    results

    // Sai lầm hay gặp: `for id in ids { tokio::spawn(...).await }` sẽ thành tuần tự,
    // vì mỗi task bị await ngay sau khi spawn.
}

/// Bài 4: Giới hạn thời gian.
pub async fn with_timeout(work_ms: u64, timeout_ms: u64) -> Result<String, String> {
    // `async { ... }`: khối async, tạo ra một Future ngay tại chỗ (chưa chạy)
    let work = async {
        sleep(Duration::from_millis(work_ms)).await;
        "xong".to_string()
    };

    // timeout(thời gian, future):
    //   - future xong kịp → Ok(kết quả)
    //   - hết giờ         → Err(Elapsed), và future bị HUỶ (drop), không chạy tiếp
    timeout(Duration::from_millis(timeout_ms), work)
        .await
        .map_err(|_| "timeout".to_string()) // đổi lỗi Elapsed thành String của mình
}

/// Bài 5: Chạy đua.
///
/// Ý chính: select! chờ NHIỀU future cùng lúc. Cái nào xong TRƯỚC thì chạy nhánh đó,
/// các future còn lại bị huỷ.
pub async fn race(a_ms: u64, b_ms: u64) -> &'static str {
    tokio::select! {
        // cú pháp: <pattern> = <future> => <kết quả>
        // `_` vì sleep trả về () và ta không cần giá trị đó
        _ = sleep(Duration::from_millis(a_ms)) => "a",
        _ = sleep(Duration::from_millis(b_ms)) => "b",
    }
}

/// Bài 6: Producer/consumer qua channel.
pub async fn sum_via_channel(n: u64) -> u64 {
    // channel(16): hàng đợi chứa tối đa 16 tin. Đầy thì `send().await` sẽ CHỜ
    // (backpressure: bên gửi không thể nhanh hơn bên nhận quá nhiều).
    let (tx, mut rx) = mpsc::channel(16);

    // Producer chạy ở task riêng. `async move`: task sở hữu tx và n.
    tokio::spawn(async move {
        for i in 1..=n {
            // send trả Err nếu bên nhận đã bị drop → dừng gửi
            if tx.send(i).await.is_err() {
                break;
            }
        }
        // Task kết thúc → tx bị drop → channel đóng → recv() bên dưới trả None
    });

    // Consumer: chạy ngay trong hàm hiện tại
    let mut total = 0;
    // recv().await: chờ tin tiếp theo; None khi channel đã đóng VÀ hết tin
    while let Some(x) = rx.recv().await {
        total += x;
    }
    total
}

/// Bài 7: State chung giữa các task.
///
/// Ý chính: giống bài 07 (Arc<Mutex>) nhưng với task thay vì thread.
/// Dùng tokio::sync::Mutex thì `.lock().await` không chặn thread trong lúc chờ khoá.
pub async fn shared_counter(tasks: usize, per_task: usize) -> usize {
    let counter = Arc::new(Mutex::new(0));

    let handles: Vec<_> = (0..tasks)
        .map(|_| {
            let counter = Arc::clone(&counter); // mỗi task một Arc
            tokio::spawn(async move {
                for _ in 0..per_task {
                    *counter.lock().await += 1; // lock của Tokio phải .await
                }
            })
        })
        .collect();

    for h in handles {
        h.await.expect("task bị panic");
    }

    *counter.lock().await
}
