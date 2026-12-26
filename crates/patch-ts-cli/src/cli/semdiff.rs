use super::types::SemDiffArgs;
use anyhow::Result;
use patch_ts_core::semdiff::ChangeType;
///
/// # Errors
///
/// Returns an error if the content cannot be generated from the input.
pub fn handle_sem_diff(args: &SemDiffArgs) -> Result<()> {
    let old_content = std::fs::read_to_string(&args.old)?;
    let new_content = std::fs::read_to_string(&args.new)?;
    let lang = if let Some(ref file) = args.file {
        std::path::Path::new(file)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("rs")
    } else {
        std::path::Path::new(&args.old)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("rs")
    };
    let old_entities = patch_ts_core::semdiff::extract_entities(&old_content, lang)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let new_entities = patch_ts_core::semdiff::extract_entities(&new_content, lang)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let changes = patch_ts_core::semdiff::diff_entities(&old_entities, &new_entities);
    if args.json {
        println!("{}", serde_json::to_string(&changes)?);
    } else {
        for change in &changes {
            let symbol = match change.change_type {
                ChangeType::Added => "⊕",
                ChangeType::Removed => "⊖",
                ChangeType::Modified => "∆",
                ChangeType::Moved => "⇢",
            };
            println!("{} {} {}", symbol, change.entity.kind, change.entity.name);
        }
    }
    Ok(())
}
