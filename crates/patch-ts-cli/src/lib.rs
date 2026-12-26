//! CLI surface of patch-ts (docs/patch-ts-v1.17.0.md §3.2): the shared clap
//! argument types, the command handlers whose dependency surface is closed
//! over `patch-ts-core` and `patch-ts-gate`, and the visual diff
//! presentation layer.
//!
//! Slice 1 of the cli crate row (§4 Phase 1) hosts `cli::types` (all
//! argument structs), the `heal`, `semdiff`, `explain`, `gate`, `score`,
//! `review` and `impact` handlers plus the `highlight`, `word_diff`,
//! `diff_view`, `render_md` and `scorecard` presentation modules. Later
//! slices move the remaining handlers (patch/balance/entity,
//! recall/context/index, tui, lsp, watch) and the dispatch entry point.

pub mod cli;

pub mod diff_view;
pub mod highlight;
pub mod render_md;
pub mod scorecard;
pub mod word_diff;

// Slice 4 of the cli crate row (§4 Phase 1): the patch/balance command
// handlers with their heredoc/SEARCH-REPLACE parsers, the interactive TUI
// review screen and the remote diff fetchers. Host-only modules (terminal
// UI, network transports) stay gated out of WASM builds
// (docs/patch-ts-v1.10.0.md §3.5).
#[cfg(not(target_arch = "wasm32"))]
pub mod remote;
#[cfg(not(target_arch = "wasm32"))]
pub mod tui;
