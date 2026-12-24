//! Integration tests for the predictive context engine (`patch-ts context`).
//!
//! Pins the README "Upcoming (post-v1.18)" row: **Predictive context engine –
//! `patch-ts context` for minimal, high-value agent context** — the command
//! must emit a token-budgeted context bundle (entity snippet, entropy-ranked
//! lines, callers from the persistent index) through the real CLI argv seam.

use assert_cmd::Command;
use std::fs;
use tempfile::tempdir;

const PROJECT: &str = "// lib root\nfn target_fn() -> u32 {\n    let value = 41;\n    value + 1\n}\n\nfn user_one() {\n    target_fn();\n}\n";

fn write_project(dir: &std::path::Path) {
    fs::write(dir.join("lib.rs"), PROJECT).unwrap();
}

fn run_context(dir: &std::path::Path, extra_args: &[&str]) -> (String, serde_json::Value) {
    let output = Command::cargo_bin("patch-ts")
        .unwrap()
        .arg("context")
        .arg("--file")
        .arg("lib.rs")
        .args(extra_args)
        .arg("--json")
        .current_dir(dir)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).expect("stdout is utf8");
    let json: serde_json::Value =
        serde_json::from_str(&stdout).expect("context --json is one JSON doc");
    (stdout, json)
}

#[test]
fn test_context_reports_entity_and_lines() {
    let dir = tempdir().unwrap();
    write_project(dir.path());

    let (_, json) = run_context(dir.path(), &["--line", "4"]);
    assert_eq!(json["file"], "lib.rs");
    assert_eq!(json["target_line"], 4);
    let entity = json["enclosing_entity"].as_str().unwrap_or_default();
    assert_eq!(
        entity, "target_fn",
        "enclosing entity resolved via Language trait"
    );
    let lines = json["context_lines"].as_array().unwrap();
    assert!(
        lines.iter().any(|l| l["line"] == 3),
        "high-value lines include the target line, got {lines:?}"
    );
    assert!(
        json["entity_snippet"]
            .as_str()
            .unwrap_or_default()
            .contains("value + 1"),
        "entity snippet carries the function body"
    );
    let tokens = json["token_estimate"].as_u64().unwrap();
    assert!(tokens > 0, "token estimate is reported");
}

#[test]
fn test_context_includes_callers_from_index() {
    let dir = tempdir().unwrap();
    write_project(dir.path());

    let (_, json) = run_context(dir.path(), &["--line", "3"]);
    let callers = json["callers"].as_array().unwrap();
    assert!(
        callers
            .iter()
            .any(|c| c["file"] == "lib.rs" && c["line"] == 8),
        "callers come from the persistent project index, got {callers:?}"
    );
}

#[test]
fn test_context_symbol_mode() {
    let dir = tempdir().unwrap();
    write_project(dir.path());

    let (_, json) = run_context(dir.path(), &["--symbol", "user_one"]);
    assert_eq!(json["enclosing_entity"], "user_one");
    assert_eq!(json["target_line"], 7, "symbol mode anchors at the entity");
}

#[test]
fn test_context_token_budget() {
    let dir = tempdir().unwrap();
    write_project(dir.path());

    let (_, json) = run_context(dir.path(), &["--line", "3", "--max-tokens", "60"]);
    let tokens = json["token_estimate"].as_u64().unwrap();
    assert!(tokens <= 60, "token budget enforced, got {tokens}");
    let lines = json["context_lines"].as_array().unwrap();
    assert!(
        lines.len() < 6,
        "tight budget trims the line set, got {} lines",
        lines.len()
    );
}

#[test]
fn test_context_human_output() {
    let dir = tempdir().unwrap();
    write_project(dir.path());

    let output = Command::cargo_bin("patch-ts")
        .unwrap()
        .arg("context")
        .arg("--file")
        .arg("lib.rs")
        .arg("--line")
        .arg("4")
        .current_dir(dir.path())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();
    assert!(stdout.contains("target_fn"), "entity named in human output");
    assert!(stdout.contains("lib.rs"), "file referenced in human output");
}

#[test]
fn test_context_requires_line_or_symbol() {
    let dir = tempdir().unwrap();
    write_project(dir.path());

    Command::cargo_bin("patch-ts")
        .unwrap()
        .arg("context")
        .arg("--file")
        .arg("lib.rs")
        .current_dir(dir.path())
        .assert()
        .failure();
}
