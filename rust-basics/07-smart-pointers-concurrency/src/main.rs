//! Bài 07: Smart pointer (Box, Rc, RefCell, Arc, Mutex) và đa luồng
//!
//! Chạy:  cargo run -p rust-07-smart-pointers-concurrency
//! Bài tập: src/exercises.rs → cargo test -p rust-07-smart-pointers-concurrency
//! Lý thuyết: docs/rust-docs/07-smart-pointers-concurrency.md

use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::Duration,
};

fn main() {
    println!("== 1. Box<T>: đặt dữ liệu lên heap ==");
    let b = Box::new(5);
    println!("b = {b}");

    println!("\n== 2. Rc<T>: nhiều chủ sở hữu (một luồng) ==");
    let shared = Rc::new(String::from("dữ liệu chung"));
    let a = Rc::clone(&shared); // chỉ tăng bộ đếm, không copy dữ liệu
    let b = Rc::clone(&shared);
    println!("strong_count = {}", Rc::strong_count(&shared));
    drop(a);
    println!("sau drop(a): {}", Rc::strong_count(&shared));
    println!("b vẫn đọc được: {b}");

    println!("\n== 3. RefCell<T>: sửa dữ liệu qua tham chiếu &self (kiểm tra lúc chạy) ==");
    let log = RefCell::new(Vec::new());
    log.borrow_mut().push("lần 1");
    log.borrow_mut().push("lần 2");
    println!("log = {:?}", log.borrow());
    // let r1 = log.borrow_mut(); let r2 = log.borrow_mut(); // ❌ panic lúc chạy: đã mượn ghi

    println!("\n== 4. thread::spawn và move ==");
    let data = [1, 2, 3];
    let handle = thread::spawn(move || {
        // move: luồng mới lấy quyền sở hữu `data`
        data.iter().sum::<i32>()
    });
    println!("tổng từ luồng khác: {}", handle.join().unwrap());

    println!("\n== 5. Arc<Mutex<T>>: chia sẻ và sửa dữ liệu giữa nhiều luồng ==");
    let counter = Arc::new(Mutex::new(0));
    let mut handles = vec![];
    for _ in 0..10 {
        let counter = Arc::clone(&counter);
        handles.push(thread::spawn(move || {
            let mut n = counter.lock().unwrap(); // khoá
            *n += 1;
        })); // guard `n` bị drop → tự mở khoá
    }
    for h in handles {
        h.join().unwrap();
    }
    println!("counter = {}", *counter.lock().unwrap());

    println!("\n== 6. Channel: các luồng gửi tin nhắn cho nhau ==");
    let (tx, rx) = mpsc::channel();
    for id in 0..3 {
        let tx = tx.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(10 * (3 - id)));
            tx.send(format!("worker {id} xong")).unwrap();
        });
    }
    drop(tx); // đóng bản gốc, để vòng lặp dưới kết thúc khi mọi worker xong
    for msg in rx {
        println!("  {msg}");
    }

    println!("\n== 7. Vì sao Axum hay dùng Arc? ==");
    println!("  State của Axum được clone cho mỗi request, chạy trên nhiều luồng.");
    println!("  → Arc để chia sẻ rẻ, Mutex/RwLock khi cần sửa: Arc<RwLock<HashMap<..>>>.");

    println!("\n→ Giờ hãy mở src/exercises.rs và làm bài tập.");
}
