use assert_cmd::Command;
use patch_ts::tui::{TuiApp, highlight};
use ratatui::style::Color;
use std::fmt::Write as _;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_syntax_highlight_rust() {
    let code = "fn main() { println!(\"hi\"); }\n";
    let spans = highlight(code, "rust").unwrap();
    assert_ne!(spans.len(), 0, "expected highlighted spans");
    assert!(spans.iter().any(|(_, style)| style.fg.is_some()));
}

/// BRS docs/patch-ts-v1.2.0.md §UC-1: "Interactive TUI:
/// `patch-ts patch --file src/main.rs --tui` opens a terminal interface
/// showing the proposed diff." In a non-interactive shell the command must
/// fail with a clear message and must not touch the file before the TUI ran.
#[test]
fn test_patch_tui_requires_interactive_terminal() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("f.rs");
    fs::write(&file, "fn main() {}\n").unwrap();

    let output = Command::cargo_bin("patch-ts")
        .unwrap()
        .arg("patch")
        .arg("--file")
        .arg(&file)
        .arg("--old")
        .arg("fn main() {}")
        .arg("--new")
        .arg("fn patched() {}")
        .arg("--tui")
        .arg("--no-compile-check")
        .output()
        .unwrap();

    assert!(
        !output.status.success(),
        "--tui must fail without an interactive terminal"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("interactive terminal"),
        "expected a clear non-TTY error, got: {stderr}"
    );
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "fn main() {}\n",
        "nothing may be written before the user accepts in the TUI"
    );
}

/// The accept path: the staging copy is patched, the TUI driver accepts and
/// the proposed content is written back with the normal history/provenance
/// conventions. The TTY loop itself is injected (non-interactive review).
#[test]
fn test_patch_tui_accept_writes_proposed_content() {
    use clap::Parser;
    let dir = tempdir().unwrap();
    let file = dir.path().join("f.rs");
    fs::write(&file, "fn main() {}\n").unwrap();

    let args = patch_ts::cli::types::PatchArgs::parse_from([
        "patch-ts",
        "--file",
        file.to_str().unwrap(),
        "--old",
        "fn main() {}",
        "--new",
        "fn patched() {}",
        "--tui",
        "--no-compile-check",
    ]);
    assert!(args.tui, "--tui must parse onto PatchArgs.tui");

    // Driver standing in for the interactive loop: always accept.
    let accept = |_original: &str, proposed: &str, _lang: &str| Ok(proposed.contains("fn patched"));
    patch_ts::cli::patch::apply_patch_with_tui(&file, &args, &accept).unwrap();

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "fn patched() {}\n",
        "accepted patch must be written to the real file"
    );
}

/// The reject path leaves the real file untouched.
#[test]
fn test_patch_tui_reject_keeps_original() {
    use clap::Parser;
    let dir = tempdir().unwrap();
    let file = dir.path().join("f.rs");
    fs::write(&file, "fn main() {}\n").unwrap();

    let args = patch_ts::cli::types::PatchArgs::parse_from([
        "patch-ts",
        "--file",
        file.to_str().unwrap(),
        "--old",
        "fn main() {}",
        "--new",
        "fn patched() {}",
        "--tui",
        "--no-compile-check",
    ]);

    let reject = |_: &str, _: &str, _: &str| Ok(false);
    patch_ts::cli::patch::apply_patch_with_tui(&file, &args, &reject).unwrap();

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "fn main() {}\n",
        "rejected patch must not modify the file"
    );
}

/// Headless render of the TUI diff panels: both panels show their content,
/// proving the app displays the proposed diff without a terminal.
#[test]
fn test_tui_render_preview_shows_both_panels() {
    let mut app = TuiApp::new(
        "fn main() {}\n".to_string(),
        "fn patched() {}\n".to_string(),
        "rs",
    );
    let buffer = app.render_preview(80, 12).unwrap();
    let text: String = (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("Original"), "missing original panel: {text}");
    assert!(text.contains("Patched"), "missing patched panel: {text}");
    assert!(
        text.contains("fn patched()"),
        "patched content not rendered"
    );
}

/// docs/patch-ts-v1.10.0.md §3.2: "patch-ts tui -> in the diff panel,
/// highlights only semantic changes." A rename (remove + add) highlights the
/// affected entity rows in both panels; unchanged entities stay plain.
#[test]
fn test_tui_highlights_semantic_changes_only() {
    let original = "fn keep() {}\n\nfn alpha() {}\n";
    let patched = "fn keep() {}\n\nfn gamma() {}\n";
    let mut app = TuiApp::new(original.to_string(), patched.to_string(), "rs");
    let buffer = app.render_preview(80, 14).unwrap();

    let has_yellow =
        |y: u16, x0: u16, x1: u16| (x0..x1).any(|x| buffer[(x, y)].bg == Color::Yellow);
    // Stacked layout: left panel 1..40, right panel 41..79; content line i
    // renders at row 1+i (row 0 is the border).
    assert!(
        has_yellow(3, 1, 40),
        "renamed alpha must be highlighted in the original panel"
    );
    assert!(
        has_yellow(3, 41, 80),
        "added gamma must be highlighted in the patched panel"
    );
    assert!(
        !has_yellow(1, 1, 40),
        "unchanged keep must not be highlighted in the original panel"
    );
    assert!(
        !has_yellow(1, 41, 80),
        "unchanged keep must not be highlighted in the patched panel"
    );
}

/// "highlights ONLY semantic changes": a pure formatting shift (blank line
/// inserted above an entity) must not produce any highlight
/// (docs/patch-ts-v1.10.0.md §2: ignore formatting noise).
#[test]
fn test_tui_ignores_formatting_noise() {
    let original = "fn keep() {}\nfn alpha() {}\n";
    let patched = "fn keep() {}\n\nfn alpha() {}\n";
    let mut app = TuiApp::new(original.to_string(), patched.to_string(), "rs");
    let buffer = app.render_preview(80, 14).unwrap();
    let any_yellow = (0..buffer.area.height)
        .any(|y| (0..buffer.area.width).any(|x| buffer[(x, y)].bg == Color::Yellow));
    assert!(!any_yellow, "formatting-only shift must not be highlighted");
}

/// A same-offset body edit is semantic: the whole changed entity is
/// highlighted in both panels while neighbouring entities stay plain.
#[test]
fn test_tui_highlights_body_change() {
    let original = "fn alpha() {\n    let x = 1;\n}\n\nfn beta() {}\n";
    let patched = "fn alpha() {\n    let x = 2;\n}\n\nfn beta() {}\n";
    let mut app = TuiApp::new(original.to_string(), patched.to_string(), "rs");
    let buffer = app.render_preview(80, 14).unwrap();
    let has_yellow =
        |y: u16, x0: u16, x1: u16| (x0..x1).any(|x| buffer[(x, y)].bg == Color::Yellow);
    // Entity alpha spans lines 0-2 => rows 1-3; the change is highlighted
    // across the whole semantic unit in both panels.
    assert!(has_yellow(1, 41, 80), "patched alpha must be highlighted");
    assert!(
        has_yellow(2, 41, 80),
        "patched body row must be highlighted"
    );
    assert!(has_yellow(2, 1, 40), "original alpha must be highlighted");
    // Neighbouring beta (lines 3 => row 4... beta starts line 4 => row 5) is
    // unchanged and must stay plain in both panels.
    assert!(
        !has_yellow(5, 41, 80),
        "unchanged beta must not be highlighted"
    );
    assert!(
        !has_yellow(5, 1, 40),
        "unchanged beta must not be highlighted"
    );
}

/// docs/patch-ts-v1.11.0.md §4.3: side-by-side panes carry line numbers and
/// show both files' content aligned row by row.
#[test]
fn test_tui_side_by_side_shows_line_numbers() {
    use patch_ts::tui::ViewMode;
    let mut app = TuiApp::new(
        "fn keep() {}\nfn alpha() {}\n".to_string(),
        "fn keep() {}\nfn beta() {}\n".to_string(),
        "rs",
    );
    app.view_mode = ViewMode::SideBySide;
    let buffer = app.render_preview(100, 12).unwrap();
    let text: String = (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("1 │"), "line numbers expected: {text}");
    assert!(text.contains("2 │"), "line numbers expected: {text}");
    assert!(text.contains("alpha"), "original content expected: {text}");
    assert!(text.contains("beta"), "patched content expected: {text}");
}

/// §4.3: "Word-level highlights appear within each line" — a modified row
/// shows the removed token on a red background and the added token on green.
#[test]
fn test_tui_side_by_side_word_highlights() {
    use patch_ts::tui::ViewMode;
    let mut app = TuiApp::new(
        "let x = compute(alpha);\n".to_string(),
        "let x = compute(beta);\n".to_string(),
        "rs",
    );
    app.view_mode = ViewMode::SideBySide;
    let buffer = app.render_preview(100, 8).unwrap();
    let has_red = (0..buffer.area.height).any(|y| (0..50).any(|x| buffer[(x, y)].bg == Color::Red));
    let has_green =
        (0..buffer.area.height).any(|y| (50..100).any(|x| buffer[(x, y)].bg == Color::Green));
    assert!(
        has_red,
        "removed token must be red-highlighted in the left pane"
    );
    assert!(
        has_green,
        "added token must be green-highlighted in the right pane"
    );
}

/// §4.3: "Scrolling is synchronised" — both panes share one scroll offset, so
/// the same source rows are visible on each side.
#[test]
fn test_tui_side_by_side_scroll_is_synchronised() {
    use patch_ts::tui::ViewMode;
    let mut original = String::new();
    for i in 1..=8 {
        let _ = writeln!(original, "fn line_{i}() {{}}");
    }
    let patched = original.clone();
    let mut app = TuiApp::new(original, patched, "rs");
    app.view_mode = ViewMode::SideBySide;
    app.scroll_offset = 3;
    let buffer = app.render_preview(100, 14).unwrap();
    let text: String = (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        text.contains("4 │"),
        "scrolled panes must start at line 4: {text}"
    );
    assert!(
        !text.contains("1 │"),
        "line 1 must have scrolled away: {text}"
    );
    assert!(text.contains("8 │"), "line 8 must be visible: {text}");
}
