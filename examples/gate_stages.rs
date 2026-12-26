//! The validation pipeline through the real `patch-ts-gate` crate
//! (docs/patch-ts-v1.17.0.md workspace slice 2): the stage registry, the
//! stage runners and the multi-agent review layer are exercised directly
//! through `patch_ts_gate::` — no re-export detour through the root package.
//!
//! Run with `cargo run --example gate_stages`.

use patch_ts_gate::gate::{STAGE_REGISTRY, run_gate_parallel};
use patch_ts_gate::review::run_review;

fn main() -> anyhow::Result<()> {
    println!("registered stages: {}", STAGE_REGISTRY.join(", "));

    let dir = tempfile::tempdir()?;
    let path = dir.path().join("demo.rs");
    let valid = "fn main() {\n    let answer = 42;\n}\n";
    std::fs::write(&path, valid)?;

    // The runners (§3.1 "stage registry + runners") execute each stage and
    // report per-stage verdicts.
    let stages: Vec<String> = ["syntax", "semdiff", "adversarial"]
        .iter()
        .map(|stage| (*stage).to_string())
        .collect();
    let result = run_gate_parallel(&stages, &path, valid, valid, 30, 1)?;
    for stage in &result.stages {
        println!(
            "{} {} – {}",
            if stage.passed { "✅" } else { "❌" },
            stage.name,
            stage.details
        );
    }
    anyhow::ensure!(result.passed, "gate must pass on unchanged valid content");

    // The review layer drives the same runners (§3.1 review.rs).
    let report = run_review(&path, valid, valid);
    println!("review action: {}", report.action);
    anyhow::ensure!(
        report.overall_passed,
        "review must approve unchanged valid content"
    );
    Ok(())
}
