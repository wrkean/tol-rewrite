use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use tolc::vm::value::Value;

fn value_benchmarks(c: &mut Criterion) {
    let mut group = c.benchmark_group("value");

    group.bench_function("clone_int", |b| {
        b.iter(|| black_box(Value::Int(42)).clone());
    });

    group.bench_function("clone_str", |b| {
        let value = Value::str("Kumusta, mundo");
        b.iter(|| black_box(&value).clone());
    });

    group.bench_function("add_int", |b| {
        b.iter(|| {
            black_box(Value::Int(1))
                .plus(black_box(Value::Int(2)))
                .unwrap()
        });
    });

    group.bench_function("add_str", |b| {
        let left = Value::str("Kumusta, ");
        let right = Value::str("mundo");
        b.iter(|| {
            black_box(left.clone())
                .plus(black_box(right.clone()))
                .unwrap()
        });
    });

    group.bench_function("equals_str", |b| {
        let left = Value::str("Kumusta, mundo");
        let right = Value::str("Kumusta, mundo");
        b.iter(|| black_box(&left).equals(black_box(&right)));
    });

    group.finish();
}

criterion_group!(benches, value_benchmarks);
criterion_main!(benches);
