//! Validation pipeline of patch-ts (docs/patch-ts-v1.17.0.md §3.1/§3.2): the
//! gate stage registry and runners, the reliability score, the multi-agent
//! review and evolutionary repair layers, the patch vulnerability audit and
//! the OWASP pattern scanner, plus the stage engines they drive (compile
//! check, LSP client).
//!
//! Slice 2 of the v1.17.0 workspace refactor moved these modules out of the
//! root package ("Move source files from `src/` into their target crates",
//! §4 Phase 1); `patch-ts` re-exports them so every existing public path
//! (`patch_ts::gate`, `patch_ts::score`, ...) keeps resolving (§2 G5). The
//! crate depends only on `patch-ts-core` (§3.2) and builds for `wasm32`: the
//! compile stage's process timeout stays behind
//! `cfg(not(target_arch = "wasm32"))`, same gate the root package used.

pub use patch_ts_core::{ast, crossfile, num, semdiff};

pub mod audit;
pub mod compile;
pub mod evolve;
pub mod gate;
// Slice 5 of the v1.17.0 workspace refactor (§4 Phase 1): the invariant
// checker, the spec-vs-code validator and the sequential pipeline runner are
// validation-pipeline machinery, so they join the gate crate.
pub mod invariant;
pub mod lsp_client;
pub mod pipeline;
pub mod review;
pub mod score;
pub mod security;
pub mod spec_validate;
pub mod verify;
