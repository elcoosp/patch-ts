//! Structural TOML/JSON patching tests.
//!
//! Pins docs/patch-ts-v1.10.0.md §3.4: "The tool will use tree-sitter node
//! selection and structural replacement, not simple text search, ensuring
//! correctness even with complex nested structures."

use assert_cmd::Command;
use std::fs;
use tempfile::tempdir;

fn patch_cmd() -> Command {
    Command::cargo_bin("patch-ts").unwrap()
}

const CARGO_TOML: &str = "[package]\nname = \"patch-fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nserde = \"1.0\"\ntokio = { version = \"1.0\", features = [\"full\"] }\n";

const PACKAGE_JSON: &str = "{\n  \"name\": \"fixture\",\n  \"debug\": true,\n  \"dependencies\": {\n    \"react\": \"18.2.0\",\n    \"lodash\": \"4.17.21\"\n  }\n}\n";

#[test]
fn toml_string_value_replaced_structurally() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("Cargo.toml");
    fs::write(&path, CARGO_TOML).unwrap();
    patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(&path)
        .arg("--symbol")
        .arg("package.version")
        .arg("--old")
        .arg("0.1.0")
        .arg("--new")
        .arg("0.2.0")
        .assert()
        .success();
    let patched = fs::read_to_string(&path).unwrap();
    assert!(patched.contains("version = \"0.2.0\""), "{patched}");
    // Sibling entries must be untouched — this is node replacement, not text replace.
    assert!(patched.contains("name = \"patch-fixture\""));
    assert!(patched.contains("serde = \"1.0\""));
    assert!(patched.contains("edition = \"2021\""));
}

#[test]
fn toml_bare_integer_value_replaced() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("app.toml");
    fs::write(&path, "[server]\nhost = \"localhost\"\nport = 8000\n").unwrap();
    patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(&path)
        .arg("--symbol")
        .arg("server.port")
        .arg("--old")
        .arg("8000")
        .arg("--new")
        .arg("9000")
        .assert()
        .success();
    let patched = fs::read_to_string(&path).unwrap();
    assert!(patched.contains("port = 9000"), "{patched}");
    assert!(patched.contains("host = \"localhost\""));
}

#[test]
fn json_nested_string_value_replaced() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("package.json");
    fs::write(&path, PACKAGE_JSON).unwrap();
    patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(&path)
        .arg("--symbol")
        .arg("dependencies.react")
        .arg("--old")
        .arg("18.2.0")
        .arg("--new")
        .arg("19.0.0")
        .assert()
        .success();
    let patched = fs::read_to_string(&path).unwrap();
    assert!(patched.contains("\"react\": \"19.0.0\""), "{patched}");
    assert!(patched.contains("\"lodash\": \"4.17.21\""));
    // Output must still be valid JSON.
    let value: serde_json::Value = serde_json::from_str(&patched).unwrap();
    assert_eq!(value["dependencies"]["react"], "19.0.0");
}

#[test]
fn json_boolean_value_replaced() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("package.json");
    fs::write(&path, PACKAGE_JSON).unwrap();
    patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(&path)
        .arg("--symbol")
        .arg("debug")
        .arg("--old")
        .arg("true")
        .arg("--new")
        .arg("false")
        .assert()
        .success();
    let patched = fs::read_to_string(&path).unwrap();
    let value: serde_json::Value = serde_json::from_str(&patched).unwrap();
    assert_eq!(value["debug"], false);
    assert_eq!(value["dependencies"]["react"], "18.2.0");
}

#[test]
fn toml_unknown_path_errors_and_lists_candidates() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("Cargo.toml");
    fs::write(&path, CARGO_TOML).unwrap();
    let before = fs::read_to_string(&path).unwrap();
    let output = patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(&path)
        .arg("--symbol")
        .arg("package.nonexistent")
        .arg("--new")
        .arg("0.2.0")
        .assert()
        .failure()
        .get_output()
        .clone();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(stderr.contains("package.nonexistent"), "{stderr}");
    assert!(
        stderr.contains("package.version"),
        "candidates listed: {stderr}"
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn toml_old_value_mismatch_refuses_patch() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("Cargo.toml");
    fs::write(&path, CARGO_TOML).unwrap();
    let before = fs::read_to_string(&path).unwrap();
    let output = patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(&path)
        .arg("--symbol")
        .arg("package.version")
        .arg("--old")
        .arg("9.9.9")
        .arg("--new")
        .arg("0.2.0")
        .assert()
        .failure()
        .get_output()
        .clone();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(stderr.contains("0.1.0"), "actual value reported: {stderr}");
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn toml_line_patch_validated_by_grammar_and_rolled_back_on_error() {
    // The old `.toml` fallback replaced text blindly; now the real grammar
    // validates the result and rolls back a patch that breaks the document.
    let dir = tempdir().unwrap();
    let path = dir.path().join("Cargo.toml");
    fs::write(&path, CARGO_TOML).unwrap();
    let before = fs::read_to_string(&path).unwrap();
    patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(&path)
        .arg("--line")
        .arg("3")
        .arg("--old")
        .arg("version = \"0.1.0\"")
        .arg("--new")
        .arg("version = \"0.2.0") // unclosed quote → invalid TOML
        .assert()
        .failure();
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn toml_line_patch_applies_when_valid() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("Cargo.toml");
    fs::write(&path, CARGO_TOML).unwrap();
    patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(&path)
        .arg("--line")
        .arg("3")
        .arg("--old")
        .arg("version = \"0.1.0\"")
        .arg("--new")
        .arg("version = \"0.3.0\"")
        .assert()
        .success();
    let patched = fs::read_to_string(&path).unwrap();
    assert!(patched.contains("version = \"0.3.0\""), "{patched}");
}
