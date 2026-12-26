//! Benchmark for the repair domain now living in `patch-ts-core`
//! (docs/patch-ts-v1.17.0.md slice 1): heuristic heal on a delimiter-broken
//! source and whitespace-relaxed matching on a noisy target.

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use patch_ts_core::ast::RustLanguage;
use patch_ts_core::matching::fuzzy_match_line;
use patch_ts_core::repair::heal::{HealOptions, Heuristic, heal_file};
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

fn bench_core_heal(c: &mut Criterion) {
    let mut group = c.benchmark_group("core_heal");
    // One missing closing brace at the end of a large source: the language
    // aware heuristic must locate it without scanning the whole file.
    let base = synthetic_source(400);
    let broken = format!("{base}\nfn dangling() {{\n");
    for (kind, label) in [(0usize, "LanguageAware"), (1usize, "Balanced")] {
        group.bench_with_input(
            BenchmarkId::new("heal_file", label),
            &broken,
            |b, source| {
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("bench.rs");
                b.iter(|| {
                    std::fs::write(&path, source).unwrap();
                    let mut lang = RustLanguage::new();
                    let options = HealOptions {
                        max_cost: 10,
                        heuristic: if kind == 0 {
                            Heuristic::LanguageAware
                        } else {
                            Heuristic::Balanced
                        },
                        apply: false,
                        incremental: true,
                    };
                    heal_file(&path, &options, &mut lang).unwrap()
                });
            },
        );
    }
    group.finish();
}

fn bench_core_matching(c: &mut Criterion) {
    let mut group = c.benchmark_group("core_matching");
    let base = synthetic_source(400);
    let lines: Vec<&str> = base.lines().collect();
    // The parameter-dropped variant only reaches ~0.56 confidence through the
    // relaxation cascade, so its leg runs at the 0.5 threshold it can actually
    // meet; the exact and whitespace legs match at the default 0.8.
    for (label, expected, threshold) in [
        ("exact", "fn func_7(a: usize, b: usize) -> usize {", 0.8),
        (
            "whitespace",
            "fn  func_7( a: usize,  b: usize ) -> usize {",
            0.8,
        ),
        ("missing", "fn func_7(a: usize) -> usize {", 0.5),
    ] {
        group.bench_with_input(
            BenchmarkId::new("fuzzy_match_line", label),
            &(expected, threshold),
            |b, (exp, threshold)| {
                b.iter(|| fuzzy_match_line(&lines, 30, exp, 8, *threshold, 0.5, &base).unwrap());
            },
        );
    }
    group.finish();
}

criterion_group!(benches, bench_core_heal, bench_core_matching);
criterion_main!(benches);
