//! Integration tests for the v1.16.0 row's outstanding nouns
//! (docs/patch-ts-v1.16.0.md §3.1 `gate --stages lsp`, §3.2 Shadow Editor).
//! Every test drives the real `patch-ts` binary, and the language server is
//! a real external process (`tests/fixtures/fake_lsp_server.py`) speaking
//! LSP over stdio — the same interface a rust-analyzer or pyright process
//! would use.

use assert_cmd::Command;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn cmd() -> Command {
    Command::cargo_bin("patch-ts").unwrap()
}

const MARKER: &str = "BREAK_ME_CODEGEN";
/// No spaces: `--lsp-args` splits on whitespace (documented in
/// docs/lsp-gate.md), so a single argv word keeps the assertion exact.
const MESSAGE: &str = "type-mismatch";

fn fixture_server() -> String {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_lsp_server.py");
    script.to_str().unwrap().to_string()
}

/// §3.1: `gate --stages lsp` spawns the configured language server, sends
/// `textDocument/didOpen`, collects the published diagnostics and reports
/// them as a `StageResult`; the example output fails the stage and names
/// the diagnostics ("❌ lsp – 3 errors, 1 warning: ...").
#[test]
fn gate_lsp_reports_diagnostics_from_real_language_server() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("demo.rs");
    fs::write(
        &file,
        format!("fn main() {{\n    let x = 1; // {MARKER}\n}}\n"),
    )
    .unwrap();

    let output = cmd()
        .arg("gate")
        .arg("--file")
        .arg(file.to_str().unwrap())
        .arg("--stages")
        .arg("lsp")
        .arg("--lsp-command")
        .arg("python3")
        .arg("--lsp-args")
        .arg(format!("{} {MARKER} {MESSAGE}", fixture_server()))
        .assert()
        .failure()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();
    assert!(
        stdout.contains("lsp") && stdout.contains('❌'),
        "stage must be named and fail: {stdout}"
    );
    assert!(
        stdout.contains(MESSAGE),
        "the diagnostic message from the server must be reported: {stdout}"
    );
}

/// §3.2 Shadow Editor in `gate --stages lsp`: a patch that introduces a NEW
/// error (absent from the `--old` baseline) fails the stage; a patch that
/// only fixes existing errors passes.
#[test]
fn gate_lsp_shadow_fails_only_on_newly_introduced_errors() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("demo.rs");
    fs::write(&file, "fn main() {}\n").unwrap();

    let broken = format!("fn main() {{\n    let x = 1; // {MARKER}\n}}\n");
    let output = cmd()
        .arg("gate")
        .arg("--file")
        .arg(file.to_str().unwrap())
        .arg("--stages")
        .arg("lsp")
        .arg("--old")
        .arg("fn main() {}\n")
        .arg("--new")
        .arg(&broken)
        .arg("--lsp-command")
        .arg("python3")
        .arg("--lsp-args")
        .arg(format!("{} {MARKER} {MESSAGE}", fixture_server()))
        .assert()
        .failure()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();
    assert!(
        stdout.contains("new"),
        "the stage must report the newly introduced diagnostic: {stdout}"
    );

    // The mirror-image patch (fixes the pre-existing error) must pass.
    let dirty = dir.path().join("dirty.rs");
    fs::write(&dirty, &broken).unwrap();
    cmd()
        .arg("gate")
        .arg("--file")
        .arg(dirty.to_str().unwrap())
        .arg("--stages")
        .arg("lsp")
        .arg("--old")
        .arg(&broken)
        .arg("--new")
        .arg("fn main() {}\n")
        .arg("--lsp-command")
        .arg("python3")
        .arg("--lsp-args")
        .arg(format!("{} {MARKER} {MESSAGE}", fixture_server()))
        .assert()
        .success();
}

/// §6 quality gate: "LSP stage gracefully degrades if no language server is
/// found." An extension with no configured server (and a configured server
/// missing from PATH) must SKIP with a passing stage, not fail.
#[test]
fn gate_lsp_skips_gracefully_without_language_server() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("notes.txt");
    fs::write(&file, "just text\n").unwrap();

    // .txt has no language server mapping at all.
    let output = cmd()
        .arg("gate")
        .arg("--file")
        .arg(file.to_str().unwrap())
        .arg("--stages")
        .arg("lsp")
        .arg("--no-color")
        .env("PATH", std::env::var("PATH").unwrap())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();
    assert!(
        stdout.contains("skipped"),
        "unmapped language must skip: {stdout}"
    );

    // `.rs` maps to rust-analyzer, which is not installed in this
    // environment; the stage must still degrade to a passing skip.
    let rust = dir.path().join("demo.rs");
    fs::write(&rust, "fn main() {}\n").unwrap();
    let no_server_path = dir.path().join("bin");
    fs::create_dir(&no_server_path).unwrap();
    cmd()
        .arg("gate")
        .arg("--file")
        .arg(rust.to_str().unwrap())
        .arg("--stages")
        .arg("lsp")
        .arg("--no-color")
        .env("PATH", &no_server_path)
        .assert()
        .success();
}

/// §3.1 detection: `--lsp-command` allows an explicit override; a command
/// that cannot be spawned must FAIL the stage with a clear reason (an
/// explicit misconfiguration must never silently pass).
#[test]
fn gate_lsp_explicit_missing_command_fails() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("demo.rs");
    fs::write(&file, "fn main() {}\n").unwrap();

    cmd()
        .arg("gate")
        .arg("--file")
        .arg(file.to_str().unwrap())
        .arg("--stages")
        .arg("lsp")
        .arg("--lsp-command")
        .arg("patch-ts-no-such-language-server")
        .arg("--no-color")
        .assert()
        .failure()
        .stdout(predicates::str::contains(
            "patch-ts-no-such-language-server",
        ));
}

/// §3.2 Shadow Editor in `patch --validate-first`: when the language's
/// server is on PATH, a patch introducing a NEW diagnostic is rejected and
/// the file is left untouched; the fake `rust-analyzer` is found through
/// the real PATH lookup.
#[test]
fn patch_validate_first_shadow_rejects_new_lsp_errors() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("demo.rs");
    fs::write(&file, "fn main() {\n    let x = 1;\n}\n").unwrap();

    // A fake `rust-analyzer` earlier on PATH: flags any line with the marker.
    let bin = dir.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let wrapper = bin.join("rust-analyzer");
    fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nexec python3 '{}' '{MARKER}' '{MESSAGE}' \"$@\"\n",
            fixture_server()
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = std::env::join_paths([
        std::path::PathBuf::from(&bin),
        std::path::PathBuf::from("/usr/bin"),
        std::path::PathBuf::from("/bin"),
    ])
    .unwrap();

    let original = "fn main() {\n    let x = 1;\n}\n";
    cmd()
        .arg("patch")
        .arg("--file")
        .arg(file.to_str().unwrap())
        .arg("--line")
        .arg("2")
        .arg("--old")
        .arg("let x = 1;")
        .arg("--new")
        .arg(format!("let x = 1; // {MARKER}"))
        .arg("--validate-first")
        .arg("--no-compile-check")
        .arg("--no-color")
        .env("PATH", &path)
        .assert()
        .failure();

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        original,
        "LSP-shadow rejection must leave the file untouched"
    );
}

/// §3.2 + §6: a patch that introduces no new diagnostics applies normally
/// under `--validate-first`, and without any server on PATH the shadow
/// degrades to a skip so the patch still applies.
#[test]
fn patch_validate_first_applies_clean_patch_and_skips_without_server() {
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
        .env("PATH", dir.path().join("empty-bin"))
        .assert()
        .success();
    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("let x = 2;"),
        "clean patch must be applied: {content}"
    );
}
