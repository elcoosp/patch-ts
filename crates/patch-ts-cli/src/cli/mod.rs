//! Command handlers hosted by the CLI crate (docs/patch-ts-v1.17.0.md
//! §3.1): the shared clap argument types plus the handlers whose dependency
//! surface is closed over `patch-ts-core` and `patch-ts-gate` (§3.2).
//!
//! The root package's `cli::run` dispatch re-exports these modules, so the
//! `patch-ts` binary executes them unchanged (§2 G5).

pub mod balance;
pub mod explain;
pub mod gate;
pub mod heal;
pub mod heredoc;
pub mod heritage;
pub mod impact;
#[cfg(not(target_arch = "wasm32"))]
pub mod patch;
pub mod review;
pub mod score;
pub mod semdiff;
pub mod types;
