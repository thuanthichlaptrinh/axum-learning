# 01. Ownership: quyền sở hữu

> Thực hành: `cargo run -p rust-01-ownership`, bài tập ở `rust-basics/01-ownership/src/exercises.rs`

Ownership là khái niệm **quan trọng nhất** và cũng **khác biệt nhất** của Rust. Hiểu nó thì 80% lỗi compile khó hiểu sẽ trở nên dễ hiểu.

## 1. Vấn đề: ai dọn dẹp bộ nhớ?

Khi chương trình chạy, mọi dữ liệu (chuỗi, danh sách, object...) đều nằm trong **bộ nhớ (RAM)**. Dùng xong thì phải **trả lại** bộ nhớ đó, nếu không chương trình sẽ ngốn RAM mãi (memory leak).

Các ngôn ngữ giải quyết theo 3 cách:

| Cách | Ngôn ngữ | Ưu điểm | Nhược điểm |
| --- | --- | --- | --- |
| **Lập trình viên tự giải phóng** (`free`) | C, C++ | Nhanh, kiểm soát hoàn toàn | Dễ quên giải phóng (leak), giải phóng 2 lần, hoặc dùng sau khi đã giải phóng → crash, lỗ hổng bảo mật |
| **Garbage Collector (GC)**: một chương trình phụ định kỳ đi dọn rác | Java, JavaScript, Python, Go | Dễ dùng, không phải nghĩ | Tốn CPU/RAM thêm, đôi khi chương trình bị "khựng" lúc GC chạy |
| **Ownership**: compiler kiểm tra các quy tắc lúc biên dịch, tự chèn code giải phóng đúng chỗ | **Rust** | Nhanh như C, an toàn như Java, không cần GC | Phải học các quy tắc |

Rust chọn cách thứ 3. Cái giá là bạn phải tuân theo vài quy tắc, và compiler sẽ "cằn nhằn" khi bạn vi phạm.

## 2. Hiểu Stack và Heap trước đã

Chương trình có hai vùng nhớ chính:

```
STACK (ngăn xếp)                    HEAP (đống)
┌──────────────────┐                ┌──────────────────────────┐
│ x = 5            │                │                          │
│ y = true         │                │   "xin chào" ◄───┐       │
│ s = [ptr|len|cap]│ ───────────────┼──────────────────┘       │
└──────────────────┘                │                          │
 - Nhanh                            └──────────────────────────┘
 - Kích thước biết trước              - Chậm hơn một chút
 - Tự dọn khi hàm kết thúc            - Kích thước thay đổi được
                                      - CẦN ai đó dọn dẹp ← vấn đề nằm ở đây
```

- **Stack**: lưu dữ liệu nhỏ, kích thước cố định (`i32`, `bool`, `char`...). Tự động dọn khi hàm kết thúc, không có vấn đề gì.
- **Heap**: lưu dữ liệu có thể lớn lên hoặc thay đổi kích thước (`String`, `Vec`...). Trên stack chỉ giữ một "con trỏ" (địa chỉ) trỏ sang heap.

Ví dụ `let s = String::from("xin chào");`:

```
   Stack (biến s)              Heap
   ┌─────────┬───────┐         ┌───┬───┬───┬───┬───┬───┬───┬───┬───┐
   │ ptr     │ ──────┼────────►│ x │ i │ n │   │ c │ h │ à │ o │   │
   │ len = 9 │       │         └───┴───┴───┴───┴───┴───┴───┴───┴───┘
   │ cap = 9 │       │
   └─────────┴───────┘
```

**Câu hỏi then chốt:** vùng nhớ trên heap kia, **ai chịu trách nhiệm giải phóng**, và **khi nào**? Ownership trả lời câu hỏi đó.

## 3. Ba quy tắc của Ownership

1. Mỗi giá trị trong Rust có **một biến là chủ sở hữu (owner)**.
2. Tại mỗi thời điểm, **chỉ có đúng một owner**.
3. Khi owner **ra khỏi phạm vi (scope)**, giá trị bị **huỷ (drop)** và bộ nhớ được giải phóng.

### Ví dụ đời thường

Hãy hình dung giá trị là **một cuốn sách**:

- Cuốn sách luôn có **đúng một người chủ**.
- Bạn có thể **tặng** sách cho người khác (**move**). Sau đó nó không còn là của bạn, bạn không đọc được nữa.
- Bạn có thể **photo** ra một bản mới (**clone**). Khi đó mỗi người có một cuốn riêng.
- Bạn có thể **cho mượn** (**borrow**, bài 02). Người mượn đọc xong phải trả lại, sách vẫn là của bạn.
- Khi người chủ **rời đi** (ra khỏi scope), cuốn sách bị **bỏ vào thùng tái chế** (drop).

## 4. Scope và Drop

**Scope** (phạm vi) là vùng code mà biến còn sống, thường là trong cặp ngoặc `{ }`.

```rust
fn main() {
    {                                   // s chưa tồn tại
        let s = String::from("hello");  // s bắt đầu sống, cấp phát bộ nhớ trên heap
        println!("{s}");                // dùng s
    }                                   // ← s ra khỏi scope → Rust tự gọi drop → giải phóng heap
    // println!("{s}");                 // ❌ s không còn tồn tại
}
```

Bạn **không bao giờ phải gọi `free`**. Rust tự chèn lệnh giải phóng tại dấu `}`, và vì mỗi giá trị chỉ có một owner nên **giải phóng đúng một lần**, không thiếu, không thừa.

## 5. Move: chuyển quyền sở hữu

```rust
let s1 = String::from("hello");
let s2 = s1;          // quyền sở hữu CHUYỂN từ s1 sang s2
println!("{s2}");     // ✅
// println!("{s1}");  // ❌ error[E0382]: borrow of moved value: `s1`
```

Chuyện gì xảy ra trong bộ nhớ?

```
Sau `let s2 = s1;`

   s1 (đã vô hiệu)                   Heap
   ┌─────────┬─────┐
   │ ptr ────┼ ✗   │                 ┌───┬───┬───┬───┬───┐
   └─────────┴─────┘           ┌────►│ h │ e │ l │ l │ o │
   s2                          │     └───┴───┴───┴───┴───┘
   ┌─────────┬─────┐           │
   │ ptr ────┼─────┼───────────┘
   └─────────┴─────┘
```

Rust chỉ **copy phần trên stack** (con trỏ, độ dài, sức chứa), **không copy dữ liệu trên heap**. Như vậy s1 và s2 cùng trỏ vào một chỗ.

Nếu cả hai đều còn hiệu lực thì khi ra khỏi scope, cả s1 lẫn s2 đều sẽ giải phóng **cùng một vùng nhớ** → lỗi "double free" nguy hiểm. Rust ngăn điều đó bằng cách: **sau khi move, s1 bị vô hiệu hoá**. Compiler không cho bạn dùng s1 nữa.

### Đọc lỗi E0382

```
error[E0382]: borrow of moved value: `s1`
 --> src/main.rs:4:15
  |
2 |     let s1 = String::from("hello");
  |         -- move occurs because `s1` has type `String`, which does not implement the `Copy` trait
3 |     let s2 = s1;
  |              -- value moved here
4 |     println!("{s1}");
  |               ^^^^ value borrowed here after move
  |
help: consider cloning the value if the performance cost is acceptable
  |
3 |     let s2 = s1.clone();
  |                ++++++++
```

Lỗi nói rất rõ: s1 bị move ở dòng 3, rồi lại bị dùng ở dòng 4. Phần `help` gợi ý dùng `.clone()`.

## 6. Clone: sao chép thật sự

Nếu thật sự cần **hai bản độc lập**, dùng `.clone()`:

```rust
let s1 = String::from("hello");
let s2 = s1.clone();   // copy CẢ dữ liệu trên heap
println!("{s1} {s2}"); // ✅ cả hai đều dùng được
```

```
   s1 ──► [h|e|l|l|o]      (vùng nhớ 1)
   s2 ──► [h|e|l|l|o]      (vùng nhớ 2, bản sao riêng)
```

`clone()` **tốn thời gian và bộ nhớ** (phải copy dữ liệu). Rust bắt bạn ghi rõ `.clone()` để bạn **thấy được** chỗ nào đang tốn chi phí.

## 7. Copy: kiểu đơn giản thì không move

```rust
let x = 5;
let y = x;            // copy, không phải move
println!("{x} {y}");  // ✅ cả hai đều dùng được
```

Tại sao `i32` không bị move như `String`? Vì `i32` **nằm hoàn toàn trên stack** và rất nhỏ (4 byte). Copy nó rẻ như copy một con trỏ, và không có vùng heap nào phải giải phóng. Những kiểu như vậy implement trait **`Copy`**.

| Kiểu `Copy` (gán là sao chép) | Kiểu KHÔNG `Copy` (gán là move) |
| --- | --- |
| Số: `i32`, `u64`, `f64`... | `String` |
| `bool`, `char` | `Vec<T>` |
| Tuple/mảng chỉ chứa kiểu `Copy`: `(i32, bool)`, `[u8; 4]` | `Box<T>`, `HashMap`... |
| Tham chiếu chỉ đọc `&T` | Struct chứa bất kỳ field nào không `Copy` |

Quy tắc nhớ nhanh: **có dữ liệu trên heap thì move, không có thì copy**.

## 8. Ownership khi gọi hàm

**Truyền vào hàm cũng giống như gán**, nên cũng bị move:

```rust
fn takes_ownership(s: String) {
    println!("{s}");
}   // s bị drop ở đây, bộ nhớ được giải phóng

fn main() {
    let s = String::from("hello");
    takes_ownership(s);      // s bị MOVE vào hàm
    // println!("{s}");      // ❌ s đã thuộc về hàm, và đã bị drop

    let n = 5;
    makes_copy(n);           // i32 là Copy nên chỉ sao chép
    println!("{n}");         // ✅ vẫn dùng được
}

fn makes_copy(n: i32) {
    println!("{n}");
}
```

**Trả về từ hàm** thì chuyển quyền sở hữu ra ngoài:

```rust
fn gives_ownership() -> String {
    String::from("tặng bạn")   // quyền sở hữu chuyển cho nơi gọi
}

fn take_and_give_back(s: String) -> String {
    s                           // nhận vào rồi trả lại
}

fn main() {
    let a = gives_ownership();
    let b = take_and_give_back(a);   // a move vào, nhận lại thành b
    println!("{b}");
}
```

Nhưng truyền vào rồi lại trả ra mỗi lần chỉ để dùng tạm thì rất bất tiện. Giải pháp là **mượn (borrow)**, chủ đề của [bài 02](02-borrowing.md).

## 9. Move trong vòng lặp và collection

```rust
let names = vec![String::from("An"), String::from("Bình")];

for name in &names {      // &names: MƯỢN, names vẫn còn sau vòng lặp
    println!("{name}");
}

for name in names {       // names: MOVE từng phần tử ra
    println!("{name}");
}
// println!("{names:?}"); // ❌ names đã bị move hết
```

## 10. Vì sao điều này quan trọng với Axum?

Trong Axum bạn sẽ gặp ownership liên tục:

- Handler nhận `Json(body): Json<CreateUser>`: handler **sở hữu** `body`, muốn làm gì với nó cũng được.
- State phải `Clone` vì Axum cần **một bản cho mỗi request**. Bọc trong `Arc` để "clone" chỉ tốn chi phí tăng một bộ đếm (bài 07).
- `tokio::spawn(async move { ... })`: `move` chuyển quyền sở hữu biến vào task chạy nền.

## Lỗi hay gặp

| Lỗi | Nghĩa | Cách sửa thường gặp |
| --- | --- | --- |
| `E0382 borrow of moved value` | Dùng biến sau khi đã move nó đi | Mượn bằng `&x` thay vì move; hoặc `.clone()` nếu thật sự cần hai bản |
| `E0507 cannot move out of ... which is behind a shared reference` | Cố lấy quyền sở hữu từ thứ chỉ đang mượn | Dùng `.clone()`, hoặc chỉ mượn tiếp `&` |
| `E0505 cannot move out of x because it is borrowed` | Move biến trong khi còn người đang mượn nó | Dùng xong tham chiếu rồi mới move |

## Tóm tắt

- Mỗi giá trị có **đúng một owner**. Owner ra khỏi scope thì giá trị bị **drop**.
- Gán hoặc truyền vào hàm một kiểu có dữ liệu heap (`String`, `Vec`) là **move**: biến cũ không dùng được nữa.
- Muốn hai bản độc lập thì **`.clone()`** (tốn chi phí, phải ghi rõ).
- Kiểu nhỏ trên stack (`i32`, `bool`...) là **`Copy`**: gán là sao chép, không move.
- Muốn dùng tạm mà không lấy quyền sở hữu thì **mượn**: bài tiếp theo.

## Thực hành

```bash
cargo run -p rust-01-ownership     # xem demo, thử bỏ comment các dòng ❌
cargo test -p rust-01-ownership    # làm bài tập trong src/exercises.rs
```

**Tiếp theo:** [02. Borrowing](02-borrowing.md)
