# LSP Gate — `gate --stages lsp` and the Shadow Editor

*Row: docs/patch-ts-v1.16.0.md §3.1 and §3.2 (Sprint 1 + Sprint 2).*

## What it does

`gate --stages lsp` validates a file (or a proposed patch) by talking to a
real language server over the Language Server Protocol:

1. It resolves the language server command for the file's language (see the
   table below), or uses your explicit `--lsp-command` / `--lsp-args`.
2. It spawns the server process, performs the LSP `initialize` handshake and
   sends `textDocument/didOpen` with the **baseline** (`--old`, default: the
   file on disk).
3. It collects diagnostics — pull-style via `textDocument/diagnostic`
   (LSP 3.17) first, with a `publishDiagnostics` notification fallback.
4. It pushes the **patched** content (`--new`, default: the file on disk)
   into the same server session with `textDocument/didChange` and collects
   diagnostics again. This pre/post pair is the Shadow Editor
   (docs/patch-ts-v1.16.0.md §3.2).
5. It kills the server process.

```bash
patch-ts gate --file src/main.rs --stages lsp
patch-ts gate --file src/main.rs --stages lsp \
    --old "$(cat original.rs)" --new "$(cat patched.rs)"
patch-ts gate --file src/main.rs --stages lsp \
    --lsp-command rust-analyzer --lsp-args "--log-file /tmp/ra.log"
```

## Pass/fail semantics

- The stage fails when the patched content introduces a **new error**
  (severity 1) that is absent from the baseline — matched by source range
  and message, so a diagnostic that merely moved lines does not count twice.
- A plain run without `--old`/`--new` compares the file against itself as
  the baseline, so any error the server reports for the current content
  fails the stage and is named in the output (§3.1 example:
  `❌ lsp – 3 errors, 1 warning: src/main.rs:42 type mismatch`).
- **Graceful degradation** (§6 quality gate): if the file's language has no
  configured server, or the default server binary is not on `PATH`, the
  stage skips with a passing `skipped: ...` result. An explicitly
  configured `--lsp-command` that cannot be spawned is a misconfiguration
  and fails the stage instead of silently skipping.
- The diagnostics wait is bounded by `--compile-timeout` (default 30s).

## Supported languages

| Extension | Default server | Fallback |
|-----------|----------------|----------|
| `rs` | `rust-analyzer` | `rls` |
| `ts`, `tsx` | `typescript-language-server` | `ts-ls` |
| `js`, `jsx`, `mjs`, `cjs` | `typescript-language-server` | `tsserver` |
| `py` | `pyright-langserver` | `pylsp` |
| `go` | `gopls` | – |

`--lsp-command CMD` + `--lsp-args "arg1 arg2"` override the table for any
language. The override takes the file's language id (`rust`,
`typescript`, `javascript`, `python`, `go`) for `textDocument/didOpen`.
`--lsp-args` is split on whitespace, so individual arguments cannot
contain spaces.

## Shadow Editor in `patch --validate-first`

docs/patch-ts-v1.16.0.md §3.2 integrates the same pre/post comparison into
`patch --validate-first`: before a patch is accepted, the original and the
patched content are snapshotted through the language server found on
`PATH` (default table only — `patch` has no LSP flags). If the patch
introduces any new error, the patch is rolled back and the command fails,
exactly like the compile-check rollback. Without a server on `PATH` the
shadow check is skipped and the patch proceeds.

## Testing without a real language server

`tests/lsp_gate_tests.rs` drives the real binary against
`tests/fixtures/fake_lsp_server.py`, a ~100-line stdio LSP server that
implements `initialize`, `didOpen`, `didChange` and pull diagnostics. The
tests therefore spawn, speak to and kill a real external process through
the same JSON-RPC framing rust-analyzer would use. Run them with:

```bash
cargo test --test lsp_gate_tests
```

`cargo run --example lsp_gate` shows the library-level stage result,
including the graceful skip when no server is installed.
