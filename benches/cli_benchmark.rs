//! Benchmark for the CLI surface now living in `patch-ts-cli`
//! (docs/patch-ts-v1.17.0.md workspace slice 3): visual diff view and
//! syntax-highlighting cost over a synthetic Rust source, via the crate's
//! own API.

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use patch_ts_cli::diff_view::{DiffViewOptions, render_diff_view};
use patch_ts_cli::highlight::highlight;
use std::fmt::Write as _;
use std::hint::black_box;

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

fn bench_cli_visual(c: &mut Criterion) {
    let mut group = c.benchmark_group("cli_visual");
    let original = synthetic_source(400);
    let patched = original.replace("let x = a + b;", "let x = a + b + 1;");

    group.bench_function(BenchmarkId::new("render_diff_view", "400fn"), |b| {
        b.iter(|| {
            render_diff_view(
                black_box(&original),
                black_box(&patched),
                "rs",
                &DiffViewOptions::default(),
            )
        });
    });
    group.bench_function(BenchmarkId::new("render_diff_view_plain", "400fn"), |b| {
        b.iter(|| {
            render_diff_view(
                black_box(&original),
                black_box(&patched),
                "rs",
                &DiffViewOptions {
                    colour: false,
                    ..DiffViewOptions::default()
                },
            )
        });
    });
    group.bench_function(BenchmarkId::new("highlight", "400fn"), |b| {
        b.iter(|| highlight(black_box(&original), "rs", "dark"));
    });
    group.finish();
}

// Slice 5 of the workspace refactor (docs/patch-ts-v1.17.0.md §4 Phase 1):
// the moved handler group — the entity lister over the `Language` trait and
// the predictive context engine behind `patch-ts context`.
fn bench_cli_handlers(c: &mut Criterion) {
    let mut group = c.benchmark_group("cli_handlers");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sample.rs");
    let source = synthetic_source(200);
    std::fs::write(&file, &source).unwrap();

    group.bench_function(BenchmarkId::new("entity_list", "200fn"), |b| {
        b.iter(|| {
            let args = patch_ts_cli::cli::types::EntityArgs {
                action: patch_ts_cli::cli::types::EntityAction::List {
                    file: file.to_string_lossy().into_owned(),
                    json: false,
                },
            };
            patch_ts_cli::cli::entity::handle_entity(black_box(&args))
        });
    });
    group.bench_function(BenchmarkId::new("context_bundle", "200fn"), |b| {
        b.iter(|| {
            patch_ts_core::context::context_for_file(black_box(&file), Some(5), None, Some(400))
        });
    });
    group.finish();
}

criterion_group!(benches, bench_cli_visual, bench_cli_handlers);
criterion_main!(benches);
