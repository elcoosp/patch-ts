use super::types::ContextArgs;
use anyhow::{Result, bail};
use patch_ts_core::context::{context_for_file, render_human};
use std::path::Path;

/// Handle `patch-ts context`: emit a minimal, token-budgeted context bundle
/// for one target location (entity snippet, ranked lines, callers).
///
/// # Errors
///
/// Returns an error when neither `--line` nor `--symbol` is given, or when
/// the file, language or persistent index cannot be resolved.
pub fn handle_context(args: &ContextArgs) -> Result<()> {
    if args.line.is_none() && args.symbol.is_none() {
        bail!("context requires --line or --symbol to anchor the request");
    }
    let bundle = context_for_file(
        Path::new(&args.file),
        args.line,
        args.symbol.as_deref(),
        args.max_tokens,
    )?;
    if args.json {
        println!("{}", serde_json::to_string_pretty(&bundle)?);
    } else {
        print!("{}", render_human(&bundle));
    }
    Ok(())
}
