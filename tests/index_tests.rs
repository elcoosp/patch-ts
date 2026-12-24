//! Integration tests for the persistent project index.
//!
//! Pins the README "Upcoming (post-v1.18)" row: **Persistent project index
//! for instant symbol queries** — `patch-ts index` must persist the knowledge
//! graph under `.patch-ts/index.json`, reuse it on the next run (cache hit),
//! detect staleness when source files change, and honor `--rebuild`.

use assert_cmd::Command;
use std::fs;
use tempfile::tempdir;

fn run_index(dir: &std::path::Path, extra_args: &[&str]) -> serde_json::Value {
    let output = Command::cargo_bin("patch-ts")
        .unwrap()
        .arg("index")
        .args(extra_args)
        .arg("--json")
        .current_dir(dir)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).expect("stdout is utf8");
    serde_json::from_str(&stdout).expect("index --json prints a JSON object")
}

fn write_rs(path: &std::path::Path, rel: &str, content: &str) {
    let full = path.join(rel);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(full, content).unwrap();
}

#[test]
fn test_index_persists_cache_and_hits_it() {
    let dir = tempdir().unwrap();
    write_rs(
        dir.path(),
        "src/lib.rs",
        "fn alpha() {}\nfn beta() { alpha(); }\n",
    );

    // First run: cold build, must persist the index file.
    let first = run_index(dir.path(), &[]);
    assert_eq!(first["meta"]["cached"], false, "first run is a cold build");
    assert_eq!(first["symbols"]["alpha"]["file"], "src/lib.rs");
    let index_file = dir.path().join(".patch-ts/index.json");
    assert!(
        index_file.exists(),
        "index persisted at .patch-ts/index.json"
    );
    let persisted: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&index_file).unwrap()).unwrap();
    assert_eq!(persisted["version"], 1, "persisted index is versioned");
    assert!(
        !persisted["fingerprints"].as_array().unwrap().is_empty(),
        "persisted index records file fingerprints"
    );

    // Second run: warm cache hit, symbols still queryable.
    let second = run_index(dir.path(), &[]);
    assert_eq!(second["meta"]["cached"], true, "second run hits the cache");
    assert_eq!(second["symbols"]["beta"]["file"], "src/lib.rs");
    assert_eq!(
        second["meta"]["index_path"], ".patch-ts/index.json",
        "meta reports where the cache lives"
    );
}

#[test]
fn test_index_detects_staleness() {
    let dir = tempdir().unwrap();
    write_rs(dir.path(), "src/lib.rs", "fn alpha() {}\n");

    let first = run_index(dir.path(), &[]);
    assert_eq!(first["meta"]["cached"], false);
    assert!(!first["symbols"]["alpha"].is_null());
    assert!(first["symbols"]["gamma"].is_null());

    // Change the source (different length → different fingerprint) and re-index.
    write_rs(dir.path(), "src/lib.rs", "fn alpha() {}\nfn gamma() {}\n");
    let second = run_index(dir.path(), &[]);
    assert_eq!(
        second["meta"]["cached"], false,
        "changed source must invalidate the cache"
    );
    assert!(
        !second["symbols"]["gamma"].is_null(),
        "rebuilt index contains the new symbol"
    );

    // The rebuilt snapshot is persisted again: next run is a hit.
    let third = run_index(dir.path(), &[]);
    assert_eq!(third["meta"]["cached"], true);
    assert!(!third["symbols"]["gamma"].is_null());
}

#[test]
fn test_index_rebuild_bypasses_cache() {
    let dir = tempdir().unwrap();
    write_rs(dir.path(), "src/lib.rs", "fn alpha() {}\n");
    run_index(dir.path(), &[]);
    let warm = run_index(dir.path(), &[]);
    assert_eq!(warm["meta"]["cached"], true);

    let rebuilt = run_index(dir.path(), &["--rebuild"]);
    assert_eq!(
        rebuilt["meta"]["cached"], false,
        "--rebuild forces a fresh scan"
    );
    assert!(!rebuilt["symbols"]["alpha"].is_null());
}

#[test]
fn test_index_callers_query_uses_persisted_index() {
    let dir = tempdir().unwrap();
    write_rs(
        dir.path(),
        "src/lib.rs",
        "fn alpha() {}\nfn beta() { alpha(); }\n",
    );
    // Warm the cache.
    run_index(dir.path(), &[]);
    let output = Command::cargo_bin("patch-ts")
        .unwrap()
        .arg("index")
        .arg("--callers")
        .arg("alpha")
        .current_dir(dir.path())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();
    assert!(
        stdout.contains("src/lib.rs:2"),
        "callers query resolves from the persisted index, got: {stdout}"
    );
}

#[test]
fn test_index_skips_volatile_build_dirs() {
    let dir = tempdir().unwrap();
    write_rs(dir.path(), "src/lib.rs", "fn alpha() {}\n");
    write_rs(dir.path(), "target/gen/out.rs", "fn generated_junk() {}\n");

    let result = run_index(dir.path(), &[]);
    assert!(
        result["symbols"]["generated_junk"].is_null(),
        "build-artifact sources must not pollute the index"
    );
    assert!(!result["symbols"]["alpha"].is_null());
}
