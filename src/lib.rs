// The root package is the composition root: the `patch-ts` binary shim and
// the §2 G5 re-export shell. Every module now lives in its plan-assigned
// crate (docs/patch-ts-v1.17.0.md §3.1/§3.2); the re-exports below keep every
// existing public path resolving unchanged.
//
// Host-only modules are gated out of WASM builds so `crates/patch-ts-wasm`
// can compile the core patching engine for wasm32-unknown-unknown
// (docs/patch-ts-v1.10.0.md §3.5): terminal UI, filesystem watchers, network
// transports and the WASM plugin runtime itself have no meaning in a browser
// sandbox.
pub mod cli;

// Slices 1–2: the AST/matching/repair/plugin/filesystem/semdiff domain and
// the validation pipeline live in `patch-ts-core` and `patch-ts-gate`.
pub use patch_ts_core::identifiers as identifier;
pub use patch_ts_core::repair::heal;
pub use patch_ts_core::{
    ast, crossfile, diagnostics, fs, indent, marker, matching, matching_flex, num, repair, semdiff,
};
#[cfg(not(target_arch = "wasm32"))]
pub use patch_ts_core::{plugin, plugin_bindings};
pub use patch_ts_gate::{audit, compile, evolve, gate, lsp_client, review, score, security};

// Slice 3: the CLI surface — shared argument types, the first handler group
// and the visual diff presentation.
pub use patch_ts_cli::{diff_view, highlight, render_md, scorecard, word_diff};

// Slice 4: the patch/recall/knowledge engines, the patch/balance/TUI/remote
// handlers, the post-patch verification pipeline and the MCP surface.
#[cfg(not(target_arch = "wasm32"))]
pub use patch_ts_cli::{remote, tui};
pub use patch_ts_core::{
    comment_preserve, file, history, knowledge, patch, patchex, provenance, recall, sanitize,
    session, symbols,
};
pub use patch_ts_gate::verify;
#[cfg(not(target_arch = "wasm32"))]
pub use patch_ts_mcp::mcp_http;
pub use patch_ts_mcp::{coverage, dashboard, mcp, mcp_gateway};

// Slice 5: the remaining handler groups and their backing modules — the
// in-memory API, the predictive context engine, SCITT signing and CRA
// attestation, the fix suggester, the diff extractor, the curiosity test
// generator and the adaptive-threshold helpers in `patch-ts-core`; the
// invariant checker, spec validator and pipeline runner in `patch-ts-gate`;
// every remaining subcommand handler, the input validators and the
// host-only lsp/watch backends in `patch-ts-cli`.
#[cfg(not(target_arch = "wasm32"))]
pub use patch_ts_cli::lsp;
pub use patch_ts_cli::validate;
#[cfg(not(target_arch = "wasm32"))]
pub use patch_ts_cli::watch;
pub use patch_ts_core::{
    adaptive, api, attest, config, context, curiosity, extract, fix, history_adaptive, scitt,
};
pub use patch_ts_gate::{invariant, pipeline, spec_validate};

pub use cli::run;
