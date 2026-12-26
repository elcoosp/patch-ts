// Host-only modules are gated out of WASM builds so `crates/patch-ts-wasm`
// can compile the core patching engine for wasm32-unknown-unknown
// (docs/patch-ts-v1.10.0.md §3.5): terminal UI, filesystem watchers, network
// transports and the WASM plugin runtime itself have no meaning in a browser
// sandbox.
pub mod adaptive;
pub mod api;
pub mod attest;
pub mod cli;
pub mod config;
pub mod context;
pub mod curiosity;
pub mod extract;
pub mod fix;
pub mod history_adaptive;
pub mod invariant;
#[cfg(not(target_arch = "wasm32"))]
pub mod lsp;
pub mod pipeline;
pub mod scitt;
pub mod spec_validate;
pub mod validate;
#[cfg(not(target_arch = "wasm32"))]
pub mod watch;

// Slice 1 of docs/patch-ts-v1.17.0.md §4 Phase 1: the AST, matching, repair,
// plugin, filesystem and semantic-diff domain now lives in the real
// `patch-ts-core` crate. Re-exported here so every existing public path
// (`patch_ts::ast`, `patch_ts::heal`, `patch_ts::identifier`, ...) keeps
// resolving unchanged (§2 G5).
pub use patch_ts_core::identifiers as identifier;
pub use patch_ts_core::repair::heal;
pub use patch_ts_core::{
    ast, crossfile, diagnostics, fs, indent, marker, matching, matching_flex, num, repair, semdiff,
};
#[cfg(not(target_arch = "wasm32"))]
pub use patch_ts_core::{plugin, plugin_bindings};

// Slice 2 of docs/patch-ts-v1.17.0.md §4 Phase 1: the validation pipeline —
// the gate stage registry and runners, scoring, review, evolution, the patch
// audit, the OWASP scanner and the stage engines (compile check, LSP client)
// — now lives in the real `patch-ts-gate` crate, which depends only on
// `patch-ts-core` (§3.2). Re-exported for the same §2 G5 compatibility
// contract.
pub use patch_ts_gate::{audit, compile, evolve, gate, lsp_client, review, score, security};

// Slice 3 of docs/patch-ts-v1.17.0.md §4 Phase 1: the CLI surface — the
// shared clap argument types, the heal/semdiff/explain/gate/score/review/
// impact handlers and the visual diff presentation (highlight, word diff,
// gutter diff view, Markdown reports, scorecard) — now lives in the real
// `patch-ts-cli` crate, which depends only on `patch-ts-core` and
// `patch-ts-gate` (§3.2). Re-exported so every existing public path
// (`patch_ts::cli::types`, `patch_ts::diff_view`, `patch_ts::scorecard`,
// ...) keeps resolving unchanged (§2 G5).
pub use patch_ts_cli::{diff_view, highlight, render_md, scorecard, word_diff};

// Slice 4 of docs/patch-ts-v1.17.0.md §4 Phase 1: the domain modules the
// patch/recall/knowledge engines need (the patch engine itself, the recall
// engine with its session store, the knowledge graph, the patch history,
// provenance records, the symbol index, comment re-attachment, the atomic
// file manager and the LLM-output sanitizer) moved into `patch-ts-core`,
// the post-patch verification pipeline into `patch-ts-gate` and the MCP
// surface — server, handlers, resources, gateway, dashboard, coverage —
// into the real `patch-ts-mcp` crate (§3.1). Re-exported so every existing
// public path keeps resolving unchanged (§2 G5).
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

pub use cli::run;
