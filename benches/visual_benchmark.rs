//! Benchmark for the v1.11.0 visual output paths (docs/patch-ts-v1.11.0.md
//! §5.3 performance budget): the CLI diff view with gutter, syntax colours
//! and word-level highlights, and the Markdown report renderers. The budget
//! asks for <10 ms per 500-line file (highlighting) and <5 ms per changed
//! line (word diff).

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use patch_ts::diff_view::{DiffViewOptions, render_diff_view};
use patch_ts::score::ReliabilityScore;
use patch_ts::scorecard::render_scorecard_md;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::hint::black_box;

/// 500-line file with 30 modified lines: the §5.3 reference workload.
fn bench_input() -> (String, String) {
    let lines = 500;
    let changes = 30;
    let step = lines / changes;
    let mut original = String::new();
    let mut patched = String::new();
    for i in 0..lines {
        if i % step == 0 {
            let _ = write!(
                original,
                "fn fn_{i}(x: u32) -> u32 {{\n    let scaled = x * {i};\n    scaled + 1\n}}\n"
            );
            let _ = write!(
                patched,
                "fn fn_{i}(y: u32) -> u32 {{\n    let scaled = y * {};\n    scaled + 2\n}}\n",
                i + 1
            );
        } else {
            let line = format!("fn plain_{i}() {{}}\n");
            original.push_str(&line);
            patched.push_str(&line);
        }
    }
    (original, patched)
}

fn bench_diff_view(c: &mut Criterion) {
    let (original, patched) = bench_input();
    let mut group = c.benchmark_group("diff_view");
    for (name, opts) in [
        (
            "colour_word_diff",
            DiffViewOptions {
                theme: None,
                colour: true,
                word_diff: true,
            },
        ),
        (
            "plain",
            DiffViewOptions {
                theme: None,
                colour: false,
                word_diff: false,
            },
        ),
    ] {
        group.bench_with_input(
            BenchmarkId::new("render_500_lines", name),
            &opts,
            |b, opts| {
                b.iter(|| {
                    black_box(render_diff_view(
                        black_box(&original),
                        black_box(&patched),
                        "rs",
                        opts,
                    ))
                });
            },
        );
    }
    group.finish();
}

fn bench_markdown_reports(c: &mut Criterion) {
    let mut dimensions = HashMap::new();
    for (name, value) in [
        ("syntax", 95u8),
        ("compile", 90),
        ("confidence", 80),
        ("uniqueness", 60),
        ("cross_file", 40),
        ("historical", 70),
    ] {
        dimensions.insert(name.to_string(), value);
    }
    let score = ReliabilityScore {
        overall: 82,
        dimensions,
    };
    c.bench_function("markdown/scorecard_render", |b| {
        b.iter(|| black_box(render_scorecard_md(black_box(&score))));
    });
}

criterion_group!(visual_bench, bench_diff_view, bench_markdown_reports);
criterion_main!(visual_bench);
