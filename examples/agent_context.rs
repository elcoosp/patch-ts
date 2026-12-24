//! Ask the predictive context engine for a minimal, high-value bundle around
//! one location, the same way an agent would before patching.
//!
//! Run with `cargo run --example agent_context -- <file> <line>`.

use patch_ts::context::{context_for_file, render_human};
use std::path::Path;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let file = args.next().unwrap_or_else(|| "src/lib.rs".to_string());
    let line = args.next().and_then(|l| l.parse::<usize>().ok());
    let max_tokens = args.next().and_then(|t| t.parse::<usize>().ok());

    let bundle = context_for_file(Path::new(&file), line, None, max_tokens)?;
    print!("{}", render_human(&bundle));
    Ok(())
}
