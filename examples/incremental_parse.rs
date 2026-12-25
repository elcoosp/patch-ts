//! Incremental parsing (docs/patch-ts-v1.10.0.md §3.3): keep the previous
//! `Tree` after an edit and re-parse the grown source through
//! `Language::parse_incremental`. The result must be structurally identical to
//! a full re-parse — the old tree is only a reuse hint.
//!
//! Run with `cargo run --example incremental_parse`.

use patch_ts::ast::{Language, RustLanguage};

fn main() {
    let mut lang = RustLanguage::new();
    let base = "fn main() {\n    let a = 1;\n}\n";
    let previous = lang.parse(base);
    println!("initial parse: valid={}", lang.is_valid(&previous));

    // The agent appends a function; instead of parsing from scratch, reuse
    // the previous tree and let tree-sitter revalidate only what changed.
    let grown = format!("{base}\nfn appended() {{}}\n");
    let started = std::time::Instant::now();
    let incremental = lang.parse_incremental(&grown, &previous);
    let incremental_time = started.elapsed();

    let started = std::time::Instant::now();
    let full = lang.parse(&grown);
    let full_time = started.elapsed();

    println!(
        "incremental: valid={} in {:?}",
        lang.is_valid(&incremental),
        incremental_time
    );
    println!(
        "full parse:  valid={} in {:?}",
        lang.is_valid(&full),
        full_time
    );
    println!(
        "structures identical: {}",
        incremental.structural_signature() == full.structural_signature()
    );
}
