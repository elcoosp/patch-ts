//! Benchmarks for the cross-file impact seam (docs/patch-ts-v1.10.0.md §3.6):
//! building the tree-sitter call graph over a project and running the
//! `cross_file` gate stage that consumes it.

use criterion::{Criterion, criterion_group, criterion_main};
use patch_ts::crossfile::build_project_call_graph;
use patch_ts::gate::run_gate;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

fn fixture_project(files: usize) -> TempDir {
    use std::fmt::Write as _;
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("src")).unwrap();
    for i in 0..files {
        let mut src = String::new();
        for j in 0..20 {
            let _ = writeln!(src, "fn fn_{i}_{j}(x: u32) -> u32 {{ x + {j} }}");
            let _ = writeln!(src, "fn call_{i}_{j}() {{ fn_{i}_{j}({j}); }}");
        }
        fs::write(dir.path().join("src").join(format!("mod_{i}.rs")), src).unwrap();
    }
    dir
}

fn bench_graph_build(c: &mut Criterion) {
    let dir = fixture_project(30);
    c.bench_function("crossfile_graph_build", |b| {
        b.iter(|| build_project_call_graph(dir.path()));
    });
}

fn bench_cross_file_gate_stage(c: &mut Criterion) {
    let dir = fixture_project(30);
    let lib = dir.path().join("src/mod_0.rs");
    let old = fs::read_to_string(&lib).unwrap();
    let new = old.replace("fn_0_0", "fn_0_0_renamed");
    let stages = ["cross_file".to_string()];
    c.bench_function("crossfile_gate_stage", |b| {
        b.iter(|| {
            run_gate(
                &stages,
                Path::new(&lib),
                old.as_str(),
                new.as_str(),
                1,
                patch_ts::gate::ADVERSARIAL_DEFAULT_ITERATIONS,
            )
            .unwrap()
        });
    });
}

criterion_group!(
    crossfile_benches,
    bench_graph_build,
    bench_cross_file_gate_stage
);
criterion_main!(crossfile_benches);
