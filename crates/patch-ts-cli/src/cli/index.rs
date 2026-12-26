use super::types::IndexArgs;
use anyhow::Result;
use std::path::Path;

/// Handle `patch-ts index`: resolve the knowledge graph from the persistent
/// cache (or rebuild it), then run the requested symbol query.
///
/// # Errors
///
/// Returns an error if the index cannot be built or persisted.
pub fn handle_index(args: &IndexArgs) -> Result<()> {
    let (kg, meta) = patch_ts_core::knowledge::load_or_build(Path::new("."), args.rebuild)?;
    if args.json {
        let mut value = serde_json::to_value(&kg)?;
        value["meta"] = serde_json::to_value(&meta)?;
        println!("{}", serde_json::to_string(&value)?);
    } else if meta.cached {
        println!(
            "Knowledge graph loaded from cache ({}): {} symbols, {} call edges.",
            meta.index_path,
            kg.symbols.len(),
            kg.call_edges.len()
        );
    } else {
        println!(
            "Knowledge graph built with {} symbols and {} call edges.",
            kg.symbols.len(),
            kg.call_edges.len()
        );
    }
    if let Some(ref symbol) = args.callers {
        let callers = kg.callers_of(symbol);
        if args.json {
            println!("{}", serde_json::to_string(&callers)?);
        } else if callers.is_empty() {
            println!("No callers found for '{symbol}'");
        } else {
            for caller in &callers {
                println!("{}:{}", caller.caller_file, caller.caller_line);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    #[test]
    fn test_index_json_includes_meta() {
        let dir = tempdir().unwrap();
        std::fs::write(dir.path().join("lib.rs"), "fn foo() {}\n").unwrap();
        let (kg, meta) = patch_ts_core::knowledge::load_or_build(dir.path(), false).unwrap();
        let mut value = serde_json::to_value(&kg).unwrap();
        value["meta"] = serde_json::to_value(&meta).unwrap();
        assert_eq!(value["meta"]["cached"], false);
        assert_eq!(value["meta"]["index_path"], ".patch-ts/index.json");
        assert!(value["call_edges"].is_array());
    }
}
