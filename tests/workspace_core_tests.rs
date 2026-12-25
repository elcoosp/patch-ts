//! Slice 1 of docs/patch-ts-v1.17.0.md ("Professional Workspace Architecture
//! & Modular Decoupling").
//!
//! Pinned plan lines:
//! - §4 Phase 1: "Move source files from `src/` into their target crates."
//! - §2 G3: "`FileSystem` ... traits enable mock implementations".
//! - §2 G5: "All existing CLI commands ... remain unchanged."
//!
//! These tests exercise the real `patch-ts-core` crate boundary: the repair
//! domain (`ast` + `repair` + `heal`) must be genuinely implemented there,
//! not re-exported from the root package, and the `heal` CLI must still run
//! end to end through the moved code.

use std::fs;
use std::sync::Arc;

use patch_ts_core::ast::RustLanguage;
use patch_ts_core::fs::{FileSystem, StdFileSystem};
// Plan-assigned paths (docs/patch-ts-v1.17.0.md §3.1): the heal engine lives
// at `repair/heal.rs` and `identifier` is renamed to `identifiers` in the
// core crate. The re-export shells cannot satisfy these paths.
use patch_ts_core::repair::heal::{HealOptions, Heuristic, heal_file};

#[test]
fn core_crate_owns_the_repair_domain_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("broken.rs");
    fs::write(&path, "fn main() {\n").unwrap();
    let mut lang = RustLanguage::new();
    let options = HealOptions {
        max_cost: 3,
        heuristic: Heuristic::LanguageAware,
        apply: false,
        incremental: false,
    };
    let result = heal_file(&path, &options, &mut lang).unwrap();
    assert!(result.success, "language-aware heal should repair");
    let repaired = result.repaired_content.expect("heal proposes a repair");
    assert!(repaired.contains("fn main() {}"), "{repaired}");
    // The file is untouched without `apply`.
    assert_eq!(fs::read_to_string(&path).unwrap(), "fn main() {\n");
}

#[test]
fn core_file_system_trait_is_mockable() {
    let fs: Arc<dyn FileSystem> = Arc::new(StdFileSystem);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f.txt");
    fs.write(&path, "hello").unwrap();
    assert!(fs.exists(&path));
    assert_eq!(fs.read_to_string(&path).unwrap(), "hello");
}

#[test]
fn core_matching_domain_resolves_through_the_crate() {
    // `matching` is the other half of the moved repair domain
    // (docs/patch-ts-v1.17.0.md §3.1 `matching/`).
    let content = "fn main() {}\nfn helper() {}\n";
    // `fuzzy_match_line` documents that `lines` must point into `content`.
    let lines: Vec<&str> = content.lines().collect();
    let hit =
        patch_ts_core::matching::fuzzy_match_line(&lines, 1, "fn  main() {}", 2, 0.8, 0.5, content)
            .expect("whitespace-relaxed match should succeed");
    assert_eq!(hit.index, 0, "matches the main line");
    assert!(hit.score > 0.8, "score {}", hit.score);
}

#[test]
fn core_identifiers_domain_resolves_under_the_plan_name() {
    // docs/patch-ts-v1.17.0.md §3.1: `identifiers.rs` ("renamed from
    // identifier.rs") belongs to the core crate.
    let ids = patch_ts_core::identifiers::extract_identifiers("fn main() {}", "rs").unwrap();
    assert!(ids.contains("main"), "{ids:?}");
}

#[test]
fn cli_heal_still_works_through_the_core_crate() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("broken.rs");
    fs::write(&path, "fn main() {\n").unwrap();
    let mut cmd = assert_cmd::Command::cargo_bin("patch-ts").unwrap();
    let output = cmd
        .arg("heal")
        .arg("--file")
        .arg(&path)
        .arg("--json")
        .output()
        .unwrap();
    assert!(output.status.success(), "heal CLI failed: {output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("\"success\": true") || stdout.contains("\"success\":true"),
        "heal JSON should report success: {stdout}"
    );
}
