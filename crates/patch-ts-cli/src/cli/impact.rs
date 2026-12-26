use super::types::ImpactArgs;
use anyhow::Result;
///
/// # Errors
///
/// Returns an error if the operation fails.
pub fn handle_impact(args: &ImpactArgs) -> Result<()> {
    let graph = patch_ts_core::crossfile::build_project_call_graph(std::path::Path::new("."));
    let edges = if args.recursive {
        graph.all_callers_recursive(&args.symbol)
    } else {
        graph.callers_of(&args.symbol)
    };
    if args.json {
        let vec: Vec<_> = edges
            .iter()
            .map(|e| {
                serde_json::json!({
                    "file": e.caller_file,
                    "line": e.caller_line,
                    "column": e.caller_column
                })
            })
            .collect();
        println!("{}", serde_json::to_string(&vec)?);
    } else if edges.is_empty() {
        println!("No callers found for '{}'", args.symbol);
    } else {
        // docs/patch-ts-v1.11.0.md §4.1: caller paths are highlighted;
        // `--no-color`/`NO_COLOR`/`CLICOLOR=0` fall back to plain text.
        let colour = crate::diff_view::colour_requested(args.no_color);
        for edge in edges {
            let location = format!(
                "{}:{}:{}",
                edge.caller_file, edge.caller_line, edge.caller_column
            );
            if colour {
                println!("\u{1b}[36m{location}\u{1b}[0m");
            } else {
                println!("{location}");
            }
        }
    }
    Ok(())
}
