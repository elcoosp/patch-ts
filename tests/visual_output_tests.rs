//! Integration tests for the v1.11.0 visual output row
//! (docs/patch-ts-v1.11.0.md §4.1, §4.2, §4.4, §4.6).
//!
//! Every test drives the real `patch-ts` binary: gutter indicators and
//! word-level diff highlights in `patch` output, colour toggles via
//! `--no-color` and `NO_COLOR`, and Markdown reports for `review`/`score`.

use assert_cmd::Command;
use std::fs;
use tempfile::tempdir;

fn patch_cmd() -> Command {
    Command::cargo_bin("patch-ts").unwrap()
}

/// §4.6 + §4.1: a successful text-mode patch prints a diff view with the
/// `~` gutter for modified lines and ANSI colours. `NO_COLOR` is explicitly
/// removed so the colour assertions are deterministic in any environment.
#[test]
fn patch_text_mode_prints_gutter_diff_view_with_colour() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("demo.rs");
    fs::write(
        &file_path,
        "fn main() {\n    let x = 1;\n    let y = 2;\n    let z = 3;\n}\n",
    )
    .unwrap();

    let output = patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(file_path.to_str().unwrap())
        .arg("--line")
        .arg("2")
        .arg("--old")
        .arg("let x = 1;")
        .arg("--new")
        .arg("let x = 42;")
        .arg("--no-compile-check")
        .env_remove("NO_COLOR")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();

    assert!(
        stdout.contains('~'),
        "modified line must carry a ~ gutter: {stdout}"
    );
    assert!(
        stdout.contains('\u{1b}'),
        "colour output must contain ANSI escapes by default: {stdout}"
    );
    assert!(
        stdout.contains("42"),
        "changed content must be shown: {stdout}"
    );
}

/// §4.6: whole-line additions and removals carry the `+` / `-` gutters.
#[test]
fn patch_gutter_marks_added_and_removed_lines() {
    let dir = tempdir().unwrap();

    let added = dir.path().join("added.rs");
    fs::write(&added, "fn main() {\n    let y = 2;\n}\n").unwrap();
    let output = patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(added.to_str().unwrap())
        .arg("--after")
        .arg("1")
        .arg("--content")
        .arg("    let inserted = true;")
        .arg("--no-compile-check")
        .env_remove("NO_COLOR")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();
    assert!(
        stdout.contains('+'),
        "added line must carry a + gutter: {stdout}"
    );

    let removed = dir.path().join("removed.rs");
    fs::write(&removed, "fn main() {\n    let y = 2;\n}\n").unwrap();
    let output = patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(removed.to_str().unwrap())
        .arg("--delete")
        .arg("2")
        .arg("--expect")
        .arg("let y = 2;")
        .arg("--no-compile-check")
        .env_remove("NO_COLOR")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();
    assert!(
        stdout.contains('-'),
        "removed line must carry a - gutter: {stdout}"
    );
    assert!(stdout.contains('~') || stdout.contains('+') || stdout.contains(' '));
}

/// §6.1 + §4.1 fallback: `--no-color` keeps the gutter but strips every ANSI
/// escape so agents can parse the plain text.
#[test]
fn patch_no_color_suppresses_ansi_but_keeps_gutter() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("demo.rs");
    fs::write(
        &file_path,
        "fn main() {\n    let x = 1;\n    let y = 2;\n    let z = 3;\n}\n",
    )
    .unwrap();

    let output = patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(file_path.to_str().unwrap())
        .arg("--line")
        .arg("2")
        .arg("--old")
        .arg("let x = 1;")
        .arg("--new")
        .arg("let x = 42;")
        .arg("--no-compile-check")
        .arg("--no-color")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();

    assert!(
        stdout.contains('~'),
        "gutter must survive --no-color: {stdout}"
    );
    assert!(
        !stdout.contains('\u{1b}'),
        "--no-color must emit zero ANSI escapes: {stdout}"
    );
}

/// §4.1 fallback: the `NO_COLOR` environment variable disables colour without
/// any flag.
#[test]
fn patch_respects_no_color_environment_variable() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("demo.rs");
    fs::write(
        &file_path,
        "fn main() {\n    let x = 1;\n    let y = 2;\n    let z = 3;\n}\n",
    )
    .unwrap();

    let output = patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(file_path.to_str().unwrap())
        .arg("--line")
        .arg("2")
        .arg("--old")
        .arg("let x = 1;")
        .arg("--new")
        .arg("let x = 42;")
        .arg("--no-compile-check")
        .env("NO_COLOR", "1")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();

    assert!(
        stdout.contains('~'),
        "gutter must survive NO_COLOR: {stdout}"
    );
    assert!(
        !stdout.contains('\u{1b}'),
        "NO_COLOR must emit zero ANSI escapes: {stdout}"
    );
}

/// §4.2: word-level highlighting marks only the changed tokens; with
/// `--no-word-diff` the modified line still prints (without word backgrounds).
#[test]
fn patch_word_diff_flags_toggle_token_highlights() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("demo.rs");
    fs::write(
        &file_path,
        "fn main() {\n    let alpha = compute(alpha);\n    let z = 3;\n}\n",
    )
    .unwrap();

    let with_words = patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(file_path.to_str().unwrap())
        .arg("--line")
        .arg("2")
        .arg("--old")
        .arg("let alpha = compute(alpha);")
        .arg("--new")
        .arg("let alpha = compute(beta);")
        .arg("--no-compile-check")
        .env_remove("NO_COLOR")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let with_words = String::from_utf8(with_words).unwrap();
    assert!(
        with_words.contains("beta"),
        "new token must be visible: {with_words}"
    );
    // Green background (added) and red background (removed) word highlights.
    assert!(
        with_words.contains("\u{1b}[42m") || with_words.contains("\u{1b}[41m"),
        "word-level highlight background expected: {with_words}"
    );

    // Reset the file for the off case.
    fs::write(
        &file_path,
        "fn main() {\n    let alpha = compute(alpha);\n    let z = 3;\n}\n",
    )
    .unwrap();
    let without_words = patch_cmd()
        .arg("patch")
        .arg("--file")
        .arg(file_path.to_str().unwrap())
        .arg("--line")
        .arg("2")
        .arg("--old")
        .arg("let alpha = compute(alpha);")
        .arg("--new")
        .arg("let alpha = compute(beta);")
        .arg("--no-compile-check")
        .arg("--no-word-diff")
        .arg("--no-color")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let without_words = String::from_utf8(without_words).unwrap();
    assert!(
        without_words.contains('~'),
        "modified gutter still present without word diff: {without_words}"
    );
}

/// §4.4: `review --markdown` emits a Markdown document with the findings
/// table, suitable for PR comments.
#[test]
fn review_markdown_renders_report_table() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("demo.rs");
    fs::write(&file_path, "fn main() {\n    let x = 1;\n}\n").unwrap();

    let output = patch_cmd()
        .arg("review")
        .arg("--file")
        .arg(file_path.to_str().unwrap())
        .arg("--old")
        .arg("fn main() {\n    let x = 1;\n}\n")
        .arg("--new")
        .arg("fn main() {\n    let x = 2;\n}\n")
        .arg("--markdown")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();

    assert!(
        stdout.contains("Code Review Report"),
        "report must carry its title: {stdout}"
    );
    assert!(
        stdout.contains("Agent"),
        "markdown report must contain the findings table header: {stdout}"
    );
    assert!(
        stdout.contains("Action"),
        "markdown report must carry the recommended action: {stdout}"
    );
}

/// §4.4: `score --markdown` renders the scorecard as a Markdown table with
/// plain-text (ANSI-free) bars.
#[test]
fn score_markdown_renders_scorecard_table() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("demo.rs");
    fs::write(&file_path, "fn main() {}\n").unwrap();

    let output = patch_cmd()
        .arg("score")
        .arg("--file")
        .arg(file_path.to_str().unwrap())
        .arg("--old")
        .arg("fn main() {}\n")
        .arg("--new")
        .arg("fn main() { let x = 1; }\n")
        .arg("--markdown")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();

    assert!(
        stdout.contains("Score Card"),
        "markdown scorecard must carry its title: {stdout}"
    );
    assert!(
        stdout.contains("Overall"),
        "markdown scorecard must tabulate dimensions: {stdout}"
    );
    assert!(
        stdout.contains('\u{2588}') || stdout.contains('\u{2591}'),
        "markdown scorecard must keep the bar characters: {stdout}"
    );
}

/// §4.1: `explain` prints a syntax-highlighted source excerpt for the error
/// line; `--no-color` suppresses it.
#[test]
fn explain_highlights_excerpt_and_respects_no_color() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("demo.rs");
    fs::write(&file_path, "fn main() {\n    let x = ;\n}\n").unwrap();

    let output = patch_cmd()
        .arg("explain")
        .arg("--file")
        .arg(file_path.to_str().unwrap())
        .arg("--line")
        .arg("2")
        .env_remove("NO_COLOR")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();
    assert!(
        stdout.contains('\u{1b}'),
        "explain excerpt must be syntax-highlighted: {stdout}"
    );
    assert!(
        stdout.contains("Excerpt around line 2:"),
        "excerpt must be labelled with the error line: {stdout}"
    );

    let plain = patch_cmd()
        .arg("explain")
        .arg("--file")
        .arg(file_path.to_str().unwrap())
        .arg("--line")
        .arg("2")
        .arg("--no-color")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let plain = String::from_utf8(plain).unwrap();
    assert!(
        !plain.contains('\u{1b}'),
        "--no-color must strip ANSI from the excerpt: {plain}"
    );
    assert!(
        plain.contains("let x = ;"),
        "excerpt must show the error line: {plain}"
    );
}

/// §4.1: `gate` text mode colourises the pass/fail icons; `--no-color` strips
/// all ANSI from the stage lines.
#[test]
fn gate_text_mode_colour_is_toggleable() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("demo.rs");
    fs::write(&file_path, "fn main() {}\n").unwrap();

    let output = patch_cmd()
        .arg("gate")
        .arg("--file")
        .arg(file_path.to_str().unwrap())
        .arg("--stages")
        .arg("syntax")
        .env_remove("NO_COLOR")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();
    assert!(
        stdout.contains('\u{1b}'),
        "gate stage lines must be colour-coded by default: {stdout}"
    );

    let plain = patch_cmd()
        .arg("gate")
        .arg("--file")
        .arg(file_path.to_str().unwrap())
        .arg("--stages")
        .arg("syntax")
        .arg("--no-color")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let plain = String::from_utf8(plain).unwrap();
    assert!(
        !plain.contains('\u{1b}'),
        "--no-color must strip ANSI from gate output: {plain}"
    );
}

/// §4.1: `impact` renders caller paths with colour by default; `--no-color`
/// strips it.
#[test]
fn impact_path_colour_is_toggleable() {
    let dir = tempdir().unwrap();
    fs::write(
        dir.path().join("lib.rs"),
        "fn build_index() {}\nfn caller_a() { build_index(); }\n",
    )
    .unwrap();

    let output = patch_cmd()
        .arg("impact")
        .arg("--symbol")
        .arg("build_index")
        .current_dir(dir.path())
        .env_remove("NO_COLOR")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();
    assert!(
        stdout.contains("caller_a") || stdout.contains("lib.rs"),
        "caller must be listed: {stdout}"
    );
    assert!(
        stdout.contains('\u{1b}'),
        "impact paths must be colour-highlighted by default: {stdout}"
    );

    let plain = patch_cmd()
        .arg("impact")
        .arg("--symbol")
        .arg("build_index")
        .arg("--no-color")
        .current_dir(dir.path())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let plain = String::from_utf8(plain).unwrap();
    assert!(
        !plain.contains('\u{1b}'),
        "--no-color must strip ANSI from impact output: {plain}"
    );
}
