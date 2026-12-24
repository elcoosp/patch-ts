//! Benchmarks for the persistent project index: cold scan vs warm cache hit.

use criterion::{Criterion, criterion_group, criterion_main};
use patch_ts::knowledge;
use std::fs;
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

fn bench_cold_build(c: &mut Criterion) {
    let dir = fixture_project(30);
    c.bench_function("index_cold_build", |b| {
        b.iter(|| knowledge::build_project_index(dir.path()));
    });
}

fn bench_warm_cache_hit(c: &mut Criterion) {
    let dir = fixture_project(30);
    knowledge::load_or_build(dir.path(), false).unwrap();
    c.bench_function("index_warm_cache_hit", |b| {
        b.iter(|| knowledge::load_or_build(dir.path(), false).unwrap());
    });
}

criterion_group!(benches, bench_cold_build, bench_warm_cache_hit);
criterion_main!(benches);
