//! CLI diff view (docs/patch-ts-v1.11.0.md §4.1, §4.2, §4.6).
//!
//! Renders the old→new transition of a patch the way GitHub PR diffs do:
//! a left gutter column (`+` added, `-` removed, `~` modified, space for
//! context), word-level token highlights inside modified lines and optional
//! syntax colours from [`crate::highlight`]. Colour output honours the
//! `--no-color` flag and the `NO_COLOR` / `CLICOLOR=0` environment variables.
//!
//! The same line alignment feeds the TUI side-by-side panes
//! (docs/patch-ts-v1.11.0.md §4.3), so both surfaces stay consistent.

use crate::highlight;
use crate::word_diff::{ChangeType, WordChange, word_diff};
use similar::Algorithm;

/// Gutter symbols (docs/patch-ts-v1.11.0.md §4.6): added, removed, modified.
pub const GUTTER_ADDED: char = '+';
pub const GUTTER_REMOVED: char = '-';
pub const GUTTER_MODIFIED: char = '~';
pub const GUTTER_CONTEXT: char = ' ';

const ANSI_RESET: &str = "\u{1b}[0m";
const GREEN_BG: &str = "\u{1b}[42m";
const RED_BG: &str = "\u{1b}[41m";
const GREEN_FG: &str = "\u{1b}[32m";
const RED_FG: &str = "\u{1b}[31m";
const YELLOW_FG: &str = "\u{1b}[33m";

/// Options controlling how a diff view is rendered.
#[derive(Debug, Clone)]
pub struct DiffViewOptions {
    /// Syntect theme name (`dark`, `light`, `deuteranopia`, `highcontrast`
    /// or a raw theme title); ignored when `colour` is `false`.
    pub theme: Option<String>,
    /// Master colour switch: `false` emits zero ANSI escapes.
    pub colour: bool,
    /// Word-level token highlights on modified lines (§4.2); `false` keeps
    /// the `~` gutter but renders the whole line plain.
    pub word_diff: bool,
}

impl Default for DiffViewOptions {
    fn default() -> Self {
        Self {
            theme: None,
            colour: true,
            word_diff: true,
        }
    }
}

/// Resolve the effective colour switch from the `--no-color` flag and the
/// `NO_COLOR` / `CLICOLOR` environment variables (§4.1 fallback behaviour).
#[must_use]
pub fn colour_requested(disable_flag: bool) -> bool {
    if disable_flag {
        return false;
    }
    if std::env::var("NO_COLOR").is_ok_and(|v| !v.is_empty()) {
        return false;
    }
    if std::env::var("CLICOLOR").is_ok_and(|v| v == "0") {
        return false;
    }
    true
}

/// One aligned row of the old→new line diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinePair {
    /// `(#0-based line number in the original, text)` when the row exists there.
    pub old: Option<(usize, String)>,
    /// `(#0-based line number in the patched, text)` when the row exists there.
    pub new: Option<(usize, String)>,
    /// Whether the row is context, modified, added or removed.
    pub kind: PairKind,
}

/// Kind of an aligned [`LinePair`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairKind {
    /// Identical on both sides.
    Context,
    /// Present on both sides with changed content.
    Modified,
    /// Only in the patched content.
    Added,
    /// Only in the original content.
    Removed,
}

/// Align the lines of `original` and `patched` into gutter-ready pairs.
///
/// Modified pairs are formed by zipping a `Replace` op's old and new ranges;
/// leftovers become plain `Removed` / `Added` rows.
#[must_use]
pub fn aligned_line_pairs(original: &str, patched: &str) -> Vec<LinePair> {
    let old_lines: Vec<&str> = original.lines().collect();
    let new_lines: Vec<&str> = patched.lines().collect();
    let ops = similar::capture_diff_slices(Algorithm::Myers, &old_lines, &new_lines);

    let mut pairs = Vec::new();
    for op in ops {
        match op {
            similar::DiffOp::Equal {
                old_index,
                new_index,
                len,
            } => {
                for i in 0..len {
                    pairs.push(LinePair {
                        old: Some((old_index + i, old_lines[old_index + i].to_string())),
                        new: Some((new_index + i, new_lines[new_index + i].to_string())),
                        kind: PairKind::Context,
                    });
                }
            }
            similar::DiffOp::Delete {
                old_index,
                old_len,
                new_index: _,
            } => {
                for i in 0..old_len {
                    pairs.push(LinePair {
                        old: Some((old_index + i, old_lines[old_index + i].to_string())),
                        new: None,
                        kind: PairKind::Removed,
                    });
                }
            }
            similar::DiffOp::Insert {
                old_index: _,
                new_index,
                new_len,
            } => {
                for i in 0..new_len {
                    pairs.push(LinePair {
                        old: None,
                        new: Some((new_index + i, new_lines[new_index + i].to_string())),
                        kind: PairKind::Added,
                    });
                }
            }
            similar::DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                let shared = old_len.min(new_len);
                for i in 0..shared {
                    pairs.push(LinePair {
                        old: Some((old_index + i, old_lines[old_index + i].to_string())),
                        new: Some((new_index + i, new_lines[new_index + i].to_string())),
                        kind: PairKind::Modified,
                    });
                }
                for i in shared..old_len {
                    pairs.push(LinePair {
                        old: Some((old_index + i, old_lines[old_index + i].to_string())),
                        new: None,
                        kind: PairKind::Removed,
                    });
                }
                for i in shared..new_len {
                    pairs.push(LinePair {
                        old: None,
                        new: Some((new_index + i, new_lines[new_index + i].to_string())),
                        kind: PairKind::Added,
                    });
                }
            }
        }
    }
    pairs
}

/// Render the old→new diff view with gutter, word highlights and syntax
/// colours per `opts`.
///
/// # Panics
///
/// Panics when the documented invariant is violated: `Context` / `Removed`
/// rows must carry the old side and `Added` rows the new side.
/// [`aligned_line_pairs`] guarantees this by construction.
#[must_use]
pub fn render_diff_view(
    original: &str,
    patched: &str,
    extension: &str,
    opts: &DiffViewOptions,
) -> String {
    let theme = opts
        .theme
        .clone()
        .unwrap_or_else(|| highlight::default_theme().to_string());
    let mut out = String::new();
    for pair in aligned_line_pairs(original, patched) {
        match pair.kind {
            PairKind::Context => {
                let (_, text) = pair.old.expect("context rows carry old text");
                push_line(
                    &mut out,
                    GUTTER_CONTEXT,
                    Some(&text),
                    extension,
                    &theme,
                    opts,
                );
            }
            PairKind::Removed => {
                let (_, text) = pair.old.expect("removed rows carry old text");
                push_line(
                    &mut out,
                    GUTTER_REMOVED,
                    Some(&text),
                    extension,
                    &theme,
                    opts,
                );
            }
            PairKind::Added => {
                let (_, text) = pair.new.expect("added rows carry new text");
                push_line(&mut out, GUTTER_ADDED, Some(&text), extension, &theme, opts);
            }
            PairKind::Modified => {
                let (_, old_text) = pair.old.expect("modified rows carry old text");
                let (_, new_text) = pair.new.expect("modified rows carry new text");
                if opts.colour && opts.word_diff {
                    let (old_changes, new_changes) = word_diff(&old_text, &new_text);
                    push_word_line(&mut out, GUTTER_MODIFIED, &old_changes, true);
                    push_word_line(&mut out, GUTTER_MODIFIED, &new_changes, false);
                } else {
                    push_line(
                        &mut out,
                        GUTTER_MODIFIED,
                        Some(&old_text),
                        extension,
                        &theme,
                        opts,
                    );
                    push_line(
                        &mut out,
                        GUTTER_MODIFIED,
                        Some(&new_text),
                        extension,
                        &theme,
                        opts,
                    );
                }
            }
        }
    }
    out
}

/// Append one gutter row: syntax-highlighted when colour is on, plain
/// otherwise. Zero ANSI escapes escape this function when `opts.colour` is
/// `false`.
fn push_line(
    out: &mut String,
    gutter: char,
    text: Option<&str>,
    extension: &str,
    theme: &str,
    opts: &DiffViewOptions,
) {
    let text = text.unwrap_or("");
    let symbol = match gutter {
        GUTTER_ADDED | GUTTER_REMOVED | GUTTER_MODIFIED => gutter,
        _ => GUTTER_CONTEXT,
    };
    if !opts.colour {
        out.push(symbol);
        out.push(' ');
        out.push_str(text);
        out.push('\n');
        return;
    }
    let gutter_colour = match symbol {
        GUTTER_ADDED => GREEN_FG,
        GUTTER_REMOVED => RED_FG,
        GUTTER_MODIFIED => YELLOW_FG,
        _ => "",
    };
    out.push_str(gutter_colour);
    out.push(symbol);
    out.push_str(ANSI_RESET);
    out.push(' ');
    if text.is_empty() {
        out.push('\n');
        return;
    }
    let highlighted = highlight::highlight(text, extension, theme);
    out.push_str(highlighted.trim_end_matches('\n'));
    out.push('\n');
}

/// Append one word-level highlighted row (§4.2): removed words get a red
/// background, added words a green background, unchanged words stay plain.
fn push_word_line(out: &mut String, gutter: char, changes: &[WordChange], old_side: bool) {
    out.push_str(YELLOW_FG);
    out.push(gutter);
    out.push_str(ANSI_RESET);
    out.push(' ');
    for change in changes {
        let is_marked = if old_side {
            matches!(change.change_type, ChangeType::Removed)
        } else {
            matches!(change.change_type, ChangeType::Added)
        };
        if is_marked {
            let bg = if old_side { RED_BG } else { GREEN_BG };
            out.push_str(bg);
            out.push_str(&change.text);
            out.push_str(ANSI_RESET);
        } else {
            out.push_str(&change.text);
        }
    }
    out.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligned_pairs_mark_modified_added_removed_and_context() {
        let pairs = aligned_line_pairs("a\nb\nc\n", "a\nB\nc\nd\n");
        let kinds: Vec<PairKind> = pairs.iter().map(|p| p.kind).collect();
        assert_eq!(
            kinds,
            vec![
                PairKind::Context,
                PairKind::Modified,
                PairKind::Context,
                PairKind::Added,
            ]
        );
        let modified = &pairs[1];
        assert_eq!(modified.old.as_ref().unwrap().1, "b");
        assert_eq!(modified.new.as_ref().unwrap().1, "B");
    }

    #[test]
    fn render_diff_view_uses_gutter_symbols() {
        let view = render_diff_view(
            "fn main() {\n    let x = 1;\n}\n",
            "fn main() {\n    let x = 2;\n}\n",
            "rs",
            &DiffViewOptions {
                colour: false,
                ..DiffViewOptions::default()
            },
        );
        assert!(view.contains("~     let x = 1;"), "{view}");
        assert!(view.contains("~     let x = 2;"), "{view}");
        assert!(view.contains("  fn main() {"), "{view}");
        assert!(
            !view.contains('\u{1b}'),
            "colour off must emit no ANSI: {view}"
        );
    }

    #[test]
    fn render_diff_view_colour_adds_ansi_and_word_highlights() {
        let view = render_diff_view(
            "let alpha = compute(alpha);\n",
            "let alpha = compute(beta);\n",
            "rs",
            &DiffViewOptions::default(),
        );
        assert!(view.contains(GUTTER_MODIFIED), "{view}");
        assert!(
            view.contains(RED_BG) && view.contains(GREEN_BG),
            "word-level backgrounds expected: {view}"
        );
        assert!(view.contains("beta"), "{view}");
    }

    #[test]
    fn render_diff_view_without_word_diff_keeps_gutter_only() {
        let view = render_diff_view(
            "let alpha = compute(alpha);\n",
            "let alpha = compute(beta);\n",
            "rs",
            &DiffViewOptions {
                word_diff: false,
                colour: false,
                ..DiffViewOptions::default()
            },
        );
        assert_eq!(view.matches('~').count(), 2);
        assert!(!view.contains('\u{1b}'));
    }

    #[test]
    fn colour_requested_honours_flag() {
        assert!(!colour_requested(true));
    }

    #[test]
    fn identical_content_renders_only_context_rows() {
        let view = render_diff_view(
            "fn a() {}\n",
            "fn a() {}\n",
            "rs",
            &DiffViewOptions {
                colour: false,
                ..DiffViewOptions::default()
            },
        );
        assert!(view.contains("  fn a() {}"), "{view}");
        assert!(!view.contains('~') && !view.contains('+') && !view.contains('-'));
    }
}
