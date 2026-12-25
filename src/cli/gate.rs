use super::types::GateArgs;
use crate::render_md::render_gate_report_md;
use anyhow::Result;
use std::path::Path;
///
/// # Errors
///
/// Returns an error if the gated operation fails.
pub fn handle_gate(args: &GateArgs) -> Result<()> {
    let file_path = Path::new(&args.file);
    let content = std::fs::read_to_string(file_path)?;
    // Content-comparing stages (e.g. `cross_file`) take the pre/post-patch
    // contents from `--old`/`--new`; both default to the file on disk so a
    // plain `gate` run behaves exactly as before.
    let old = args.old.clone().unwrap_or_else(|| content.clone());
    let new = args.new.clone().unwrap_or_else(|| content.clone());
    let stages: Vec<String> = args
        .stages
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let result = if args.parallel {
        crate::gate::run_gate_parallel(&stages, file_path, &old, &new, args.compile_timeout)?
    } else {
        crate::gate::run_gate(&stages, file_path, &old, &new, args.compile_timeout)?
    };
    if args.markdown {
        let md = render_gate_report_md(&result.stages, result.passed);
        crate::render_md::print_md(&md);
    } else if args.json {
        println!("{}", serde_json::to_string(&result)?);
    } else {
        for stage in &result.stages {
            let status = if stage.passed { "✅" } else { "❌" };
            println!("{} {} – {}", status, stage.name, stage.details);
        }
        if !result.passed {
            std::process::exit(1);
        }
    }
    Ok(())
}
