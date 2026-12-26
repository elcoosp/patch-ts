// Host-only modules are gated out of WASM builds so `crates/patch-ts-wasm`
// can compile the core patching engine for wasm32-unknown-unknown
// (docs/patch-ts-v1.10.0.md §3.5): terminal UI, filesystem watchers, network
// transports and the WASM plugin runtime itself have no meaning in a browser
// sandbox.
pub mod adaptive;
pub mod api;
pub mod attest;
pub mod cli;
pub mod comment_preserve;
pub mod config;
pub mod context;
pub mod coverage;
pub mod curiosity;
pub mod dashboard;
pub mod diff_view;
pub mod extract;
pub mod file;
pub mod fix;
pub mod highlight;
pub mod history;
pub mod history_adaptive;
pub mod invariant;
pub mod knowledge;
#[cfg(not(target_arch = "wasm32"))]
pub mod lsp;
pub mod mcp;
pub mod mcp_gateway;
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp_http;
pub mod patch;
pub mod patchex;
pub mod pipeline;
pub mod provenance;
pub mod recall;
#[cfg(not(target_arch = "wasm32"))]
pub mod remote;
pub mod render_md;
pub mod sanitize;
pub mod scitt;
pub mod scorecard;
pub mod session;
pub mod spec_validate;
pub mod symbols;
#[cfg(not(target_arch = "wasm32"))]
pub mod tui;
pub mod validate;
#[cfg(not(target_arch = "wasm32"))]
pub mod watch;
pub mod word_diff;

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

pub use cli::run;
pub mod verify;
