use patch_ts_gate::score::ReliabilityScore;
use std::fmt::Write as _;

/// Render a colour‑coded terminal scorecard (docs/patch-ts-v1.11.0.md §4.5).
/// Returns a String with ANSI escape codes; pass `colour = false` (the
/// `--no-color` flag, `NO_COLOR` or `CLICOLOR=0`) to get the plain variant.
#[must_use]
pub fn render_scorecard(score: &ReliabilityScore, colour: bool) -> String {
    let mut out = String::new();
    out.push_str("\n\u{1f4ca} Reliability Scorecard\n\n");
    let _ = writeln!(out, "Overall: {}/100", score.overall);
    out.push_str(&bar("Overall        ", score.overall, colour));
    out.push('\n');

    for (dim, val) in &score.dimensions {
        out.push_str(&bar(&format!("{dim:16}"), *val, colour));
        out.push('\n');
    }
    out.push('\n');
    out
}

/// Render the scorecard as a Markdown table with plain-text bars
/// (docs/patch-ts-v1.11.0.md §4.4) — no ANSI escapes, safe for PR comments.
#[must_use]
pub fn render_scorecard_md(score: &ReliabilityScore) -> String {
    let mut md = String::new();
    md.push_str("## \u{1f4ca} patch\u{2011}ts Score Card\n\n");
    md.push_str("| Dimension | Score | Bar |\n");
    md.push_str("|-----------|-------|-----|\n");
    md.push_str(&md_row("Overall", score.overall));
    for (dim, val) in &score.dimensions {
        md.push_str(&md_row(dim, *val));
    }
    md
}

fn md_row(label: &str, value: u8) -> String {
    let filled = usize::from(value) * 20 / 100;
    let empty = 20 - filled;
    format!(
        "| {label} | {value} | {}{} |\n",
        "█".repeat(filled),
        "░".repeat(empty)
    )
}

fn bar(label: &str, value: u8, colour: bool) -> String {
    let filled = usize::from(value) * 20 / 100;
    let empty = 20 - filled;
    let ansi = match value {
        0..=39 => "\x1b[31m",  // red
        40..=69 => "\x1b[33m", // yellow
        _ => "\x1b[32m",       // green
    };
    if colour {
        format!(
            "{} {} {}{}{}\x1b[0m",
            label,
            value,
            ansi,
            "█".repeat(filled),
            "░".repeat(empty)
        )
    } else {
        format!(
            "{} {} {}{}",
            label,
            value,
            "█".repeat(filled),
            "░".repeat(empty)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn sample_score() -> ReliabilityScore {
        let mut dimensions = HashMap::new();
        dimensions.insert("syntax".to_string(), 90u8);
        dimensions.insert("security".to_string(), 70u8);
        ReliabilityScore {
            overall: 88,
            dimensions,
        }
    }

    #[test]
    fn scorecard_renders_overall_and_dimensions() {
        let rendered = render_scorecard(&sample_score(), true);
        assert!(rendered.contains("88"));
        assert!(rendered.contains("syntax"));
        assert!(rendered.contains("security"));
    }

    #[test]
    fn scorecard_plain_variant_has_no_ansi() {
        let rendered = render_scorecard(&sample_score(), false);
        assert!(
            !rendered.contains('\u{1b}'),
            "--no-color must strip ANSI from the scorecard: {rendered}"
        );
        assert!(rendered.contains("88"));
    }

    #[test]
    fn scorecard_markdown_has_table_and_bars() {
        let md = render_scorecard_md(&sample_score());
        assert!(md.contains("## "));
        assert!(md.contains("| Dimension |"));
        assert!(md.contains("| Overall | 88 |"));
        assert!(md.contains('\u{2588}') || md.contains('\u{2591}'));
        assert!(!md.contains('\u{1b}'), "markdown bars must be plain: {md}");
    }
}
