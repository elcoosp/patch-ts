// Host-only modules are gated out of WASM builds so `crates/patch-ts-wasm`
// can compile the core patching engine for wasm32-unknown-unknown
// (docs/patch-ts-v1.10.0.md §3.5): terminal UI, filesystem watchers, network
// transports and the WASM plugin runtime itself have no meaning in a browser
// sandbox.
pub mod adaptive;
pub mod api;
pub mod attest;
pub mod audit;
pub mod cli;
pub mod comment_preserve;
pub mod compile;
pub mod config;
pub mod context;
pub mod coverage;
pub mod crossfile;
pub mod curiosity;
pub mod dashboard;
pub mod diff_view;
pub mod evolve;
pub mod extract;
pub mod file;
pub mod fix;
pub mod gate;
pub mod highlight;
pub mod history;
pub mod history_adaptive;
pub mod invariant;
pub mod knowledge;
#[cfg(not(target_arch = "wasm32"))]
pub mod lsp;
pub mod lsp_client;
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
pub mod review;
pub mod sanitize;
pub mod scitt;
pub mod score;
pub mod scorecard;
pub mod security;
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
    ast, diagnostics, fs, indent, marker, matching, matching_flex, num, repair, semdiff,
};
#[cfg(not(target_arch = "wasm32"))]
pub use patch_ts_core::{plugin, plugin_bindings};

pub use cli::run;
pub mod verify;
