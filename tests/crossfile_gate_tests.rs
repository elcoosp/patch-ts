//! End-to-end tests for the cross-file impact seam
//! (docs/patch-ts-v1.10.0.md §3.6): `gate --stages cross_file` and the
//! `patch` rename warnings must consult the real tree-sitter call graph
//! (`crossfile::build_project_call_graph`), not a stub, so a renamed symbol
//! with remaining callers is actually reported.

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

/// Fixture project: `src/lib.rs` defines `target`, `src/caller.rs` calls it.
fn fixture_project() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join("src")).unwrap();
    fs::write(
        dir.path().join("src/lib.rs"),
        "pub fn target() -> u32 { 1 }\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("src/caller.rs"),
        "pub fn uses_target() -> u32 { target() }\n",
    )
    .unwrap();
    dir
}

const OLD_LIB: &str = "pub fn target() -> u32 { 1 }\n";
const NEW_LIB_RENAMED: &str = "pub fn renamed_target() -> u32 { 1 }\n";

/// §3.6: "The `gate --stages cross-file` now uses this accurate graph."
/// Renaming `target` while `src/caller.rs` still calls it must fail the gate
/// and name the caller site.
#[test]
fn gate_cross_file_warns_when_renamed_symbol_has_callers() {
    let dir = fixture_project();
    let lib = dir.path().join("src/lib.rs");
    Command::cargo_bin("patch-ts")
        .unwrap()
        .current_dir(dir.path())
        .arg("gate")
        .arg("--stages")
        .arg("cross_file")
        .arg("--file")
        .arg(&lib)
        .arg("--old")
        .arg(OLD_LIB)
        .arg("--new")
        .arg(NEW_LIB_RENAMED)
        .assert()
        .failure()
        .stdout(
            predicates::str::contains("caller.rs")
                .and(predicates::str::contains("callers affected")),
        );
}

/// No callers left in the project → the stage passes.
#[test]
fn gate_cross_file_passes_without_project_callers() {
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join("src")).unwrap();
    let lib = dir.path().join("src/lib.rs");
    fs::write(&lib, OLD_LIB).unwrap();
    Command::cargo_bin("patch-ts")
        .unwrap()
        .current_dir(dir.path())
        .arg("gate")
        .arg("--stages")
        .arg("cross_file")
        .arg("--file")
        .arg(&lib)
        .arg("--old")
        .arg(OLD_LIB)
        .arg("--new")
        .arg(NEW_LIB_RENAMED)
        .assert()
        .success()
        .stdout(predicates::str::contains("No callers affected"));
}

/// Same name before and after → nothing removed, stage passes.
#[test]
fn gate_cross_file_passes_when_name_is_stable() {
    let dir = fixture_project();
    let lib = dir.path().join("src/lib.rs");
    Command::cargo_bin("patch-ts")
        .unwrap()
        .current_dir(dir.path())
        .arg("gate")
        .arg("--stages")
        .arg("cross_file")
        .arg("--file")
        .arg(&lib)
        .arg("--old")
        .arg(OLD_LIB)
        .arg("--new")
        .arg(OLD_LIB)
        .assert()
        .success()
        .stdout(predicates::str::contains("No callers affected"));
}

/// `patch` renaming a function must print the caller warning found through
/// the real call graph (the old code consulted a stub and stayed silent).
#[test]
fn patch_rename_reports_cross_file_callers() {
    let dir = fixture_project();
    let lib = dir.path().join("src/lib.rs");
    let assert = Command::cargo_bin("patch-ts")
        .unwrap()
        .current_dir(dir.path())
        .arg("patch")
        .arg("--file")
        .arg(&lib)
        .arg("--old")
        .arg("fn target() -> u32 { 1 }")
        .arg("--new")
        .arg("fn renamed_target() -> u32 { 1 }")
        .arg("--cross-file")
        .assert()
        .success();
    let output = assert.get_output();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("warnings") && stderr.contains("caller.rs"),
        "expected caller warning on stderr, got: {stderr}"
    );
    // The patched file really carries the new name.
    let patched = fs::read_to_string(Path::new(&lib)).unwrap();
    assert!(patched.contains("renamed_target"), "{patched}");
}
