use super::types::ExplainArgs;
use anyhow::Result;
use patch_ts_core::diagnostics::{JsonDiagnostic, JsonError};
///
/// # Errors
///
/// Returns an error if the operation fails.
pub fn handle_explain(args: &ExplainArgs) -> Result<()> {
    let file_path = std::path::Path::new(&args.file);
    let mut lang = patch_ts_core::ast::detect_language(file_path)?;
    let diag = patch_ts_core::repair::explain_error(file_path, args.line, args.json, &mut *lang)?;
    if let Some(diag) = diag {
        if args.json {
            let json_err = JsonError {
                code: "patch_ts::syntax_error".to_string(),
                message: diag.details.clone(),
                span: patch_ts_core::diagnostics::JsonSpan {
                    file: args.file.clone(),
                    line: args.line,
                    column: 1,
                },
                context: String::new(),
                suggestion: Some("Run `patch-ts balance` to attempt automatic fix".to_string()),
                best_score: None,
                best_match_line: None,
                candidates: None,
                error_code: Some("E005".to_string()),
                retry_prompt: Some(diag.details.clone()),
            };
            println!(
                "{}",
                serde_json::to_string(&JsonDiagnostic::error(json_err))?
            );
        } else {
            eprintln!("{:?}", miette::Report::new(diag));
        }
    } else if args.json {
        println!("{}", serde_json::to_string(&JsonDiagnostic::success())?);
    }
    if !args.json {
        // docs/patch-ts-v1.11.0.md §4.1: the excerpt around the error line is
        // syntax-highlighted (`--theme`), with `--no-color`/`NO_COLOR`
        // falling back to plain text.
        print_highlighted_excerpt(file_path, args);
    }
    Ok(())
}

/// Print the source excerpt around `args.line` with the error line marked.
fn print_highlighted_excerpt(file_path: &std::path::Path, args: &ExplainArgs) {
    let Ok(content) = std::fs::read_to_string(file_path) else {
        return;
    };
    let lines: Vec<&str> = content.lines().collect();
    if lines.is_empty() {
        return;
    }
    let colour = crate::diff_view::colour_requested(args.no_color);
    let theme = args
        .theme
        .as_deref()
        .unwrap_or_else(|| crate::highlight::default_theme());
    let extension = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("txt");
    let start = args.line.saturating_sub(2).max(1);
    let end = (args.line.saturating_add(2)).min(lines.len());
    println!("Excerpt around line {}:", args.line);
    for (idx, line_text) in lines
        .iter()
        .enumerate()
        .skip(start - 1)
        .take(end - start + 1)
    {
        let line_no = idx + 1;
        let marker = if line_no == args.line { "->" } else { "  " };
        let body = if colour {
            crate::highlight::highlight(line_text, extension, theme)
                .trim_end_matches('\n')
                .to_string()
        } else {
            (*line_text).to_string()
        };
        println!("{marker} {line_no:>4} | {body}");
    }
}
