//! Bài 06: Collection (Vec, HashMap), Closure và Iterator
//!
//! Chạy:  cargo run -p rust-06-collections-closures
//! Bài tập: src/exercises.rs → cargo test -p rust-06-collections-closures
//! Lý thuyết: docs/rust-docs/06-collections-closures.md

use std::collections::HashMap;

fn main() {
    println!("== 1. Vec ==");
    let mut v = vec![3, 1, 2];
    v.push(5);
    v.sort();
    println!("{v:?}, phần tử [0] = {}, get(10) = {:?}", v[0], v.get(10));

    println!("\n== 2. HashMap ==");
    let mut scores: HashMap<&str, u32> = HashMap::new();
    scores.insert("An", 8);
    scores.insert("Bình", 6);
    // entry API: chèn nếu chưa có, rồi sửa
    *scores.entry("An").or_insert(0) += 1;
    *scores.entry("Chi").or_insert(0) += 7;
    let mut names: Vec<_> = scores.iter().collect();
    names.sort(); // HashMap không có thứ tự, sort để in ổn định
    println!("{names:?}");
    if let Some(s) = scores.get("Bình") {
        println!("Bình: {s}");
    }

    println!("\n== 3. Closure: hàm ẩn danh, bắt được biến xung quanh ==");
    let factor = 3;
    let multiply = |x: i32| x * factor; // bắt `factor` bằng tham chiếu
    println!("multiply(4) = {}", multiply(4));

    let mut count = 0;
    let mut inc = || count += 1; // FnMut: sửa biến bắt được
    inc();
    inc();
    println!("count = {count}");

    let name = String::from("An");
    let greet = move || format!("Chào {name}"); // move: lấy quyền sở hữu name
    println!("{}", greet());
    // println!("{name}"); // ❌ name đã move vào closure
    // → `move` rất hay gặp khi tokio::spawn hoặc thread::spawn

    println!("\n== 4. Iterator: lười (lazy), chỉ chạy khi được tiêu thụ ==");
    let numbers = [1, 2, 3, 4, 5, 6];
    let result: Vec<i32> = numbers
        .iter()
        .filter(|&&n| n % 2 == 0) // giữ số chẵn
        .map(|n| n * n) // bình phương
        .collect(); // tiêu thụ → Vec
    println!("bình phương số chẵn: {result:?}");

    let total: i32 = numbers.iter().sum();
    let max = numbers.iter().max();
    let any_big = numbers.iter().any(|&n| n > 5);
    let pos = numbers.iter().position(|&n| n == 4);
    println!("sum={total}, max={max:?}, any>5={any_big}, vị trí của 4={pos:?}");

    let words = ["rust", "axum", "tokio"];
    let joined = words
        .iter()
        .enumerate()
        .map(|(i, w)| format!("{}. {w}", i + 1))
        .collect::<Vec<_>>()
        .join(", ");
    println!("{joined}");

    println!("\n== 5. iter() vs iter_mut() vs into_iter() ==");
    let mut v = vec![1, 2, 3];
    for x in v.iter() {
        print!("{x} "); // &i32: chỉ đọc
    }
    for x in v.iter_mut() {
        *x *= 10; // &mut i32: sửa tại chỗ
    }
    let owned: Vec<String> = v.into_iter().map(|n| n.to_string()).collect(); // i32: lấy quyền sở hữu
    println!("→ {owned:?}");

    println!("\n→ Giờ hãy mở src/exercises.rs và làm bài tập.");
}
