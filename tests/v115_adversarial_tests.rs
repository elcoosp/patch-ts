//! Integration tests for the v1.15.0 patch-hardening row
//! (docs/patch-ts-v1.15.0.md §4.2 adversarial gate, §4.4 pre-patch
//! validation). Every test drives the real `patch-ts` binary.

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::tempdir;

fn cmd() -> Command {
    Command::cargo_bin("patch-ts").unwrap()
}

/// §4.2: `gate --stages adversarial` stress-tests the patched content with
/// deterministic syntax-fuzz corruptions and verifies the validator catches
/// every one; a valid file passes.
#[test]
fn gate_adversarial_passes_on_valid_file() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("demo.rs");
    fs::write(&file, "fn main() {\n    let x = 1;\n}\n").unwrap();

    let output = cmd()
        .arg("gate")
        .arg("--file")
        .arg(file.to_str().unwrap())
        .arg("--stages")
        .arg("adversarial")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();
    assert!(
        stdout.contains("adversarial"),
        "stage must be named in the output: {stdout}"
    );
    assert!(
        stdout.contains('✅'),
        "valid content must pass the adversarial stage: {stdout}"
    );
}

/// §4.2 G3: content that is already syntactically broken must FAIL the stage
/// (the gate refuses to hand broken content to the test suite) and the CLI
/// exits non-zero.
#[test]
fn gate_adversarial_fails_on_broken_content() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("broken.rs");
    fs::write(&file, "fn main() {\n    let x = 1;\n").unwrap(); // missing }

    cmd()
        .arg("gate")
        .arg("--file")
        .arg(file.to_str().unwrap())
        .arg("--stages")
        .arg("adversarial")
        .assert()
        .failure()
        .stdout(predicates::str::contains("adversarial").and(predicates::str::contains("❌")));
}

/// §8 risk table: adversarial iterations default to 5 and the count is
/// configurable via `--adversarial-iterations <N>`.
#[test]
fn gate_adversarial_iterations_flag_is_configurable() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("demo.rs");
    fs::write(&file, "fn main() {\n    let x = 1;\n}\n").unwrap();

    cmd()
        .arg("gate")
        .arg("--file")
        .arg(file.to_str().unwrap())
        .arg("--stages")
        .arg("adversarial")
        .arg("--adversarial-iterations")
        .arg("2")
        .assert()
        .success();
}

/// §4.4: `patch --validate-first` must refuse a syntax-breaking patch, leave
/// the file untouched, provide the recall context and exit with code 3.
#[test]
fn patch_validate_first_rejects_syntax_breaking_patch() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("demo.rs");
    let original = "fn main() {\n    let x = 1;\n}\n";
    fs::write(&file, original).unwrap();

    let output = cmd()
        .arg("patch")
        .arg("--file")
        .arg(file.to_str().unwrap())
        .arg("--line")
        .arg("2")
        .arg("--old")
        .arg("let x = 1;")
        .arg("--new")
        .arg("let x = {{;")
        .arg("--validate-first")
        .arg("--no-compile-check")
        .assert()
        .failure()
        .get_output()
        .clone();
    assert_eq!(
        output.status.code(),
        Some(3),
        "pre-patch validation failure must exit with code 3"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Recall"),
        "validation failure must provide the recall context: {stdout}"
    );
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        original,
        "rejected patch must not modify the file"
    );
}

/// §4.4: a clean patch with `--validate-first` applies normally.
#[test]
fn patch_validate_first_applies_clean_patch() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("demo.rs");
    fs::write(&file, "fn main() {\n    let x = 1;\n}\n").unwrap();

    cmd()
        .arg("patch")
        .arg("--file")
        .arg(file.to_str().unwrap())
        .arg("--line")
        .arg("2")
        .arg("--old")
        .arg("let x = 1;")
        .arg("--new")
        .arg("let x = 2;")
        .arg("--validate-first")
        .arg("--no-compile-check")
        .arg("--no-color")
        .assert()
        .success();

    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("let x = 2;"),
        "valid patch must be applied: {content}"
    );
}
