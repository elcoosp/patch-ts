//! Command handlers hosted by the CLI crate (docs/patch-ts-v1.17.0.md
//! §3.1): the shared clap argument types plus the handlers whose dependency
//! surface is closed over `patch-ts-core` and `patch-ts-gate` (§3.2).
//!
//! The root package's `cli::run` dispatch re-exports these modules, so the
//! `patch-ts` binary executes them unchanged (§2 G5).

//! Command handlers hosted by the CLI crate (docs/patch-ts-v1.17.0.md
//! §3.1): the shared clap argument types plus the handlers whose dependency
//! surface is closed over `patch-ts-core` and `patch-ts-gate` (§3.2).
//!
//! Slice 5 of the workspace refactor (§4 Phase 1) completes the handler
//! groups: every remaining subcommand handler now lives here. The root
//! package's `cli::run` dispatch re-exports these modules, so the `patch-ts`
//! binary executes them unchanged (§2 G5). Host-only handlers (process
//! spawning, network transports, filesystem watchers) stay gated out of WASM
//! builds (docs/patch-ts-v1.10.0.md §3.5).

pub mod adapt;
pub mod attest;
pub mod balance;
pub mod context;
pub mod entity;
pub mod evolve;
pub mod explain;
pub mod fix;
pub mod gate;
pub mod generate_tests;
#[cfg(not(target_arch = "wasm32"))]
pub mod git;
pub mod heal;
pub mod heredoc;
pub mod heritage;
pub mod impact;
pub mod index;
pub mod key;
#[cfg(not(target_arch = "wasm32"))]
pub mod lsp;
#[cfg(not(target_arch = "wasm32"))]
pub mod patch;
pub mod provenance;
pub mod recall;
pub mod review;
pub mod score;
pub mod semdiff;
pub mod trace_verify;
pub mod types;
pub mod undo;
pub mod verify;
#[cfg(not(target_arch = "wasm32"))]
pub mod watch;
