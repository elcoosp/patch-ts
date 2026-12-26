//! Domain core of patch-ts (docs/patch-ts-v1.17.0.md §3.1/§3.2): the AST and
//! language layer, matching strategies, delimiter repair and heal heuristics,
//! the WASM plugin host, the `FileSystem` abstraction, the call-graph/impact
//! engine and the semantic-diff engine.
//!
//! Slice 1 of the v1.17.0 workspace refactor moved these modules out of the
//! root package ("Move source files from `src/` into their target crates",
//! §4 Phase 1); `patch-ts` re-exports them so every existing public path keeps
//! resolving (§2 G5). The crate builds for `wasm32` with the plugin runtime
//! gated behind `cfg(not(target_arch = "wasm32"))`; `plugin_bindings` is the
//! guest-side WIT bindings mirror for plugin authors (plan-v1 Chunk 3).

#[cfg(not(target_arch = "wasm32"))]
pub mod plugin;
#[cfg(not(target_arch = "wasm32"))]
pub mod plugin_bindings;

pub mod ast;
pub mod comment_preserve;
pub mod crossfile;
pub mod diagnostics;
pub mod file;
pub mod fs;
pub mod history;
pub mod identifiers;
pub mod indent;
pub mod knowledge;
pub mod marker;
pub mod matching;
pub mod matching_flex;
pub mod num;
pub mod patch;
pub mod patchex;
pub mod provenance;
pub mod recall;
pub mod repair;
pub mod sanitize;
pub mod semdiff;
pub mod session;
pub mod symbols;
