use patch_ts_gate::gate::StageResult;
use std::fmt::Write as _;
#[cfg(not(target_arch = "wasm32"))]
use termimad::MadSkin;

/// Render a gate report in Markdown and return the string.
#[must_use]
pub fn render_gate_report_md(stages: &[StageResult], passed: bool) -> String {
    let mut md = String::new();
    md.push_str("## 🔧 patch‑ts Gate Report\n\n");
    md.push_str("| Stage | Status | Details |\n");
    md.push_str("|-------|--------|---------|\n");
    for stage in stages {
        let icon = if stage.passed { "✅" } else { "❌" };
        let _ = writeln!(md, "| {} | {} | {} |", stage.name, icon, stage.details);
    }
    let _ = writeln!(
        md,
        "\n**Overall:** {}",
        if passed { "✅ Passed" } else { "❌ Failed" }
    );
    md
}

/// Print the Markdown report to the terminal through termimad, falling back
/// to plain text. WASM builds have no terminal, so there the report is
/// always printed plainly (docs/patch-ts-v1.10.0.md §3.5).
pub fn print_md(md: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let skin = MadSkin::default(); // MadSkin::default returns MadSkin directly
        if termimad::terminal_size() == (0, 0) {
            println!("{md}");
        } else {
            skin.print_text(md);
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        println!("{md}");
    }
}

/// Render a code-review report as Markdown (docs/patch-ts-v1.11.0.md §4.4):
/// a findings table plus the recommended action, suitable for PR comments.
#[must_use]
pub fn render_review_report_md(report: &patch_ts_gate::review::ReviewReport) -> String {
    let mut md = String::new();
    md.push_str("## \u{1f4cb} patch\u{2011}ts Code Review Report\n\n");
    md.push_str("| Agent | Severity | Details |\n");
    md.push_str("|-------|----------|---------|\n");
    for finding in &report.findings {
        let icon = if finding.severity == "pass" {
            "✅"
        } else {
            "❌"
        };
        let details = finding.details.replace('|', "\\|");
        let _ = writeln!(
            md,
            "| {} {} | {} | {} |",
            icon, finding.agent, finding.severity, details
        );
    }
    let _ = writeln!(md, "\n**Action:** {}", report.action);
    md
}

#[cfg(test)]
mod tests {
    use super::*;
    use patch_ts_gate::gate::StageResult;

    #[test]
    fn gate_report_md_lists_stages_and_status() {
        let stages = vec![
            StageResult {
                name: "syntax".to_string(),
                passed: true,
                details: String::new(),
            },
            StageResult {
                name: "compile".to_string(),
                passed: false,
                details: "boom".to_string(),
            },
        ];
        let md = render_gate_report_md(&stages, false);
        assert!(md.contains("syntax"));
        assert!(md.contains("compile"));
        assert!(md.contains("boom"));
        assert!(md.contains("fail") || md.contains("❌") || md.contains("FAIL"));
    }

    #[test]
    fn print_md_writes_without_panicking() {
        print_md("# hello");
    }

    #[test]
    fn review_report_md_lists_findings_and_action() {
        use patch_ts_gate::review::{AgentFinding, ReviewReport};
        let report = ReviewReport {
            findings: vec![AgentFinding {
                agent: "syntax".to_string(),
                severity: "pass".to_string(),
                details: "AST valid".to_string(),
            }],
            action: "apply".to_string(),
            overall_passed: true,
        };
        let md = render_review_report_md(&report);
        assert!(md.contains("## "));
        assert!(md.contains("| Agent"));
        assert!(md.contains("syntax"));
        assert!(md.contains("AST valid"));
        assert!(md.contains("Action"));
        assert!(md.contains("apply"));
    }
}
