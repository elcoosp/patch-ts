//! MCP surface of patch-ts (docs/patch-ts-v1.17.0.md §3.1/§3.2): the
//! JSON-RPC server (stdio + HTTP), the tool handlers, the resource
//! handlers, the policy-enforced gateway and the MCP Apps dashboard.
//!
//! Slice 4 of the v1.17.0 workspace refactor ("Move source files from
//! `src/` into their target crates", §4 Phase 1) hosts the plan-assigned
//! file set here as real code instead of the re-export shell that only
//! mirrored `patch_ts::` paths while depending on the root package. The
//! crate depends on `patch-ts-core`, `patch-ts-gate` and `patch-ts-cli`
//! (§3.2: "MCP tool handlers reuse the same argument structs"); `patch-ts`
//! re-exports it, so every existing public path (`patch_ts::mcp`,
//! `patch_ts::mcp_http`, `patch_ts::mcp_gateway`, ...) keeps resolving
//! (§2 G5).

pub mod coverage;
pub mod dashboard;
pub mod gateway;
pub mod handlers;
pub mod resources;
pub mod server;

// Slice 5 of the v1.17.0 workspace refactor (§4 Phase 1): the `patch-ts mcp`,
// `mcp-http` and `mcp-gateway` subcommand handlers are thin adapters from the
// CLI crate's argument structs (§3.2) to the server surfaces above, so they
// live in the crate that owns those servers. Native-only: they build tokio
// runtimes to drive the transports.
#[cfg(not(target_arch = "wasm32"))]
pub mod subcommand;

// §2 G5 compatibility: the historical module names keep resolving through
// the root package (`patch_ts::mcp`, `patch_ts::mcp_http`,
// `patch_ts::mcp_gateway`). The implementation lives in the §3.1 modules
// above.
pub mod mcp {
    pub use crate::handlers::*;
    pub use crate::server::run_mcp;
}
pub mod mcp_gateway {
    pub use crate::gateway::*;
}
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp_http {
    pub use crate::server::run_http_mcp;
}
