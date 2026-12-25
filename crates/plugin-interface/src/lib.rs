//! Host-side component-model bindings for `patch-ts` WASM plugins.
//!
//! The plugin contract is defined once, in WIT, at
//! [`wit/repair.wit`](wit/repair.wit) (plan-v1, Chunk 3, Task 3.1 Step 2).
//! This crate turns that world into Rust types for the *host* side:
//! [`Plugin::instantiate`] loads and instantiates a plugin component, and the
//! generated `repair` export handle lets the host call the plugin's
//! `repair(errors, source) -> string` function.
//!
//! Plugin authors use the mirror bindings in `src/plugin_bindings` (or
//! `wit-bindgen` directly with the same WIT world) to implement the guest
//! side; see `examples/sample_plugin` and `docs/plugin-guide.md`.
#![cfg(not(target_arch = "wasm32"))]

use wasmtime::component::bindgen;

bindgen!({
    world: "plugin",
    path: "wit/repair.wit",
});

/// Byte range a delimiter error applies to, as sent over the plugin boundary.
pub use self::exports::patch_ts::plugin::repair::Span;

/// Delimiter problem reported to the plugin, as sent over the plugin boundary.
pub use self::exports::patch_ts::plugin::repair::DelimiterError;

/// The instantiated plugin world (exports `patch-ts:plugin/repair`).
pub use self::Plugin as PluginWorld;

/// Store data for a plugin instantiation: WASI state plus the resource table.
pub struct PluginState {
    ctx: wasmtime_wasi::WasiCtx,
    table: wasmtime::component::ResourceTable,
}

impl wasmtime_wasi::WasiView for PluginState {
    fn ctx(&mut self) -> wasmtime_wasi::WasiCtxView<'_> {
        wasmtime_wasi::WasiCtxView {
            ctx: &mut self.ctx,
            table: &mut self.table,
        }
    }
}

/// Build the linker hosts use to instantiate plugins.
///
/// Plugins compiled from Rust `std`-using guests import WASI preview2
/// interfaces even when the world itself declares none; this linker serves
/// them so instantiation succeeds.
///
/// # Errors
///
/// Returns an error if the WASI interfaces cannot be added to the linker.
pub fn plugin_linker(
    engine: &wasmtime::Engine,
) -> anyhow::Result<wasmtime::component::Linker<PluginState>> {
    let mut linker = wasmtime::component::Linker::new(engine);
    wasmtime_wasi::p2::add_to_linker_sync(&mut linker)
        .map_err(|e| anyhow::anyhow!("failed to add WASI to plugin linker: {e}"))?;
    Ok(linker)
}

/// Store data with no ambient authority: closed stdin, null stdio, no env
/// vars, no arguments, no preopened directories, denied sockets. Plugins run
/// fully sandboxed.
#[must_use]
pub fn sandboxed_plugin_state() -> PluginState {
    PluginState {
        ctx: wasmtime_wasi::WasiCtx::builder().build(),
        table: wasmtime::component::ResourceTable::new(),
    }
}
