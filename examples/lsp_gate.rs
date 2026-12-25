//! LSP gate stage through the library path (docs/patch-ts-v1.16.0.md §3.1
//! and §3.2): the same check `gate --stages lsp` runs — resolve the file's
//! language server, snapshot baseline and patched diagnostics in one server
//! session, and fail the stage when the patch would introduce new errors.
//!
//! Without a language server on PATH the stage degrades to a passing skip,
//! which this example also demonstrates, so it is safe to run anywhere.
//!
//! Run with `cargo run --example lsp_gate`.

use patch_ts::gate::{LspGateConfig, gate_lsp, run_gate_with_lsp};
use std::path::Path;

fn main() {
    let tmp = tempfile::Builder::new()
        .prefix("patch-ts-lsp-example-")
        .suffix(".rs")
        .tempfile()
        .expect("temp file");
    let clean = "fn main() {\n    let x = compute(1);\n}\n";
    let patched_with_new_error =
        "fn main() {\n    let x = compute(1);\n    eval(\"rm -rf /\");\n}\n";
    std::fs::write(tmp.path(), clean).expect("write sample");

    // Library-level helper: baseline vs patched in one server session.
    let result = gate_lsp(
        Path::new(tmp.path()),
        clean,
        patched_with_new_error,
        &LspGateConfig::default(),
        30,
    );
    println!(
        "gate_lsp      -> passed: {}, {}",
        result.passed, result.details
    );

    // Gate-runner integration: the stage is reachable through run_stage, so
    // `gate --stages lsp` and `review`/`evolve` pipelines resolve it too.
    let run = run_gate_with_lsp(
        &["lsp".to_string()],
        Path::new(tmp.path()),
        clean,
        patched_with_new_error,
        30,
        5,
        &LspGateConfig::default(),
    )
    .expect("gate run");
    for stage in &run.stages {
        println!("run_gate_with_lsp -> {}: {}", stage.name, stage.details);
    }
}
