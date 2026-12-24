//! Build, persist and query the project index from the library API,
//! without shelling out to the CLI.
//!
//! Run from a Rust project root with `cargo run --example persistent_index`.

use patch_ts::knowledge;
use std::path::Path;

fn main() -> anyhow::Result<()> {
    let root = Path::new(".");
    // First call builds and persists `.patch-ts/index.json`; later calls
    // load it instantly unless a source file changed.
    let (kg, meta) = knowledge::load_or_build(root, false)?;
    if meta.cached {
        println!("cache hit: {}", meta.index_path);
    } else {
        println!("index rebuilt ({})", meta.index_path);
    }
    println!(
        "{} symbols, {} call edges",
        kg.symbols.len(),
        kg.call_edges.len()
    );

    let target = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "main".to_string());
    let callers = kg.callers_of(&target);
    if callers.is_empty() {
        println!("no callers of '{target}' found");
    } else {
        for caller in callers {
            println!(
                "'{target}' called from {}:{}",
                caller.caller_file, caller.caller_line
            );
        }
    }
    Ok(())
}
