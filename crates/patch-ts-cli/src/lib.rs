//! CLI surface of patch-ts (docs/patch-ts-v1.17.0.md §3.2): the shared clap
//! argument types, the command handlers whose dependency surface is closed
//! over `patch-ts-core` and `patch-ts-gate`, and the visual diff
//! presentation layer.
//!
//! Slice 1 of the cli crate row (§4 Phase 1) hosts `cli::types` (all
//! argument structs), the `heal`, `semdiff`, `explain`, `gate`, `score`,
//! `review` and `impact` handlers plus the `highlight`, `word_diff`,
//! `diff_view`, `render_md` and `scorecard` presentation modules. Slice 4
//! moved the patch/balance handlers, the TUI and the remote fetchers. Slice 5
//! completes the handler groups: every remaining subcommand handler
//! (`adapt`, `attest`, `context`, `entity`, `evolve`, `fix`,
//! `generate_tests`, `git`, `index`, `key`, `lsp`, `provenance`, `recall`,
//! `trace_verify`, `undo`, `verify`, `watch`) plus the CLI input validators
//! and the host-only `lsp`/`watch` backends now live here; the root binary's
//! `cli::run` dispatch stays the composition root because the MCP crate
//! depends on this crate for the argument types (§3.2), so a dispatch that
//! also called the MCP subcommands would close a cycle.

pub mod cli;

pub mod diff_view;
pub mod highlight;
pub mod render_md;
pub mod scorecard;
pub mod validate;
pub mod word_diff;

// Slice 4 of the cli crate row (§4 Phase 1): the patch/balance command
// handlers with their heredoc/SEARCH-REPLACE parsers, the interactive TUI
// review screen and the remote diff fetchers. Slice 5 adds the host-only
// `lsp` editor server and `watch` file-watcher backends behind the same
// gate. Host-only modules (terminal UI, network transports, filesystem
// watchers) stay gated out of WASM builds (docs/patch-ts-v1.10.0.md §3.5).
#[cfg(not(target_arch = "wasm32"))]
pub mod lsp;
#[cfg(not(target_arch = "wasm32"))]
pub mod remote;
#[cfg(not(target_arch = "wasm32"))]
pub mod tui;
#[cfg(not(target_arch = "wasm32"))]
pub mod watch;
