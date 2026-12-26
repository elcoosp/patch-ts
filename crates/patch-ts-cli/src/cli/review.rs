use super::types::ReviewArgs;
use anyhow::Result;
///
/// # Errors
///
/// Returns an error if the gated operation fails.
pub fn handle_review(args: &ReviewArgs) -> Result<()> {
    let file_path = std::path::Path::new(&args.file);
    let old = std::fs::read_to_string(file_path)?;
    let new = if args.new == "-" {
        old.clone()
    } else {
        args.new.clone()
    };
    let report = patch_ts_gate::review::run_review(file_path, &old, &new);
    if args.json {
        println!("{}", serde_json::to_string(&report)?);
    } else if args.report.markdown {
        // docs/patch-ts-v1.11.0.md §4.4: Markdown review report suitable for
        // PR comments.
        let md = crate::render_md::render_review_report_md(&report);
        crate::render_md::print_md(&md);
    } else {
        // docs/patch-ts-v1.11.0.md §4.2/§4.6: the review shows the old→new
        // diff view (gutter + word-level highlights) alongside the findings.
        let view_options = crate::diff_view::DiffViewOptions {
            theme: args.visual.theme.clone(),
            colour: crate::diff_view::colour_requested(args.visual.no_color),
            word_diff: !args.visual.no_word_diff,
        };
        let extension = file_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("txt");
        print!(
            "{}",
            crate::diff_view::render_diff_view(&old, &new, extension, &view_options)
        );
        println!("Code Review Report:");
        for finding in &report.findings {
            let icon = if finding.severity == "pass" {
                "✅"
            } else {
                "❌"
            };
            println!("  {} {} – {}", icon, finding.agent, finding.details);
        }
        println!("Action: {}", report.action);
    }
    Ok(())
}
