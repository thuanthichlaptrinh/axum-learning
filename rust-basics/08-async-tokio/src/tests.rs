//! `start_paused = true`: Tokio dùng đồng hồ ảo, tự tua nhanh khi mọi task đang chờ.
//! Nhờ vậy test về thời gian chạy tức thì và kết quả luôn ổn định.

use std::time::Duration;

use tokio::time::Instant;

use crate::*;

#[tokio::test(start_paused = true)]
async fn ex1_fake_fetch() {
    let start = Instant::now();
    assert_eq!(fake_fetch(7, 200).await, "data-7");
    assert!(
        start.elapsed() >= Duration::from_millis(200),
        "phải sleep đủ thời gian"
    );
}

#[tokio::test(start_paused = true)]
async fn ex2_fetch_sequential() {
    let start = Instant::now();
    let result = fetch_sequential(&[1, 2, 3], 100).await;
    assert_eq!(result, vec!["data-1", "data-2", "data-3"]);
    assert!(
        start.elapsed() >= Duration::from_millis(300),
        "tuần tự phải mất ~300ms"
    );
}

#[tokio::test(start_paused = true)]
async fn ex3_fetch_concurrent() {
    let start = Instant::now();
    let result = fetch_concurrent(&[1, 2, 3], 100).await;
    assert_eq!(result, vec!["data-1", "data-2", "data-3"]);
    assert!(
        start.elapsed() < Duration::from_millis(150),
        "đồng thời phải mất ~100ms, thực tế {:?}",
        start.elapsed()
    );
}

#[tokio::test(start_paused = true)]
async fn ex4_with_timeout() {
    assert_eq!(with_timeout(50, 100).await, Ok("xong".to_string()));
    assert_eq!(with_timeout(500, 100).await, Err("timeout".to_string()));

    let start = Instant::now();
    let _ = with_timeout(10_000, 100).await;
    assert!(
        start.elapsed() < Duration::from_millis(200),
        "phải dừng ngay khi hết giờ"
    );
}

#[tokio::test(start_paused = true)]
async fn ex5_race() {
    assert_eq!(race(100, 300).await, "a");
    assert_eq!(race(300, 100).await, "b");
}

#[tokio::test(start_paused = true)]
async fn ex6_sum_via_channel() {
    assert_eq!(sum_via_channel(100).await, 5050);
    assert_eq!(sum_via_channel(0).await, 0);
}

#[tokio::test(start_paused = true)]
async fn ex7_shared_counter() {
    assert_eq!(shared_counter(10, 100).await, 1000);
}
