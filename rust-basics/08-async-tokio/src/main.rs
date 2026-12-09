//! Bài 08: Async/await và Tokio
//!
//! Chạy:  cargo run -p rust-08-async-tokio
//! Bài tập: src/exercises.rs → cargo test -p rust-08-async-tokio
//! Lý thuyết: docs/rust-docs/08-async-tokio.md

use std::{sync::Arc, time::Duration};

use tokio::{
    sync::{Mutex, mpsc},
    time::{Instant, sleep, timeout},
};

/// Giả lập gọi API mất `ms` mili giây
async fn fetch(name: &str, ms: u64) -> String {
    sleep(Duration::from_millis(ms)).await; // nhường CPU cho task khác trong lúc chờ
    format!("{name} ({ms}ms)")
}

#[tokio::main]
async fn main() {
    println!("== 1. Tuần tự: chờ xong cái này mới chạy cái kia ==");
    let start = Instant::now();
    let a = fetch("A", 300).await;
    let b = fetch("B", 300).await;
    println!("{a}, {b} → mất {:?}", start.elapsed()); // ~600ms

    println!("\n== 2. join!: chạy đồng thời, chờ tất cả ==");
    let start = Instant::now();
    let (a, b) = tokio::join!(fetch("A", 300), fetch("B", 300));
    println!("{a}, {b} → mất {:?}", start.elapsed()); // ~300ms

    println!("\n== 3. Future lười: tạo ra chưa chạy, phải .await ==");
    let fut = fetch("lười", 10); // chưa chạy gì cả
    println!("đã tạo future, giờ mới await...");
    println!("{}", fut.await);

    println!("\n== 4. tokio::spawn: chạy task nền (giống thread nhưng rất nhẹ) ==");
    let handle = tokio::spawn(async { fetch("task nền", 100).await });
    println!("main làm việc khác trong lúc chờ...");
    println!("kết quả: {}", handle.await.unwrap());

    println!("\n== 5. select!: lấy kết quả của cái xong TRƯỚC, huỷ cái còn lại ==");
    tokio::select! {
        r = fetch("nhanh", 100) => println!("thắng: {r}"),
        r = fetch("chậm", 500) => println!("thắng: {r}"),
    }

    println!("\n== 6. timeout ==");
    match timeout(Duration::from_millis(100), fetch("rất chậm", 1000)).await {
        Ok(r) => println!("xong: {r}"),
        Err(_) => println!("quá thời gian!"),
    }

    println!("\n== 7. Channel giữa các task ==");
    let (tx, mut rx) = mpsc::channel(10);
    tokio::spawn(async move {
        for i in 1..=3 {
            tx.send(i).await.unwrap();
        }
        // tx bị drop ở đây → rx.recv() trả None, vòng lặp dưới kết thúc
    });
    while let Some(n) = rx.recv().await {
        println!("  nhận {n}");
    }

    println!("\n== 8. Chia sẻ state giữa các task: Arc<Mutex<T>> ==");
    let counter = Arc::new(Mutex::new(0));
    let mut handles = vec![];
    for _ in 0..5 {
        let counter = Arc::clone(&counter);
        handles.push(tokio::spawn(async move {
            *counter.lock().await += 1;
        }));
    }
    for h in handles {
        h.await.unwrap();
    }
    println!("counter = {}", *counter.lock().await);

    println!("\n→ Đây chính là nền tảng của Axum: mỗi request là một task Tokio.");
    println!("→ Giờ hãy mở src/exercises.rs và làm bài tập.");
}
