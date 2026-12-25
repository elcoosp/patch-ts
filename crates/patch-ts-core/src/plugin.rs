use anyhow::{Result, anyhow};
use patch_ts_plugin_interface::{
    DelimiterError as WitDelimiterError, PluginWorld, Span as WitSpan,
};
use std::path::Path;
use wasmtime::component::Component;
use wasmtime::{Config, Engine, Store};

/// Host for a loaded WASM plugin component (plan-v1, Chunk 3).
///
/// A plugin is a component-model wasm binary exporting
/// `patch-ts:plugin/repair`; [`PluginHost::repair`] instantiates it and calls
/// that export with the delimiter errors found in the source, so third-party
/// repair logic runs ahead of the built-in repairs.
pub struct PluginHost {
    engine: Engine,
    component: Component,
}

impl PluginHost {
    /// Compile and load a plugin component from `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or is not a valid
    /// component-model wasm binary.
    pub fn load(path: &Path) -> Result<Self> {
        let mut config = Config::default();
        config.wasm_component_model(true);
        let engine = Engine::new(&config)?;
        let component = Component::from_file(&engine, path)
            .map_err(|e| anyhow!("failed to load plugin component {}: {e}", path.display()))?;
        Ok(Self { engine, component })
    }

    /// Execute the plugin's `repair` export over `source`.
    ///
    /// # Errors
    ///
    /// Returns an error if the plugin cannot be instantiated, the call traps,
    /// or the plugin violates the WIT contract.
    pub fn repair(&self, errors: &[crate::ast::DelimiterError], source: &str) -> Result<String> {
        let wit_errors: Vec<WitDelimiterError> = errors.iter().map(to_wit_error).collect();
        let mut store = Store::new(
            &self.engine,
            patch_ts_plugin_interface::sandboxed_plugin_state(),
        );
        let linker = patch_ts_plugin_interface::plugin_linker(&self.engine)
            .map_err(|e| anyhow!("failed to build plugin linker: {e}"))?;
        let world = PluginWorld::instantiate(&mut store, &self.component, &linker)
            .map_err(|e| anyhow!("failed to instantiate plugin: {e}"))?;
        let repair = world.patch_ts_plugin_repair();
        repair
            .call_repair(&mut store, &wit_errors, source)
            .map_err(|e| anyhow!("plugin repair call failed: {e}"))
    }
}

/// Convert the crate's delimiter error into the WIT shape plugins expect.
fn to_wit_error(error: &crate::ast::DelimiterError) -> WitDelimiterError {
    match error {
        crate::ast::DelimiterError::Extra { span, delimiter } => {
            WitDelimiterError::Extra((*delimiter, to_wit_span(span)))
        }
        crate::ast::DelimiterError::Missing {
            expected,
            insert_at,
            ..
        } => WitDelimiterError::Missing((*expected, to_wit_span(insert_at))),
    }
}

/// Narrow a [`crate::ast::Span`] to the byte offsets the WIT contract carries.
fn to_wit_span(span: &crate::ast::Span) -> WitSpan {
    WitSpan {
        start_byte: crate::num::to_u32(span.start_byte),
        end_byte: crate::num::to_u32(span.end_byte),
    }
}
