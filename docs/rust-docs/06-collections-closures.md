# 06. Collection, Closure và Iterator

> Thực hành: `cargo run -p rust-06-collections-closures`, bài tập ở `rust-basics/06-collections-closures/src/exercises.rs`

## 1. Collection phổ biến

| Kiểu | Giống | Dùng khi |
| --- | --- | --- |
| `Vec<T>` | Array/List | Danh sách có thứ tự, thêm bớt ở cuối |
| `HashMap<K, V>` | Dictionary/Object/Map | Tra cứu theo key, không cần thứ tự |
| `BTreeMap<K, V>` | Map có thứ tự | Cần key luôn được sắp xếp |
| `HashSet<T>` | Set | Tập không trùng lặp |
| `VecDeque<T>` | Queue | Thêm/bớt ở cả hai đầu |
| `String` | | Chuỗi (thực chất là `Vec<u8>` chứa UTF-8 hợp lệ) |

### Vec

```rust
let mut v: Vec<i32> = Vec::new();
let mut v = vec![1, 2, 3];      // macro tạo nhanh

v.push(4);                      // thêm vào cuối
v.pop();                        // lấy ra phần tử cuối → Option<i32>
v.len();
v.is_empty();
v.sort();
v.contains(&2);

let third = v[2];               // PANIC nếu không có phần tử thứ 3
let third = v.get(2);           // Option<&i32>: an toàn
```

### HashMap

```rust
use std::collections::HashMap;

let mut scores: HashMap<String, u32> = HashMap::new();
scores.insert("An".to_string(), 8);

if let Some(s) = scores.get("An") {      // get trả về Option<&V>
    println!("{s}");
}

// Entry API: "nếu chưa có thì chèn, rồi sửa"
*scores.entry("Bình".to_string()).or_insert(0) += 1;

for (name, score) in &scores {           // thứ tự KHÔNG xác định
    println!("{name}: {score}");
}
```

Ownership vẫn áp dụng: `insert(key, value)` **move** key và value vào map.

## 2. Closure: hàm ẩn danh

Closure là một hàm **không có tên**, viết ngắn gọn, và **bắt được biến xung quanh**.

```rust
let add_one = |x: i32| x + 1;          // một dòng
let add = |a, b| a + b;                // kiểu tự suy ra
let complex = |x: i32| -> i32 {        // nhiều dòng
    let y = x * 2;
    y + 1
};

println!("{}", add_one(5));            // 6
```

So với JavaScript: `|x| x + 1` tương đương `x => x + 1`.

### Bắt biến từ môi trường

```rust
let factor = 3;
let multiply = |x| x * factor;   // dùng `factor` bên ngoài
println!("{}", multiply(4));     // 12
```

Có ba cách closure "bắt" biến, tương ứng ba trait:

| Trait | Closure làm gì với biến bắt được | Gọi được |
| --- | --- | --- |
| `Fn` | Chỉ **đọc** (mượn `&`) | Nhiều lần |
| `FnMut` | **Sửa** (mượn `&mut`) | Nhiều lần, closure phải là `mut` |
| `FnOnce` | **Lấy quyền sở hữu** rồi tiêu thụ | Một lần |

```rust
let mut count = 0;
let mut inc = || count += 1;   // FnMut
inc();
inc();
println!("{count}");           // 2
```

### `move`: chuyển quyền sở hữu vào closure

```rust
let name = String::from("An");
let greet = move || format!("Chào {name}");   // name bị MOVE vào closure
// println!("{name}");                         // ❌ name không còn ở đây
```

⚠️ `move` cực kỳ phổ biến khi làm việc với thread và Tokio:

```rust
tokio::spawn(async move {
    // task này có thể sống lâu hơn hàm hiện tại
    // nên phải SỞ HỮU mọi thứ nó dùng
});
```

### Hàm nhận và trả về closure

```rust
fn apply<F: Fn(i32) -> i32>(v: &[i32], f: F) -> Vec<i32> {
    v.iter().map(|&x| f(x)).collect()
}
apply(&[1, 2], |x| x * 10);   // [10, 20]

fn make_adder(n: i32) -> impl Fn(i32) -> i32 {
    move |x| x + n            // move để closure giữ n sau khi hàm kết thúc
}
let add5 = make_adder(5);
add5(10);                     // 15
```

Trong Axum, `middleware::from_fn(...)`, `HandleErrorLayer::new(|err| ...)`, `.map_err(|e| ...)` đều nhận closure.

## 3. Iterator: xử lý dãy dữ liệu

Iterator là thứ cho phép **duyệt lần lượt** từng phần tử. Thay vì vòng lặp `for` với biến tạm, ta **nối các bước xử lý**:

```rust
let numbers = vec![1, 2, 3, 4, 5, 6];

// Cách vòng lặp
let mut result = Vec::new();
for n in &numbers {
    if n % 2 == 0 {
        result.push(n * n);
    }
}

// Cách iterator: đọc như một câu
let result: Vec<i32> = numbers
    .iter()                     // bắt đầu duyệt
    .filter(|&&n| n % 2 == 0)   // giữ số chẵn
    .map(|n| n * n)             // bình phương
    .collect();                 // gom lại thành Vec
```

### Iterator "lười" (lazy) ⚠️

`filter`, `map`... **chưa chạy gì cả**. Chúng chỉ tạo ra một "kế hoạch". Phải có bước **tiêu thụ** (`collect`, `sum`, `for`...) thì mới thực sự chạy:

```rust
numbers.iter().map(|n| println!("{n}"));      // ⚠️ không in gì! Compiler cảnh báo
numbers.iter().for_each(|n| println!("{n}")); // ✅ in ra
```

Iterator của Rust nhanh ngang vòng lặp viết tay, nên cứ dùng thoải mái.

### Ba cách bắt đầu duyệt

| Method | Mỗi phần tử là | Sau đó collection |
| --- | --- | --- |
| `.iter()` | `&T` (mượn đọc) | Vẫn dùng được |
| `.iter_mut()` | `&mut T` (mượn sửa) | Vẫn dùng được, đã bị sửa |
| `.into_iter()` | `T` (lấy quyền sở hữu) | **Không còn** |

`for x in &v` tương đương `.iter()`, `for x in v` tương đương `.into_iter()`.

### Các method hay dùng

| Biến đổi (lazy) | Ý nghĩa |
| --- | --- |
| `map(f)` | Biến đổi từng phần tử |
| `filter(f)` | Giữ phần tử thoả điều kiện |
| `filter_map(f)` | Vừa lọc vừa biến đổi (f trả `Option`) |
| `enumerate()` | Kèm chỉ số: `(i, x)` |
| `zip(other)` | Ghép đôi với iterator khác |
| `skip(n)`, `take(n)` | Bỏ qua n phần tử đầu / chỉ lấy n phần tử (phân trang!) |
| `rev()` | Đảo ngược |
| `cloned()`, `copied()` | `&T` → `T` |

| Tiêu thụ (chạy thật) | Trả về |
| --- | --- |
| `collect()` | `Vec`, `HashMap`, `String`... (theo kiểu bạn ghi) |
| `sum()`, `count()`, `max()`, `min()` | Số / `Option` |
| `find(f)` | `Option` phần tử đầu tiên thoả mãn |
| `any(f)`, `all(f)` | `bool` |
| `position(f)` | `Option<usize>` |
| `fold(init, f)` | Gộp thành một giá trị |
| `for_each(f)` | `()` |

`collect` cần biết gom thành kiểu gì: ghi kiểu cho biến (`let v: Vec<_> = ...`) hoặc dùng "turbofish" `.collect::<Vec<_>>()`.

## 4. Liên hệ với Axum

```rust
// Lọc và phân trang danh sách todo (Project 1)
let items: Vec<Todo> = todos
    .values()
    .filter(|t| query.completed.is_none_or(|c| t.completed == c))
    .skip((page - 1) * limit)
    .take(limit)
    .cloned()
    .collect();
```

## Tóm tắt

- `Vec` cho danh sách, `HashMap` cho tra cứu theo key; dùng `.get()` để lấy an toàn.
- Closure `|x| x + 1` là hàm ẩn danh bắt được biến; `move` để lấy quyền sở hữu, rất hay dùng với Tokio.
- `Fn` / `FnMut` / `FnOnce` cho biết closure đọc, sửa hay tiêu thụ biến bắt được.
- Iterator nối các bước `filter → map → collect`; **lười**, phải tiêu thụ mới chạy.
- `iter()` mượn, `iter_mut()` mượn sửa, `into_iter()` lấy quyền sở hữu.

## Thực hành

```bash
cargo run -p rust-06-collections-closures
cargo test -p rust-06-collections-closures
```

**Tiếp theo:** [07. Smart pointer và đa luồng](07-smart-pointers-concurrency.md)
