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
    let adversarial_iterations = args
        .adversarial_iterations
        .unwrap_or(patch_ts_gate::gate::ADVERSARIAL_DEFAULT_ITERATIONS);
    // docs/patch-ts-v1.16.0.md §3.1: the `lsp` stage honours the
    // `--lsp-command`/`--lsp-args` overrides; without them the per-language
    // default table applies.
    let lsp_config = patch_ts_gate::gate::LspGateConfig {
        command: args.lsp_command.clone(),
        args: args.lsp_args.clone(),
    };
    let result = if args.parallel {
        patch_ts_gate::gate::run_gate_parallel_with_lsp(
            &stages,
            file_path,
            &old,
            &new,
            args.compile_timeout,
            adversarial_iterations,
            &lsp_config,
        )?
    } else {
        patch_ts_gate::gate::run_gate_with_lsp(
            &stages,
            file_path,
            &old,
            &new,
            args.compile_timeout,
            adversarial_iterations,
            &lsp_config,
        )?
    };
    if args.report.markdown {
        let md = render_gate_report_md(&result.stages, result.passed);
        crate::render_md::print_md(&md);
    } else if args.json {
        println!("{}", serde_json::to_string(&result)?);
    } else {
        // docs/patch-ts-v1.11.0.md G1: colour-coded pass/fail icons; the
        // colour switches are the §6.1 `--no-color` flag and the
        // `NO_COLOR`/`CLICOLOR=0` environment variables.
        let colour = crate::diff_view::colour_requested(args.colour.no_color);
        for stage in &result.stages {
            let status = if stage.passed {
                if colour {
                    "\u{1b}[32m✅\u{1b}[0m"
                } else {
                    "✅"
                }
            } else if colour {
                "\u{1b}[31m❌\u{1b}[0m"
            } else {
                "❌"
            };
            println!("{} {} – {}", status, stage.name, stage.details);
        }
        if !result.passed {
            std::process::exit(1);
        }
    }
    Ok(())
}
