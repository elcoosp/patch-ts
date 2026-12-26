use super::types::ScoreArgs;
use anyhow::Result;
///
/// # Errors
///
/// Returns an error if the content cannot be generated from the input.
pub fn handle_score(args: &ScoreArgs) -> Result<()> {
    let content = std::fs::read_to_string(&args.file)?;
    let syntax_valid = {
        let mut lang = patch_ts_core::ast::detect_language(std::path::Path::new(&args.file))?;
        let parse_result = lang.parse(&content);
        lang.is_valid(&parse_result)
    };
    let compile_success = {
        let result =
            patch_ts_gate::compile::compile_check(std::path::Path::new(&args.file), "rs", 30)?;
        result.success
    };
    let confidence = args.confidence.unwrap_or(0.9);
    let uniqueness_score = args.uniqueness_score.unwrap_or(0.5);
    let cross_file_impact = args.cross_file_impact.unwrap_or(0);
    let historical_success_rate = patch_ts_gate::score::historical_success_rate();
    let ctx = patch_ts_gate::score::ScoreContext {
        syntax_valid,
        compile_success,
        confidence,
        uniqueness_score,
        cross_file_impact,
        historical_success_rate,
    };
    let score = patch_ts_gate::score::calculate_score(&ctx);
    if args.json {
        println!("{}", serde_json::to_string(&score)?);
    } else if args.markdown {
        // docs/patch-ts-v1.11.0.md §4.4: Markdown scorecard with plain-text
        // bars, suitable for PR comments.
        let md = crate::scorecard::render_scorecard_md(&score);
        crate::render_md::print_md(&md);
    } else {
        let colour = crate::diff_view::colour_requested(args.no_color);
        println!("{}", crate::scorecard::render_scorecard(&score, colour));
    }
    Ok(())
}
