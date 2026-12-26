//! The remaining command handlers through the real crates
//! (docs/patch-ts-v1.17.0.md workspace slice 5): every handler the root
//! dispatch re-exports now lives in `patch_ts_cli::cli::`, with its backing
//! engines in `patch_ts_core` and `patch_ts_gate` — exercised directly
//! through the crate paths, no re-export detour through the root package.
//!
//! Run with `cargo run --example cli_handlers`.

use clap::Parser;
use patch_ts_cli::cli::types::{Cli, Command, RecallArgs};
use patch_ts_cli::cli::{entity, recall};
use patch_ts_core::context::context_for_file;
use patch_ts_gate::invariant::{extract_invariants, verify_invariants};

fn main() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let sample = dir.path().join("sample.rs");
    std::fs::write(
        &sample,
        "fn alpha() {\n    let ready = true;\n}\n\nfn beta() {\n    alpha();\n}\n",
    )?;

    // §3.1: argument parsing is the exact code path `patch-ts <cmd>` runs.
    let cli = Cli::try_parse_from([
        "patch-ts",
        "recall",
        "--file",
        sample.to_str().unwrap(),
        "--line",
        "1",
        "--old",
        "fn alpha() {}",
        "--new",
        "fn alpha() { let ready = false; }",
        "--error-code",
        "E0106",
        "--json",
        "--minimal",
    ])?;
    let Command::Recall(args) = cli.command else {
        anyhow::bail!("expected the Recall variant");
    };
    // The recall handler (moved with slice 5) builds the token-budgeted
    // retry context from the engine in `patch-ts-core` (§3.1: recall).
    recall::handle_recall(&args)?;
    let minimal = RecallArgs {
        minimal: true,
        json: true,
        ..args
    };
    recall::handle_recall(&minimal)?;

    // The entity handler lists AST entities through the `Language` trait.
    let list = patch_ts_cli::cli::types::EntityArgs {
        action: patch_ts_cli::cli::types::EntityAction::List {
            file: sample.to_string_lossy().into_owned(),
            json: false,
        },
    };
    entity::handle_entity(&list)?;

    // The predictive context engine behind `patch-ts context` lives in
    // `patch-ts-core` next to the `ast`/`knowledge` modules it consumes.
    let bundle = context_for_file(&sample, Some(5), None, Some(400))?;
    println!(
        "--- context ---\n{}",
        patch_ts_core::context::render_human(&bundle)
    );

    // The invariant checker behind `patch-ts verify` is post-patch
    // verification machinery, hosted by `patch-ts-gate`.
    let source = "fn alpha() {\n    let ready = true;\n}\n//@ invariant ready_flag: alpha keeps a ready flag\n";
    let invariants = extract_invariants(source);
    anyhow::ensure!(
        invariants.len() == 1 && invariants[0].kind == "invariant",
        "expected one //@ invariant marker, got {invariants:?}"
    );
    let violations = verify_invariants(source, "fn alpha() {\n    let ready = false;\n}\n");
    println!(
        "invariants: {} extracted, {} violations on the mutated body",
        invariants.len(),
        violations.len()
    );
    Ok(())
}
