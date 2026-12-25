//! Visual diff view through the library path (docs/patch-ts-v1.11.0.md
//! §4.1, §4.2, §4.6): the same renderer the `patch` and `review` commands
//! print — gutter indicators (`+`, `-`, `~`), word-level token highlights
//! and syntect syntax colours, plus the Markdown scorecard renderer used by
//! `score --markdown`.
//!
//! Run with `cargo run --example visual_diff`.

use patch_ts::diff_view::{DiffViewOptions, colour_requested, render_diff_view};
use patch_ts::render_md::render_review_report_md;
use patch_ts::review::{AgentFinding, ReviewReport};

fn main() {
    let original = "fn main() {\n    let greeting = \"hello\";\n    let count = compute(alpha);\n    println!(\"{greeting}\");\n}\n";
    let patched = "fn main() {\n    let greeting = \"hello world\";\n    let count = compute(beta);\n    println!(\"{greeting}\");\n}\n";

    println!("== plain diff view (--no-color / NO_COLOR) ==");
    let plain = render_diff_view(
        original,
        patched,
        "rs",
        &DiffViewOptions {
            colour: false,
            ..DiffViewOptions::default()
        },
    );
    print!("{plain}");

    if colour_requested(false) {
        println!("== colour diff view with word-level highlights ==");
        let coloured = render_diff_view(original, patched, "rs", &DiffViewOptions::default());
        print!("{coloured}");
    } else {
        println!("colour disabled via NO_COLOR/CLICOLOR — plain view only");
    }

    let report = ReviewReport {
        findings: vec![AgentFinding {
            agent: "syntax".to_string(),
            severity: "pass".to_string(),
            details: "patched content parses cleanly".to_string(),
        }],
        action: "apply".to_string(),
        overall_passed: true,
    };
    println!("== Markdown review report (`review --markdown`) ==");
    println!("{}", render_review_report_md(&report));
}
