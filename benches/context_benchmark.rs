//! Benchmark for the predictive context engine (`patch-ts context`).

use criterion::{Criterion, criterion_group, criterion_main};
use patch_ts::ast::RustLanguage;
use patch_ts::context::build_context;
use patch_ts::knowledge::KnowledgeGraph;
use std::fs;
use tempfile::TempDir;

fn fixture_source(functions: usize) -> String {
    use std::fmt::Write as _;
    let mut src = String::new();
    for i in 0..functions {
        let _ = write!(
            src,
            "/// Doc for fn_{i}.\nfn fn_{i}(x: u32) -> u32 {{\n    let scaled = x * {i};\n    scaled + 1\n}}\n\nfn call_{i}() {{ fn_{i}({i}); }}\n\n"
        );
    }
    src
}

fn bench_build_context(c: &mut Criterion) {
    let source = fixture_source(60);
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("lib.rs"), &source).unwrap();
    let kg = KnowledgeGraph::new();
    c.bench_function("context_build_rust_60_fns", |b| {
        b.iter(|| {
            let mut lang = RustLanguage::new();
            build_context(
                &source,
                "lib.rs",
                Some(120),
                None,
                Some(400),
                &mut lang,
                &kg,
            )
        });
    });
}

criterion_group!(benches, bench_build_context);
criterion_main!(benches);
