//! Benchmark for the TUI diff review render path (`patch-ts patch --tui`,
//! docs/patch-ts-v1.2.0.md BRS UC-1) and its semantic highlight computation
//! (docs/patch-ts-v1.10.0.md §3.2). Renders the real widget path
//! (`TuiApp::render_preview`, same `ui()` as the interactive loop) into an
//! in-memory backend over a large multi-function diff.

use criterion::{Criterion, criterion_group, criterion_main};
use patch_ts::tui::{TuiApp, semantic_highlight_lines};

fn fixture_source(functions: usize) -> String {
    use std::fmt::Write as _;
    let mut src = String::new();
    for i in 0..functions {
        let _ = write!(
            src,
            "/// Doc for fn_{i}.\nfn fn_{i}(x: u32) -> u32 {{\n    let scaled = x * {i};\n    scaled + 1\n}}\n\n"
        );
    }
    src
}

fn bench_input() -> (String, String) {
    let original = fixture_source(80);
    // One signature change plus one trailing added entity: a realistic
    // proposed patch for the review flow.
    let patched = format!(
        "{}fn added_tail() -> u32 {{\n    42\n}}\n",
        original.replace("fn fn_10(x: u32)", "fn fn_10(y: u32, z: u32)")
    );
    (original, patched)
}

fn bench_render_preview(c: &mut Criterion) {
    let (original, patched) = bench_input();
    c.bench_function("tui_render_preview_80_fns", |b| {
        b.iter(|| {
            let mut app = TuiApp::new(original.clone(), patched.clone(), "rs");
            app.render_preview(120, 48).unwrap();
        });
    });
}

fn bench_semantic_highlight_lines(c: &mut Criterion) {
    let (original, patched) = bench_input();
    c.bench_function("tui_semantic_highlight_80_fns", |b| {
        b.iter(|| semantic_highlight_lines(&original, &patched, "rs"));
    });
}

criterion_group!(
    benches,
    bench_render_preview,
    bench_semantic_highlight_lines
);
criterion_main!(benches);
