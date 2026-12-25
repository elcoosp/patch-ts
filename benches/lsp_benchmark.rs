//! Benchmark for the LSP gate stage's deterministic paths
//! (docs/patch-ts-v1.16.0.md §3.1/§3.2): language-server resolution
//! (table + PATH scan) and the Shadow Editor pre/post diagnostic diff that
//! decides whether a patch introduced new errors.

use criterion::{Criterion, criterion_group, criterion_main};
use patch_ts::gate::{LspGateConfig, default_server_chain, diff_diagnostics, resolve_lsp_server};
use patch_ts::lsp_client::{Diagnostic, Position, Range};
use std::hint::black_box;

fn diagnostic(line: u32, message: &str) -> Diagnostic {
    Diagnostic {
        range: Range {
            start: Position { line, character: 0 },
            end: Position {
                line,
                character: 12,
            },
        },
        severity: Some(1),
        message: message.to_string(),
        source: Some("bench".to_string()),
    }
}

fn bench_lsp(c: &mut Criterion) {
    c.bench_function("gate/lsp_server_resolution", |b| {
        b.iter(|| {
            let chain = default_server_chain(black_box("rs"));
            black_box(resolve_lsp_server(chain, &LspGateConfig::default()));
        });
    });

    // Shadow diff over a realistically sized diagnostic set: 2_000 baseline
    // errors, of which 50 are new in the patched content.
    let pre: Vec<Diagnostic> = (0..2_000)
        .map(|i| diagnostic(i, &format!("baseline error {i}")))
        .collect();
    let mut post: Vec<Diagnostic> = (0..1_950)
        .map(|i| diagnostic(i, &format!("baseline error {i}")))
        .collect();
    post.extend((0..50).map(|i| diagnostic(5_000 + i, &format!("new error {i}"))));

    c.bench_function("gate/lsp_shadow_diff_2000", |b| {
        b.iter(|| black_box(diff_diagnostics(black_box(&pre), black_box(&post))));
    });
}

criterion_group!(lsp_bench, bench_lsp);
criterion_main!(lsp_bench);
