use clap::Parser;
pub mod adapt;
pub mod attest;
pub mod context;
pub mod entity;
pub mod evolve;
pub mod fix;
pub mod generate_tests;
#[cfg(not(target_arch = "wasm32"))]
pub mod git;
pub mod index;
pub mod key;
#[cfg(not(target_arch = "wasm32"))]
pub mod lsp;
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp;
pub mod provenance;
pub mod recall;
pub mod trace_verify;
pub mod undo;
pub mod verify;
#[cfg(not(target_arch = "wasm32"))]
pub mod watch;

// Slices 3 and 4 of docs/patch-ts-v1.17.0.md §4 Phase 1: the shared argument
// types, the heal/semdiff/explain/gate/score/review/impact handlers and —
// new with slice 4 — the patch/balance handlers with their heredoc and
// SEARCH/REPLACE parsers live in the real `patch-ts-cli` crate; re-exported
// here so the dispatch below and every external `patch_ts::cli::…` path keep
// working unchanged (§2 G5).
pub use patch_ts_cli::cli::{
    balance, explain, gate, heal, heredoc, heritage, impact, patch, review, score, semdiff, types,
};

use anyhow::Result;
use types::{Cli, Command};

///
/// # Errors
///
/// Returns an error if the operation fails.
pub fn run() -> Result<()> {
    let cli = Cli::parse();
    match &cli.command {
        Command::Patch(args) => {
            if let Some(ref file) = args.file {
                crate::validate::validate_path(file, args.allow_all_paths)?;
            }
            if let Some(ref old) = args.old {
                crate::validate::validate_string(old, "--old")?;
            }
            if let Some(ref new) = args.new {
                crate::validate::validate_string(new, "--new")?;
            }
            if let Some(ref expect) = args.expect {
                crate::validate::validate_string(expect, "--expect")?;
            }
            if let Some(ref content) = args.content {
                crate::validate::validate_string(content, "--content")?;
            }
        }
        Command::Balance(args) => {
            if let Some(ref file) = args.file {
                crate::validate::validate_path(file, args.toggles.allow_all_paths)?;
            }
        }
        _ => {}
    }
    let result = match cli.command {
        Command::Patch(args) => patch::handle_patch(&args),
        Command::Balance(args) => balance::handle_balance(&args),
        Command::Explain(args) => explain::handle_explain(&args),
        Command::Fix(args) => fix::handle_fix(&args),
        #[cfg(not(target_arch = "wasm32"))]
        Command::Git(git_args) => git::handle_git(&git_args),
        Command::SemDiff(args) => semdiff::handle_sem_diff(&args),
        Command::Provenance(args) => provenance::handle_provenance_query(&args),
        Command::Gate(args) => gate::handle_gate(&args),
        Command::Score(args) => score::handle_score(&args),
        Command::Index(args) => index::handle_index(&args),
        Command::Evolve(args) => evolve::handle_evolve(&args),
        Command::Review(args) => review::handle_review(&args),
        Command::Attest(args) => attest::handle_attest(&args),
        Command::GenerateTests(args) => generate_tests::handle_generate_tests(&args),
        Command::Verify(args) => verify::handle_verify(&args),
        Command::TraceVerify(args) => trace_verify::handle_trace_verify(&args),
        #[cfg(not(target_arch = "wasm32"))]
        Command::Watch(args) => watch::handle_watch(&args),
        Command::Impact(args) => impact::handle_impact(&args),
        Command::Entity(args) => entity::handle_entity(&args),
        Command::Key(args) => key::handle_key(&args),
        Command::Heal(args) => heal::handle_heal(&args),
        Command::Recall(args) => recall::handle_recall(&args),
        Command::Context(args) => context::handle_context(&args),
        Command::Undo => undo::handle_undo(),
        Command::Redo => undo::handle_redo(),
        Command::History => undo::handle_history(),
        #[cfg(not(target_arch = "wasm32"))]
        Command::Lsp => lsp::handle_lsp(),
        #[cfg(not(target_arch = "wasm32"))]
        Command::Mcp => mcp::handle_mcp(),
        #[cfg(not(target_arch = "wasm32"))]
        Command::McpHttp(args) => mcp::handle_mcp_http(&args),
        #[cfg(not(target_arch = "wasm32"))]
        Command::McpGateway(args) => mcp::handle_mcp_gateway(&args),
        #[cfg(target_arch = "wasm32")]
        Command::Git(_)
        | Command::Watch(_)
        | Command::Lsp
        | Command::Mcp
        | Command::McpHttp(_)
        | Command::McpGateway(_) => {
            anyhow::bail!(
                "this subcommand needs the native binary; WASM builds only carry \
                 the core patching engine (docs/patch-ts-v1.10.0.md §3.5)"
            )
        }
        Command::AdaptThreshold => adapt::handle_adapt_threshold(),
        Command::AdaptStrategy => adapt::handle_adapt_strategy(),
    };
    if let Err(ref e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
    Ok(())
}
