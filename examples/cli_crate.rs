//! The CLI surface through the real `patch-ts-cli` crate
//! (docs/patch-ts-v1.17.0.md workspace slice 3): argument parsing, the
//! visual diff presentation and the gate report rendering are exercised
//! directly through `patch_ts_cli::` — no re-export detour through the root
//! package.
//!
//! Run with `cargo run --example cli_crate`.

use clap::Parser;
use patch_ts_cli::cli::types::{Cli, Command};
use patch_ts_cli::diff_view::{DiffViewOptions, render_diff_view};
use patch_ts_cli::highlight::highlight;
use patch_ts_gate::gate::StageResult;
use patch_ts_gate::score::ReliabilityScore;

fn main() -> anyhow::Result<()> {
    // §3.1: `cli/types.rs` is the shared argument parser of the CLI crate.
    // Parsing here is the exact code path `patch-ts <cmd>` runs.
    let cli = Cli::try_parse_from([
        "patch-ts",
        "heal",
        "--file",
        "demo.rs",
        "--max-cost",
        "7",
        "--heuristic",
        "balanced",
    ])?;
    let Command::Heal(args) = cli.command else {
        anyhow::bail!("expected the Heal variant");
    };
    println!(
        "parsed command: heal(file={}, max_cost={}, heuristic={})",
        args.file, args.max_cost, args.heuristic
    );

    // §3.1: the gutter diff view with word-level highlights, the same
    // renderer `patch-ts review` prints (docs/patch-ts-v1.11.0.md §4.6).
    let view = render_diff_view(
        "fn main() {\n    let x = 1;\n}\n",
        "fn main() {\n    let x = 2;\n}\n",
        "rs",
        &DiffViewOptions {
            theme: None,
            colour: true,
            word_diff: true,
        },
    );
    print!("{view}");

    // Syntax highlighting feeds the diff view (§4.1); the highlighted text
    // carries ANSI escapes for the chosen theme.
    let highlighted = highlight("let total = compute(input);\n", "rs", "dark");
    anyhow::ensure!(
        highlighted.contains('\u{1b}'),
        "syntax highlighting must produce ANSI escapes"
    );
    println!("highlighted line carries {} ANSI bytes", highlighted.len());

    // §3.2: the CLI crate renders gate-owned report types — the scorecard
    // (docs/patch-ts-v1.11.0.md §4.5) and the Markdown gate report (§4.4).
    let mut dimensions = std::collections::HashMap::new();
    dimensions.insert("syntax".to_string(), 92u8);
    dimensions.insert("security".to_string(), 74u8);
    let score = ReliabilityScore {
        overall: 88,
        dimensions,
    };
    println!(
        "{}",
        patch_ts_cli::scorecard::render_scorecard(&score, false)
    );

    let stages = vec![
        StageResult {
            name: "syntax".to_string(),
            passed: true,
            details: "AST valid".to_string(),
        },
        StageResult {
            name: "compile".to_string(),
            passed: true,
            details: "cargo check passed".to_string(),
        },
    ];
    let md = patch_ts_cli::render_md::render_gate_report_md(&stages, true);
    patch_ts_cli::render_md::print_md(&md);
    Ok(())
}
