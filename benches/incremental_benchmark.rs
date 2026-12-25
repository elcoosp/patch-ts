//! Benchmark for incremental parsing (docs/patch-ts-v1.10.0.md §3.3): a full
//! re-parse of a grown source versus a re-parse that reuses the previous tree
//! through `Language::parse_incremental`.

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use patch_ts::ast::{Language, RustLanguage};
use std::fmt::Write as _;

fn synthetic_source(functions: usize) -> String {
    let mut source = String::new();
    for i in 0..functions {
        let _ = writeln!(
            source,
            "fn func_{i}(a: usize, b: usize) -> usize {{\n    let x = a + b;\n    let y = a * b;\n    x + y\n}}\n"
        );
    }
    source
}

fn bench_reparse(c: &mut Criterion) {
    let mut group = c.benchmark_group("reparse");
    let base = synthetic_source(400);
    let mut lang = RustLanguage::new();
    let old = lang.parse(&base);
    for (label, grown) in [
        ("append_tail", format!("{base}\nfn appended() {{}}\n")),
        (
            "edit_head",
            base.replacen("let x = a + b;", "let x = a + b + 1;", 1),
        ),
    ] {
        group.bench_with_input(BenchmarkId::new("full", label), &grown, |b, source| {
            b.iter(|| lang.parse(source));
        });
        group.bench_with_input(
            BenchmarkId::new("incremental", label),
            &grown,
            |b, source| {
                b.iter(|| lang.parse_incremental(source, &old));
            },
        );
    }
    group.finish();
}

criterion_group!(benches, bench_reparse);
criterion_main!(benches);
