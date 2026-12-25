//! Benchmark for the WASM plugin host (`PluginHost`): component loading,
//! instantiation and the `repair` export call against the sample plugin.

use criterion::{Criterion, criterion_group, criterion_main};
use patch_ts::ast::{DelimiterError, Span};
use patch_ts::plugin::PluginHost;
use std::path::Path;

const FIXTURE: &str = "tests/fixtures/sample_plugin.wasm";
const SOURCE: &str = "fn foo() {} }\n";

fn sample_error() -> Vec<DelimiterError> {
    vec![DelimiterError::Extra {
        span: Span {
            start_byte: 12,
            end_byte: 13,
            start_line: 1,
            start_column: 13,
            end_line: 1,
            end_column: 14,
        },
        delimiter: '}',
    }]
}

fn bench_plugin_load(c: &mut Criterion) {
    c.bench_function("plugin_load_sample_component", |b| {
        b.iter(|| PluginHost::load(Path::new(FIXTURE)).unwrap());
    });
}

fn bench_plugin_repair(c: &mut Criterion) {
    let host = PluginHost::load(Path::new(FIXTURE)).unwrap();
    let errors = sample_error();
    c.bench_function("plugin_repair_instantiate_and_call", |b| {
        b.iter(|| host.repair(&errors, SOURCE).unwrap());
    });
}

criterion_group!(benches, bench_plugin_load, bench_plugin_repair);
criterion_main!(benches);
