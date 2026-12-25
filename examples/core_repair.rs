//! End-to-end delimiter repair through the real `patch-ts-core` crate
//! (docs/patch-ts-v1.17.0.md slice 1): the language layer, the repair search
//! and the heal heuristics all live in the core crate now, and this example
//! exercises them directly through `patch_ts_core::` — no re-export detour.
//!
//! Run with `cargo run --example core_repair`.

use patch_ts_core::ast::RustLanguage;
use patch_ts_core::repair::heal::{HealOptions, Heuristic, heal_file};

fn main() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("broken.rs");
    std::fs::write(&path, "fn main() {\n    let answer = 42;\n")?;

    let mut lang = RustLanguage::new();
    let options = HealOptions {
        max_cost: 5,
        heuristic: Heuristic::LanguageAware,
        apply: false,
        incremental: true,
    };
    let result = heal_file(&path, &options, &mut lang)?;

    println!("success: {}", result.success);
    println!("heuristic: {}", result.heuristic_used);
    for action in &result.actions {
        println!("action: {action:?}");
    }
    if let Some(repaired) = &result.repaired_content {
        println!("--- repaired ---\n{repaired}");
    }

    anyhow::ensure!(result.success, "heal did not repair the source");
    let repaired = result.repaired_content.expect("success implies content");
    anyhow::ensure!(
        repaired.contains("fn main() {}"),
        "repair must close the function"
    );
    Ok(())
}
