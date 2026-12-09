//! Bài 07: Smart pointer và đa luồng (bài tập kèm lời giải và giải thích)
//!
//! Chạy test: cargo test -p rust-07-smart-pointers-concurrency
//! Muốn tự luyện lại: xoá thân một hàm, thay bằng `todo!()` rồi viết lại cho test xanh.
//! Lý thuyết: docs/rust-docs/07-smart-pointers-concurrency.md

use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex, mpsc},
    thread,
};

/// Enum đệ quy. Không có Box thì `List` chứa `List` chứa `List`...
/// và compiler không tính được kích thước. Box có kích thước cố định
/// (chỉ là một con trỏ), phần còn lại của danh sách nằm trên heap.
#[derive(Debug)]
pub enum List {
    Cons(i32, Box<List>),
    Nil,
}

impl List {
    pub fn from_slice(values: &[i32]) -> List {
        match values {
            [] => List::Nil,
            // Slice pattern: tách phần tử đầu (first) và phần còn lại (rest)
            [first, rest @ ..] => List::Cons(*first, Box::new(List::from_slice(rest))),
        }
    }
}

/// Bài 1: Tổng List bằng đệ quy.
///
/// Ý chính: Box "trong suốt": `next` có kiểu &Box<List> nhưng truyền vào
/// sum_list (nhận &List) vẫn được, nhờ Rust tự dereference (deref coercion).
pub fn sum_list(list: &List) -> i32 {
    match list {
        // Cons(1, Cons(2, Cons(3, Nil))) = 1 + (2 + (3 + 0))
        List::Cons(value, next) => value + sum_list(next),
        List::Nil => 0, // điểm dừng của đệ quy
    }
}

/// Bài 2: Nhiều con trỏ cùng trỏ tới một dữ liệu.
///
/// Ý chính: Rc::clone KHÔNG copy vector, chỉ tăng bộ đếm tham chiếu.
/// Vector chỉ bị giải phóng khi con trỏ Rc CUỐI CÙNG bị drop.
pub fn share(v: Vec<i32>, n: usize) -> Vec<Rc<Vec<i32>>> {
    let shared = Rc::new(v); // v move vào Rc, bộ đếm = 1

    // Tạo n con trỏ. Sau khi hàm kết thúc, `shared` bị drop (bộ đếm giảm 1),
    // nên bộ đếm cuối cùng đúng bằng n (test kiểm tra strong_count == 3).
    // `_` trong closure: không cần dùng số thứ tự.
    (0..n).map(|_| Rc::clone(&shared)).collect()
}

/// Bài 3: Interior mutability với RefCell.
///
/// Ý chính: `log(&self)` sửa được dữ liệu dù chỉ có tham chiếu đọc.
/// RefCell kiểm tra quy tắc mượn LÚC CHẠY: nếu đang borrow() mà lại
/// borrow_mut() thì panic.
pub struct Logger {
    messages: RefCell<Vec<String>>,
}

impl Logger {
    pub fn new() -> Self {
        Self {
            messages: RefCell::new(Vec::new()),
        }
    }

    pub fn log(&self, msg: &str) {
        // borrow_mut(): mượn sửa, trả về một "guard" dùng như &mut Vec.
        // Guard bị drop ở cuối câu lệnh, lượt mượn kết thúc ngay.
        self.messages.borrow_mut().push(msg.to_string());
    }

    pub fn messages(&self) -> Vec<String> {
        // borrow(): mượn đọc. clone() để trả bản sao ra ngoài,
        // vì không trả tham chiếu vào bên trong RefCell được (guard sắp bị drop).
        self.messages.borrow().clone()
    }

    pub fn count(&self) -> usize {
        self.messages.borrow().len()
    }
}

impl Default for Logger {
    fn default() -> Self {
        Self::new()
    }
}

/// Bài 4: Chia việc cho nhiều luồng.
///
/// Ý chính: `thread::scope` cho phép luồng MƯỢN dữ liệu (`chunk` là &[i64]),
/// vì Rust đảm bảo mọi luồng trong scope kết thúc TRƯỚC khi scope kết thúc.
/// Với `thread::spawn` thường thì phải move dữ liệu sở hữu vào (ví dụ chunk.to_vec()).
pub fn parallel_sum(data: Vec<i64>, threads: usize) -> i64 {
    // Kích thước mỗi phần, làm tròn lên. Ví dụ 10 phần tử, 3 luồng → mỗi phần 4.
    // .max(1): chunks(0) sẽ panic, nên đảm bảo size tối thiểu là 1 (khi data rỗng).
    let size = data.len().div_ceil(threads.max(1)).max(1);

    thread::scope(|s| {
        // Bước 1: tạo TẤT CẢ luồng trước (để chúng chạy song song)
        let handles: Vec<_> = data
            .chunks(size) // chia slice thành các phần liên tiếp
            .map(|chunk| s.spawn(move || chunk.iter().sum::<i64>()))
            .collect(); // collect ngay để mọi luồng được spawn

        // Bước 2: chờ từng luồng (join) rồi cộng kết quả.
        // join() trả Result: Err nếu luồng bị panic; unwrap() để panic theo.
        handles.into_iter().map(|h| h.join().unwrap()).sum()
    })
    // Lỗi hay gặp: nếu .map(spawn).map(join) trong CÙNG MỘT chuỗi iterator thì
    // mỗi luồng bị join ngay sau khi spawn, thành ra chạy tuần tự!
}

/// Bài 5: Bộ đếm chung giữa nhiều luồng.
///
/// Ý chính: Arc để NHIỀU luồng cùng sở hữu; Mutex để mỗi lúc CHỈ MỘT luồng được sửa.
pub fn concurrent_increment(threads: usize, per_thread: usize) -> usize {
    let counter = Arc::new(Mutex::new(0));

    let handles: Vec<_> = (0..threads)
        .map(|_| {
            // Mỗi luồng cần Arc của riêng nó (Arc::clone chỉ tăng bộ đếm).
            // Shadowing: biến `counter` mới bên trong closure.
            let counter = Arc::clone(&counter);
            thread::spawn(move || {
                // move: luồng sở hữu bản Arc này
                for _ in 0..per_thread {
                    // lock(): chờ tới lượt, trả về guard. unwrap() vì lock lỗi khi
                    // một luồng khác panic lúc đang giữ khoá (poison).
                    // Guard bị drop cuối câu lệnh → tự mở khoá.
                    *counter.lock().unwrap() += 1;
                }
            })
        })
        .collect();

    for h in handles {
        h.join().unwrap(); // chờ mọi luồng xong rồi mới đọc kết quả
    }

    *counter.lock().unwrap()
}

/// Bài 6: Truyền dữ liệu qua channel.
///
/// Ý chính: thay vì chia sẻ bộ nhớ, các luồng GỬI dữ liệu cho nhau.
/// mpsc = multiple producer (nhiều bên gửi), single consumer (một bên nhận).
pub fn collect_squares(workers: usize) -> Vec<usize> {
    let (tx, rx) = mpsc::channel(); // tx: đầu gửi, rx: đầu nhận

    for i in 0..workers {
        let tx = tx.clone(); // mỗi luồng một đầu gửi riêng
        thread::spawn(move || {
            tx.send(i * i).unwrap();
        }); // tx của luồng bị drop khi luồng kết thúc
    }

    // QUAN TRỌNG: drop đầu gửi gốc. Vòng lặp nhận bên dưới chỉ kết thúc khi
    // TẤT CẢ đầu gửi bị drop. Quên dòng này thì chương trình treo mãi.
    drop(tx);

    // rx.into_iter(): nhận lần lượt cho đến khi channel đóng
    let mut results: Vec<usize> = rx.into_iter().collect();

    // Các luồng chạy song song nên thứ tự nhận KHÔNG xác định → sắp xếp lại
    results.sort();
    results
}
