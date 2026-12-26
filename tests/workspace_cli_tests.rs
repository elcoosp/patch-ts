//! Slice 3 of docs/patch-ts-v1.17.0.md §4 Phase 1 ("Move source files from
//! `src/` into their target crates"): the CLI surface — shared argument
//! types, the validation/review command handlers and the visual diff
//! presentation — must be genuinely implemented in the `patch-ts-cli`
//! crate, not re-exported from the root package.
//!
//! Pinned plan lines:
//! - §3.1: `patch-ts-cli` holds `cli/types.rs` ("CLI argument parsing"),
//!   the command handlers and the presentation modules.
//! - §3.2: the CLI crate depends on `patch-ts-core` and `patch-ts-gate`
//!   (not on the root package).
//! - §2 G5: "All existing CLI commands, MCP tools, and public APIs remain
//!   unchanged."

use clap::Parser;
use std::fs;

/// docs/patch-ts-v1.17.0.md §3.1: `cli/types.rs` ("All argument structs")
/// belongs to the CLI crate. Parsing a full command line must work through
/// `patch_ts_cli::cli::types` alone — the re-export shell this slice
/// replaces could not host the parser.
#[test]
fn cli_crate_parses_the_command_line() {
    let cli = patch_ts_cli::cli::types::Cli::try_parse_from([
        "patch-ts",
        "heal",
        "--file",
        "demo.rs",
        "--max-cost",
        "7",
        "--heuristic",
        "balanced",
    ])
    .unwrap();
    let patch_ts_cli::cli::types::Command::Heal(args) = cli.command else {
        panic!("expected the Heal variant");
    };
    assert_eq!(args.file, "demo.rs");
    assert_eq!(args.max_cost, 7);
    assert_eq!(args.heuristic, "balanced");
}

/// §3.1: the visual presentation layer lives in the CLI crate: syntax
/// highlighting, word-level diff and the gutter diff view must run through
/// `patch_ts_cli::` — no detour through the root package.
#[test]
fn cli_crate_owns_the_visual_presentation() {
    let highlighted = patch_ts_cli::highlight::highlight("fn main() {}\n", "rs", "dark");
    assert!(highlighted.contains('\u{1b}'), "expected ANSI escapes");

    let (old, new) = patch_ts_cli::word_diff::word_diff("let a = 1;", "let a = 2;");
    assert!(
        old.iter()
            .any(|c| matches!(c.change_type, patch_ts_cli::word_diff::ChangeType::Removed))
    );
    assert!(
        new.iter()
            .any(|c| matches!(c.change_type, patch_ts_cli::word_diff::ChangeType::Added))
    );

    let view = patch_ts_cli::diff_view::render_diff_view(
        "fn main() {\n    let x = 1;\n}\n",
        "fn main() {\n    let x = 2;\n}\n",
        "rs",
        &patch_ts_cli::diff_view::DiffViewOptions {
            colour: false,
            ..patch_ts_cli::diff_view::DiffViewOptions::default()
        },
    );
    assert!(view.contains("~     let x = 1;"), "{view}");
    assert!(view.contains("~     let x = 2;"), "{view}");
}

/// §3.2: the CLI crate depends on `patch-ts-gate`; the scorecard and the
/// Markdown gate report must therefore render a gate-produced
/// `ReliabilityScore` / `StageResult` through `patch_ts_cli::` alone.
#[test]
fn cli_crate_renders_gate_reports() {
    let mut dimensions = std::collections::HashMap::new();
    dimensions.insert("syntax".to_string(), 90u8);
    let score = patch_ts_gate::score::ReliabilityScore {
        overall: 88,
        dimensions,
    };
    let rendered = patch_ts_cli::scorecard::render_scorecard(&score, false);
    assert!(rendered.contains("88"), "{rendered}");
    assert!(
        !rendered.contains('\u{1b}'),
        "plain variant must be ANSI-free"
    );

    let stages = vec![patch_ts_gate::gate::StageResult {
        name: "syntax".to_string(),
        passed: true,
        details: "ok".to_string(),
    }];
    let md = patch_ts_cli::render_md::render_gate_report_md(&stages, true);
    assert!(md.contains("syntax"), "{md}");
    assert!(md.contains("✅"), "{md}");
}

/// §2 G5: the CLI keeps working unchanged through the moved code —
/// `patch-ts heal --json` (handler now in `patch_ts_cli::cli::heal`) still
/// repairs the unbalanced source through the real binary.
#[test]
fn cli_heal_still_runs_through_the_cli_crate() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("broken.rs");
    fs::write(&path, "fn main() {\n    let x = (1 + 2;\n}\n").unwrap();
    let output = assert_cmd::Command::cargo_bin("patch-ts")
        .unwrap()
        .arg("heal")
        .arg("--file")
        .arg(&path)
        .arg("--json")
        .output()
        .unwrap();
    assert!(output.status.success(), "heal CLI failed: {output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("\"success\":true") || stdout.contains("\"success\": true"),
        "heal JSON should report success: {stdout}"
    );
}

/// §2 G5: `patch-ts score --json` (handler now in `patch_ts_cli::cli::score`)
/// runs the gate score engine through the real binary.
#[test]
fn cli_score_still_runs_through_the_cli_crate() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ok.rs");
    fs::write(&path, "fn main() {}\n").unwrap();
    let output = assert_cmd::Command::cargo_bin("patch-ts")
        .unwrap()
        .arg("score")
        .arg("--file")
        .arg(&path)
        .arg("--old")
        .arg("fn main() {}")
        .arg("--new")
        .arg("fn main() {}")
        .arg("--json")
        .output()
        .unwrap();
    assert!(output.status.success(), "score CLI failed: {output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("\"overall\""),
        "score JSON expected: {stdout}"
    );
}

/// §2 G5: `patch-ts review --markdown` renders the Markdown report through
/// `patch_ts_cli::render_md` via the real binary.
#[test]
fn cli_review_still_runs_through_the_cli_crate() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.rs");
    fs::write(&path, "fn main() {}\n").unwrap();
    let output = assert_cmd::Command::cargo_bin("patch-ts")
        .unwrap()
        .arg("review")
        .arg("--file")
        .arg(&path)
        .arg("--old")
        .arg("fn main() {}\n")
        .arg("--new")
        .arg("fn main() {}\n")
        .arg("--markdown")
        .output()
        .unwrap();
    assert!(output.status.success(), "review CLI failed: {output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Code Review Report"), "{stdout}");
    assert!(stdout.contains("approve"), "{stdout}");
}
