use assert_cmd::Command;
use patch_ts::ast::{DelimiterError, Span};
use patch_ts::plugin::PluginHost;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

#[test]
fn test_plugin_host_loads_and_calls() {
    let plugin_path = Path::new("tests/fixtures/sample_plugin.wasm");
    let host = PluginHost::load(plugin_path).unwrap();

    let errors = vec![DelimiterError::Extra {
        span: Span {
            start_byte: 12,
            end_byte: 13,
            start_line: 1,
            start_column: 13,
            end_line: 1,
            end_column: 14,
        },
        delimiter: '}',
    }];
    // plan-v1 Chunk 3 / Task 3.1 Step 4: the host must *execute* the plugin's
    // `repair` export. The sample plugin deletes every byte range reported as
    // an extra delimiter, so the stray `}` at bytes 12..13 is removed (the
    // separating space at byte 11 stays).
    let source = "fn foo() {} }\n";

    let repaired = host.repair(&errors, source).unwrap();
    assert_eq!(repaired, "fn foo() {} \n");
}

#[test]
fn test_plugin_host_without_errors_is_identity() {
    let plugin_path = Path::new("tests/fixtures/sample_plugin.wasm");
    let host = PluginHost::load(plugin_path).unwrap();

    let source = "fn main() { println!(\"hi\"); }\n";
    let repaired = host.repair(&[], source).unwrap();
    assert_eq!(repaired, source);
}

#[test]
fn test_cli_balance_with_plugin() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("test.rs");
    fs::write(&file_path, "fn main() {}\n}\n").unwrap();

    let mut cmd = Command::cargo_bin("patch-ts").unwrap();
    cmd.arg("balance")
        .arg("--file")
        .arg(file_path.to_str().unwrap())
        .arg("--plugin")
        .arg("tests/fixtures/sample_plugin.wasm")
        .arg("--apply")
        .assert()
        .success();

    let content = fs::read_to_string(&file_path).unwrap();
    assert_eq!(content.trim(), "fn main() {}");
}
