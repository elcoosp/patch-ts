//! Benchmark for the MCP surface now living in `patch-ts-mcp`
//! (docs/patch-ts-v1.17.0.md workspace slice 4): tool-catalogue schema
//! building and the dispatch path of the heaviest tools — `patch` through
//! the CLI crate's handler, `gate` through the gate runners and a resource
//! read — via the crate's own API.

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use patch_ts_mcp::handlers::{dispatch_tool, tool_definitions};
use patch_ts_mcp::resources::read_resource;
use std::fmt::Write as _;
use std::hint::black_box;

fn synthetic_source(functions: usize) -> String {
    let mut source = String::new();
    for i in 0..functions {
        let _ = write!(
            source,
            "fn func_{i}(a: usize, b: usize) -> usize {{\n    let x = a + b;\n    let y = a * b;\n    x + y\n}}\n"
        );
    }
    source
}

fn bench_mcp_tools(c: &mut Criterion) {
    let mut group = c.benchmark_group("mcp_tools");
    let source = synthetic_source(400);
    let patched = source.replace("let x = a + b;", "let x = a + b + 1;");

    group.bench_function("tool_definitions", |b| {
        b.iter(tool_definitions);
    });

    // The `patch` tool is the full CLI patch pipeline: content-based match,
    // tree-sitter verification and the JSON report.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("bench.rs");
    std::fs::write(&file, &source).unwrap();
    let file_str = file.to_str().unwrap().to_string();
    group.bench_function(BenchmarkId::new("dispatch_patch", "400fn"), |b| {
        b.iter(|| {
            dispatch_tool(
                "patch",
                &serde_json::json!({
                    "file": file_str,
                    "old": "let x = a + b;",
                    "new": "let x = a + b + 1;"
                }),
                &serde_json::json!(1),
            )
        });
    });
    let _ = patched;

    group.bench_function(BenchmarkId::new("dispatch_gate", "syntax"), |b| {
        b.iter(|| {
            dispatch_tool(
                "gate",
                &serde_json::json!({"file": file_str, "stages": "syntax"}),
                &serde_json::json!(1),
            )
        });
    });

    group.bench_function(BenchmarkId::new("dispatch_semdiff", "400fn"), |b| {
        b.iter(|| {
            dispatch_tool(
                "semdiff",
                &serde_json::json!({"old": black_box(&source), "new": black_box(&patched), "lang": "rs"}),
                &serde_json::json!(1),
            )
        });
    });

    group.bench_function("read_knowledge_resource", |b| {
        b.iter(|| read_resource("patch-ts://knowledge/func_1", &serde_json::json!(1)));
    });

    group.finish();
}

criterion_group!(benches, bench_mcp_tools);
criterion_main!(benches);
