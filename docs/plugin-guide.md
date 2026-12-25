# WASM Plugin Development Guide

`patch-ts` supports WebAssembly plugins for custom repair logic. Plugins implement the `repair` interface defined in [WIT](https://component-model.bytecodealliance.org/). The host (`src/plugin.rs`) is a [wasmtime](https://wasmtime.dev/) component-model runtime: `PluginHost::load` compiles the plugin and `PluginHost::repair` instantiates it and executes the `repair` export against the delimiter errors found in the source.

## Interface Definition

The contract lives in a single WIT file, [`crates/plugin-interface/wit/repair.wit`](../crates/plugin-interface/wit/repair.wit):

```wit
package patch-ts:plugin;

interface repair {
    record span {
        start-byte: u32,
        end-byte: u32,
    }

    variant delimiter-error {
        extra(tuple<char, span>),
        missing(tuple<char, span>),
    }

    repair: func(errors: list<delimiter-error>, source: string) -> string;
}

world plugin {
    export repair;
}
```

`extra(delimiter, span)` asks the plugin to remove the offending byte range; `missing(delimiter, span)` points at the byte offset where a delimiter should be inserted. Byte offsets are UTF-8 byte indices into `source`.

## Writing a Plugin

The reference implementation is [`examples/sample_plugin`](../examples/sample_plugin), a `cdylib` crate that generates its guest bindings with `wit-bindgen` and deletes every byte range reported as an extra delimiter:

```bash
cd examples/sample_plugin
cargo build --target wasm32-wasip1 --release
# target/wasm32-wasip1/release/sample_plugin.wasm
```

Plugins may be written in any language that can export a component-model world (`wit-bindgen` for Rust, `jco`/`componentize-js` for JavaScript, and so on); the host only requires the WIT contract above.

## Running a Plugin

```bash
# host-side demo against the shipped sample fixture
cargo run --example plugin_host

# drive repairs through the CLI; the plugin runs before the built-in repairs
patch-ts balance --file broken.rs --apply --plugin tests/fixtures/sample_plugin.wasm
```

`--plugin` accepts a path to the `.wasm` component. If the plugin call traps or the file is not a valid component, the command reports the error instead of silently ignoring the plugin.

## Testing a Plugin

`tests/plugin_tests.rs` exercises the full host path: it loads `tests/fixtures/sample_plugin.wasm` (the compiled sample plugin), asserts that reported extra delimiters are actually removed, and that a clean source passes through unchanged. `benches/plugin_benchmark.rs` measures component load and repair-call latency.

