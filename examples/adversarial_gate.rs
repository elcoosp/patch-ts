//! Adversarial gate stage through the library path (docs/patch-ts-v1.15.0.md
//! §4.2): the same check `gate --stages adversarial` runs — the patched
//! content must parse cleanly and deterministic syntax-fuzz corruptions must
//! be caught by the validator before anything reaches the test suite.
//!
//! Run with `cargo run --example adversarial_gate`.

use patch_ts::gate::gate_adversarial;
use std::path::Path;

fn main() {
    let valid = "fn main() {\n    let x = compute(1);\n    println!(\"{x}\");\n}\n";
    let broken = "fn main() {\n    let x = compute(1);\n";

    let tmp = tempfile::Builder::new()
        .prefix("patch-ts-example-")
        .suffix(".rs")
        .tempfile()
        .expect("temp file");

    std::fs::write(tmp.path(), valid).expect("write valid sample");
    let passed = gate_adversarial(Path::new(tmp.path()), valid, 5);
    println!(
        "valid content  -> passed: {}, {}",
        passed.passed, passed.details
    );

    std::fs::write(tmp.path(), broken).expect("write broken sample");
    let failed = gate_adversarial(Path::new(tmp.path()), broken, 5);
    println!(
        "broken content -> passed: {}, {}",
        failed.passed, failed.details
    );
}
