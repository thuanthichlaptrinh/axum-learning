//! cargo bench -p lesson-19-performance

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use lesson_19_performance::{slug_naive, slug_single_pass};

fn slugs(c: &mut Criterion) {
    let short = "Học Rust cùng Axum!".to_string();
    let long = short.repeat(50);

    let mut group = c.benchmark_group("slug");
    for title in [&short, &long] {
        // black_box: giấu giá trị khỏi compiler, nếu không nó có thể tính sẵn kết quả rồi bỏ cả hàm
        group.bench_with_input(BenchmarkId::new("naive", title.len()), title, |b, t| {
            b.iter(|| slug_naive(black_box(t)));
        });
        group.bench_with_input(
            BenchmarkId::new("single_pass", title.len()),
            title,
            |b, t| {
                b.iter(|| slug_single_pass(black_box(t)));
            },
        );
    }
    group.finish();
}

criterion_group!(benches, slugs);
criterion_main!(benches);
