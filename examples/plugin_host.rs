//! Host-side demo for the WASM plugin system: load the sample plugin
//! component, execute its `repair` export and print the result.
//!
//! Run with `cargo run --example plugin_host`.

use patch_ts::ast::{DelimiterError, Span};
use patch_ts::plugin::PluginHost;
use std::path::Path;

fn main() -> anyhow::Result<()> {
    let host = PluginHost::load(Path::new("tests/fixtures/sample_plugin.wasm"))
        .expect("sample plugin fixture must exist under tests/fixtures");

    // One extra `}` at bytes 12..13 of the source line.
    let errors = vec![DelimiterError::Extra {
        span: Span {
            start_byte: 12,
            end_byte: 13,
            start_line: 1,
            start_column: 13,
            end_line: 1,
            end_column: 14,
        },
        delimiter: '}',
    }];
    let source = "fn foo() {} }\n";

    let repaired = host.repair(&errors, source)?;
    println!("source:  {source:?}");
    println!("repaired: {repaired:?}");
    Ok(())
}
