//! Cross-file impact through the real tree-sitter call graph
//! (docs/patch-ts-v1.10.0.md §3.6): build the project graph and list the
//! call sites a rename would affect, the same lookup `gate --stages
//! cross_file` and the MCP `impact` resource perform.
//!
//! Run from a Rust project root with `cargo run --example crossfile_impact`.

use patch_ts::crossfile::build_project_call_graph;
use std::path::Path;

fn main() {
    let root = Path::new(".");
    let graph = build_project_call_graph(root);
    println!("{} call edges across the project", graph.edges.len());

    let target = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "main".to_string());
    let direct = graph.callers_of(&target);
    if direct.is_empty() {
        println!("no callers of '{target}' found");
        return;
    }
    println!("direct callers of '{target}':");
    for edge in &direct {
        println!(
            "  {}:{}:{} ({})",
            edge.caller_file, edge.caller_line, edge.caller_column, edge.caller_function
        );
    }

    let recursive = graph.all_callers_recursive(&target);
    if recursive.len() > direct.len() {
        println!(
            "transitive callers add {} more site(s)",
            recursive.len() - direct.len()
        );
    }
}
