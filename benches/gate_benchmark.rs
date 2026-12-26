//! Benchmark for the validation pipeline now living in `patch-ts-gate`
//! (docs/patch-ts-v1.17.0.md workspace slice 2): stage-runner cost over a
//! synthetic 400-function source, via the crate's own `run_gate_parallel`.

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use patch_ts_gate::gate::run_gate_parallel;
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

fn bench_gate_stages(c: &mut Criterion) {
    let mut group = c.benchmark_group("gate_stages");
    let valid = synthetic_source(400);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bench.rs");
    std::fs::write(&path, &valid).unwrap();
    let stage_sets: [Vec<String>; 2] = [
        vec!["syntax".to_string()],
        vec![
            "syntax".to_string(),
            "semdiff".to_string(),
            "adversarial".to_string(),
        ],
    ];
    for stages in &stage_sets {
        let label = stages.join("+");
        group.bench_with_input(
            BenchmarkId::new("run_gate_parallel", &label),
            stages,
            |b, stages| {
                b.iter(|| {
                    let result = run_gate_parallel(stages, &path, &valid, &valid, 30, 1).unwrap();
                    black_box(result);
                });
            },
        );
    }
    group.finish();
}

criterion_group!(benches, bench_gate_stages);
criterion_main!(benches);
