# Rust basics: giai đoạn 0

Bài tập nền tảng Rust trước khi học Axum. **Đọc lý thuyết trước** ở [docs/rust-docs](../docs/rust-docs/README.md), sau đó mới làm bài ở đây.

| Crate | Lý thuyết | Chủ đề |
| --- | --- | --- |
| `rust-01-ownership` | [01](../docs/rust-docs/01-ownership.md) | Move, clone, copy, drop |
| `rust-02-borrowing` | [02](../docs/rust-docs/02-borrowing.md) | `&`, `&mut`, slice, lifetime |
| `rust-03-structs-enums` | [03](../docs/rust-docs/03-structs-enums.md) | Struct, enum, match, Option |
| `rust-04-error-handling` | [04](../docs/rust-docs/04-error-handling.md) | Result, `?`, kiểu lỗi riêng |
| `rust-05-traits-generics` | [05](../docs/rust-docs/05-traits-generics.md) | Trait, generic, `dyn Trait` |
| `rust-06-collections-closures` | [06](../docs/rust-docs/06-collections-closures.md) | Vec, HashMap, closure, iterator |
| `rust-07-smart-pointers-concurrency` | [07](../docs/rust-docs/07-smart-pointers-concurrency.md) | Box, Rc, RefCell, Arc, Mutex, thread |
| `rust-08-async-tokio` | [08](../docs/rust-docs/08-async-tokio.md) | async/await, spawn, select, channel |

## Mỗi crate gồm

```
src/
├── main.rs        # demo có giải thích: cargo run -p <crate>
├── exercises.rs   # bài tập, đã có lời giải kèm comment giải thích từng bước
├── tests.rs       # test kiểm tra từng bài
└── lib.rs         # khai báo module
```

## Cách học

```bash
cargo run -p rust-01-ownership        # 1. xem demo
cargo test -p rust-01-ownership       # 2. chạy test, tất cả phải xanh
cargo test -p rust-01-ownership ex3   # chỉ chạy test của bài 3
```

Đọc `exercises.rs` cùng với bài lý thuyết. Khi đã hiểu, hãy **tự luyện lại**: xoá thân một hàm, thay bằng `todo!()`, rồi viết lại cho đến khi test xanh. Viết lại bằng tay là cách nhớ lâu nhất.
