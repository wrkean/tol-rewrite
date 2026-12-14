use criterion::{Criterion, criterion_group, criterion_main};
use tolc::driver::run_source;

const FIB: &str = include_str!("programs/fib.tol");
const LOOP: &str = include_str!("programs/loop.tol");
const LIST: &str = include_str!("programs/list.tol");
const STRING: &str = include_str!("programs/string.tol");

fn run(source: &str) {
    let result = run_source(source);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

fn language_benchmarks(c: &mut Criterion) {
    let mut group = c.benchmark_group("language");
    group.sample_size(20);

    group.bench_function("fib_22", |b| b.iter(|| run(FIB)));
    group.bench_function("loop_1m", |b| b.iter(|| run(LOOP)));
    group.bench_function("list_100k", |b| b.iter(|| run(LIST)));
    group.bench_function("string_10k", |b| b.iter(|| run(STRING)));

    group.finish();
}

criterion_group!(benches, language_benchmarks);
criterion_main!(benches);
