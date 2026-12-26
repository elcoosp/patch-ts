//! Slice 2 of docs/patch-ts-v1.17.0.md §4 Phase 1 ("Move source files from
//! `src/` into their target crates"): the validation pipeline must be
//! genuinely implemented in the `patch-ts-gate` crate, not re-exported from
//! the root package.
//!
//! Pinned plan lines:
//! - §3.1: `patch-ts-gate` holds "gate.rs — stage registry + runners" plus
//!   `score.rs`, `review.rs`, `evolve.rs` and `security.rs`.
//! - §3.1: `crossfile.rs` (call graph & impact analysis) belongs to
//!   `patch-ts-core`, which the gate's `cross_file` stage consumes.
//! - §2 G5: "All existing CLI commands ... remain unchanged."

use std::fs;

use patch_ts_gate::gate::{STAGE_REGISTRY, run_gate};

/// docs/patch-ts-v1.17.0.md §3.1: gate.rs is the "stage registry + runners"
/// of the gate crate. The registry must enumerate every stage the runner
/// dispatches and must live in the gate crate itself — the re-export shell
/// this slice replaces could not satisfy the path.
#[test]
fn gate_crate_owns_the_stage_registry() {
    for stage in [
        "syntax",
        "compile",
        "cross_file",
        "semdiff",
        "lsp",
        "owasp-tool-poisoning",
        "owasp-supply-chain",
    ] {
        assert!(
            STAGE_REGISTRY.contains(&stage),
            "STAGE_REGISTRY must list {stage}: {STAGE_REGISTRY:?}"
        );
    }
}

/// The runners must run through the gate crate: valid content passes the
/// syntax stage, broken content fails it — both executed directly against
/// `patch_ts_gate::gate::run_gate` (§3.1 "runners"). The syntax stage
/// validates the new content argument, not the file on disk.
#[test]
fn gate_crate_runs_the_stages_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ok.rs");
    fs::write(&path, "fn main() {}\n").unwrap();
    let stages = ["syntax".to_string()];
    let ok = run_gate(&stages, &path, "", "fn main() {}\n", 30, 1).unwrap();
    assert!(ok.passed, "syntax must pass: {:?}", ok.stages);

    let broken = run_gate(&stages, &path, "", "fn main() {\n", 30, 1).unwrap();
    assert!(!broken.passed, "syntax must fail: {:?}", broken.stages);
}

/// §3.2: the gate crate depends on `patch-ts-core`; the semdiff stage must
/// therefore resolve the core semantic-diff engine and report entity changes
/// through `patch_ts_gate` alone.
#[test]
fn gate_crate_semdiff_stage_reports_entity_changes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.rs");
    fs::write(&path, "fn first() {}\n").unwrap();
    let stages = ["semdiff".to_string()];
    let same = run_gate(&stages, &path, "fn first() {}\n", "fn first() {}\n", 30, 1).unwrap();
    assert!(
        same.passed,
        "identical sources must pass: {:?}",
        same.stages
    );
    let changed = run_gate(&stages, &path, "fn first() {}\n", "fn second() {}\n", 30, 1).unwrap();
    assert!(
        !changed.passed,
        "renamed entity must fail: {:?}",
        changed.stages
    );
}

/// §2 G5: the CLI keeps working unchanged through the moved code —
/// `patch-ts gate --json` still runs the syntax stage through the real
/// binary.
#[test]
fn cli_gate_still_runs_through_the_gate_crate() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.rs");
    fs::write(&path, "fn main() {}\n").unwrap();
    let output = assert_cmd::Command::cargo_bin("patch-ts")
        .unwrap()
        .arg("gate")
        .arg("--file")
        .arg(&path)
        .arg("--json")
        .arg("--stages")
        .arg("syntax")
        .output()
        .unwrap();
    assert!(output.status.success(), "gate CLI failed: {output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("\"passed\":true") || stdout.contains("\"passed\": true"),
        "gate JSON should report pass: {stdout}"
    );
}

/// §3.1: `review.rs` belongs to the gate crate and must drive the crate's
/// own runners (it shells the same stage list through `run_gate_parallel`).
#[test]
fn gate_crate_review_drives_the_crate_runners() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.rs");
    fs::write(&path, "fn main() {}\n").unwrap();
    let report = patch_ts_gate::review::run_review(&path, "fn main() {}\n", "fn main() {}\n");
    assert_eq!(report.findings.len(), 5, "one finding per review stage");
    assert!(report.overall_passed, "{:?}", report.findings);
    assert_eq!(report.action, "approve");
}
