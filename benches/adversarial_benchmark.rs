//! Benchmark for the adversarial gate stage (docs/patch-ts-v1.15.0.md §4.2):
//! the parse + corruption-detection cost `gate --stages adversarial` adds on
//! a multi-function file.

use criterion::{Criterion, criterion_group, criterion_main};
use patch_ts::gate::gate_adversarial;
use std::fmt::Write as _;
use std::hint::black_box;
use std::path::Path;

fn fixture_source(functions: usize) -> String {
    let mut src = String::new();
    for i in 0..functions {
        let _ = write!(
            src,
            "/// Doc for fn_{i}.\nfn fn_{i}(x: u32) -> u32 {{\n    let scaled = x * {i};\n    scaled + 1\n}}\n\n"
        );
    }
    src
}

fn bench_adversarial(c: &mut Criterion) {
    let src = fixture_source(80);
    let tmp = tempfile::Builder::new()
        .prefix("patch-ts-bench-")
        .suffix(".rs")
        .tempfile()
        .unwrap();
    std::fs::write(tmp.path(), &src).unwrap();
    c.bench_function("gate/adversarial_stage", |b| {
        b.iter(|| {
            black_box(gate_adversarial(
                Path::new(tmp.path()),
                black_box(&src),
                black_box(5),
            ))
        });
    });
}

criterion_group!(adversarial_bench, bench_adversarial);
criterion_main!(adversarial_bench);
