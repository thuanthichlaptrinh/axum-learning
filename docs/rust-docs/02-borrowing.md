# 02. Borrowing, slice và lifetime

> Thực hành: `cargo run -p rust-02-borrowing`, bài tập ở `rust-basics/02-borrowing/src/exercises.rs`

## 1. Vấn đề

Ở bài 01, muốn hàm dùng một `String` thì phải move nó vào. Muốn dùng tiếp thì hàm phải trả lại:

```rust
fn calculate_length(s: String) -> (String, usize) {
    let len = s.len();
    (s, len)               // phải trả s lại, rất phiền
}
```

Thực tế ta chỉ muốn **cho hàm xem** chuỗi, không muốn tặng nó. Đó là **borrowing (mượn)**.

## 2. Tham chiếu `&`: mượn để đọc

```rust
fn calculate_length(s: &String) -> usize {   // nhận một tham chiếu
    s.len()
}   // s chỉ là tham chiếu nên KHÔNG drop dữ liệu

fn main() {
    let s1 = String::from("hello");
    let len = calculate_length(&s1);   // &s1: cho mượn
    println!("'{s1}' dài {len}");      // ✅ s1 vẫn là của main
}
```

```
   s (tham chiếu)          s1 (owner)                 Heap
   ┌───────┐               ┌─────────┬───┐            ┌───┬───┬───┬───┬───┐
   │ ptr ──┼──────────────►│ ptr ────┼───┼───────────►│ h │ e │ l │ l │ o │
   └───────┘               │ len = 5 │   │            └───┴───┴───┴───┴───┘
                           │ cap = 5 │   │
                           └─────────┴───┘
```

Tham chiếu là **một con trỏ tới owner**, không sở hữu dữ liệu. Trở lại ví dụ cuốn sách: bạn **cho bạn bè mượn đọc**, sách vẫn là của bạn.

`&` ở hai chỗ có nghĩa khác nhau:

- Trong kiểu: `&String` là "tham chiếu tới một String".
- Trong biểu thức: `&s1` là "tạo một tham chiếu tới s1".

## 3. Tham chiếu `&mut`: mượn để sửa

Tham chiếu `&` mặc định **chỉ đọc**. Muốn sửa thì cần `&mut`:

```rust
fn change(s: &mut String) {
    s.push_str(", world");
}

fn main() {
    let mut s = String::from("hello");   // bản thân biến phải là mut
    change(&mut s);                      // cho mượn để sửa
    println!("{s}");                     // hello, world
}
```

## 4. Quy tắc mượn (Borrowing rules) ⚠️

Tại **một thời điểm**, với một dữ liệu, bạn chỉ được chọn **MỘT** trong hai:

- **Nhiều** tham chiếu đọc `&T`, **HOẶC**
- **Đúng một** tham chiếu ghi `&mut T`.

Và: tham chiếu **luôn phải hợp lệ**, không được trỏ tới dữ liệu đã bị drop.

### Ví dụ đời thường

Một tài liệu Google Docs:

- **Nhiều người cùng xem** cùng lúc thì không sao.
- **Một người đang sửa** thì không ai khác được xem hay sửa cùng lúc. Nếu không, người xem có thể thấy nội dung "sửa dở", và hai người sửa cùng lúc sẽ đè lên nhau.

### Tại sao cần quy tắc này?

Nó ngăn **data race**: một nơi đang đọc trong khi nơi khác đang sửa, dẫn tới kết quả sai hoặc crash. Ở ngôn ngữ khác đây là loại bug cực khó tìm. Rust **chặn ngay lúc compile**.

Ví dụ kinh điển:

```rust
let mut v = vec![1, 2, 3];
let first = &v[0];       // mượn đọc phần tử đầu
v.push(4);               // ❌ mượn ghi trong khi `first` còn đang dùng
println!("{first}");
```

Vì sao nguy hiểm? `push` có thể làm Vec **hết chỗ**, phải xin vùng nhớ mới lớn hơn và chuyển dữ liệu sang. Khi đó `first` sẽ trỏ vào **vùng nhớ cũ đã bị giải phóng**. Rust không cho phép điều đó xảy ra:

```
error[E0502]: cannot borrow `v` as mutable because it is also borrowed as immutable
  |
2 |     let first = &v[0];
  |                  - immutable borrow occurs here
3 |     v.push(4);
  |     ^^^^^^^^^ mutable borrow occurs here
4 |     println!("{first}");
  |               ------- immutable borrow later used here
```

### Tham chiếu "hết hạn" ở lần dùng cuối

Một tham chiếu chỉ được tính là "đang mượn" **đến lần cuối nó được dùng**, chứ không phải đến cuối scope:

```rust
let mut v = vec![1, 2, 3];
let first = &v[0];
println!("{first}");   // lần dùng cuối của `first`
v.push(4);             // ✅ OK: `first` đã hết hạn
```

## 5. Slice: mượn một phần

**Slice** là tham chiếu tới **một đoạn liên tiếp** của dữ liệu.

```rust
let s = String::from("xin chào rust");
let xin: &str = &s[0..3];     // "xin"
let rest: &str = &s[4..];     // từ byte 4 tới hết

let arr = [10, 20, 30, 40, 50];
let mid: &[i32] = &arr[1..4]; // [20, 30, 40]
```

```
s:     [x][i][n][ ][c][h][à]...
        ▲     ▲
xin ────┘ len=3
```

⚠️ Chỉ số của chuỗi tính theo **byte**, không phải ký tự. Chữ có dấu như "à" chiếm 2 byte. Cắt giữa một ký tự sẽ **panic**. Muốn xử lý theo ký tự thì dùng `.chars()`, hoặc `split_whitespace()`.

### `&str` chính là một slice chuỗi

- Chuỗi literal `"hello"` có kiểu `&'static str`: một slice trỏ vào dữ liệu nằm sẵn trong file chương trình.
- `&String` tự chuyển thành `&str` được.

Vì vậy **tham số hàm nên nhận `&str`** thay vì `&String`, để nhận được cả hai loại:

```rust
fn first_word(s: &str) -> &str {
    s.split_whitespace().next().unwrap_or("")
}

first_word("chuỗi literal");          // ✅
first_word(&String::from("String"));  // ✅
```

Tương tự, nhận `&[T]` thay vì `&Vec<T>`.

## 6. Lifetime: tham chiếu sống được bao lâu?

Quy tắc: **tham chiếu không được sống lâu hơn dữ liệu nó trỏ tới**. Nếu không, ta có "dangling reference" (tham chiếu treo):

```rust
let r;
{
    let x = 5;
    r = &x;          // ❌ x sẽ chết ở dấu } bên dưới
}
println!("{r}");     // r trỏ vào x đã chết
```

```
error[E0597]: `x` does not live long enough
```

**Lifetime** là cách Rust theo dõi "tham chiếu này hợp lệ trong bao lâu". Phần lớn thời gian compiler **tự suy ra**, bạn không phải viết gì.

### Khi nào phải viết lifetime?

Khi hàm **nhận nhiều tham chiếu và trả về một tham chiếu**, compiler không biết kết quả "mượn" từ tham số nào:

```rust
// ❌ error[E0106]: missing lifetime specifier
fn longest(x: &str, y: &str) -> &str {
    if x.len() > y.len() { x } else { y }
}
```

Ta phải nói rõ:

```rust
fn longest<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() > y.len() { x } else { y }
}
```

Đọc là: "có một khoảng thời gian `'a`; `x` và `y` đều sống ít nhất bằng `'a`; kết quả cũng chỉ được dùng trong `'a`". Nói cách khác, **kết quả sống không lâu hơn tham số ngắn ngủi nhất**.

⚠️ Lifetime **không thay đổi** thời gian sống của dữ liệu. Nó chỉ là **chú thích** để compiler kiểm tra.

```rust
let a = String::from("dài hơn");
let result;
{
    let b = String::from("ngắn");
    result = longest(&a, &b);
    println!("{result}");   // ✅ b còn sống
}
// println!("{result}");    // ❌ b đã chết, mà result có thể là b
```

### Struct chứa tham chiếu

```rust
struct Excerpt<'a> {
    part: &'a str,
}
```

Nghĩa là: một `Excerpt` không được sống lâu hơn chuỗi mà `part` trỏ tới.

### `'static`

`'static` nghĩa là "sống suốt chương trình". Chuỗi literal có kiểu `&'static str`. Bạn sẽ gặp `'static` khi dùng `tokio::spawn`: task chạy nền có thể sống lâu hơn hàm tạo ra nó, nên không được mượn biến cục bộ. Phải **move** dữ liệu vào bằng `async move`.

## 7. Mẹo khi "đánh nhau" với borrow checker

1. **Đọc kỹ lỗi**: compiler chỉ rõ chỗ mượn, chỗ dùng, chỗ xung đột.
2. **Thu hẹp thời gian mượn**: dùng xong tham chiếu sớm, hoặc đặt nó trong một khối `{ }` riêng.
3. **Trả về dữ liệu sở hữu** (`String`, `Vec`) thay vì tham chiếu nếu lifetime quá rối.
4. **`.clone()`** khi dữ liệu nhỏ. Lúc mới học, clone không có gì sai. Tối ưu sau.
5. Không chắc thì **nhận `&T`**, chỉ dùng `&mut T` khi thật sự cần sửa.

## 8. Liên hệ với Axum

- Handler thường nhận dữ liệu **sở hữu** (`Json<T>`, `Path<u64>`), nên ít phải lo lifetime.
- Khi khoá `RwLock` để đọc state, tham chiếu `guard` phải được **thả trước `.await`**. Đó cũng là một dạng quy tắc mượn (xem docs Axum bài 04).
- `&str` vs `String`, `&[T]` vs `Vec<T>` xuất hiện ở khắp nơi khi viết hàm tiện ích.

## Lỗi hay gặp

| Lỗi | Nghĩa |
| --- | --- |
| `E0502 cannot borrow as mutable because it is also borrowed as immutable` | Vừa mượn đọc vừa mượn ghi cùng lúc |
| `E0499 cannot borrow as mutable more than once at a time` | Hai tham chiếu `&mut` cùng lúc |
| `E0596 cannot borrow as mutable, as it is not declared as mutable` | Quên `let mut` |
| `E0597 does not live long enough` | Tham chiếu sống lâu hơn dữ liệu |
| `E0106 missing lifetime specifier` | Hàm trả về tham chiếu mà compiler không biết mượn từ đâu, cần thêm `'a` |
| `E0515 cannot return reference to local variable` | Trả về tham chiếu tới biến cục bộ sắp chết, hãy trả về dữ liệu sở hữu |

## Tóm tắt

- `&T`: mượn đọc, được nhiều cái cùng lúc. `&mut T`: mượn ghi, chỉ một cái.
- Không được vừa đọc vừa ghi cùng lúc: chặn data race ngay lúc compile.
- Slice (`&str`, `&[T]`) là mượn một đoạn. Tham số hàm nên dùng slice.
- Lifetime đảm bảo tham chiếu không sống lâu hơn dữ liệu. Thường compiler tự suy ra; chỉ ghi `'a` khi trả về tham chiếu từ nhiều nguồn.

## Thực hành

```bash
cargo run -p rust-02-borrowing
cargo test -p rust-02-borrowing
```

**Tiếp theo:** [03. Struct, Enum, match](03-structs-enums.md)
