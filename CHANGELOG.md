## v1.20.0 (Unreleased)

### Added
- **Real `patch-ts-mcp` crate — workspace refactor slice 4** (docs/patch-ts-v1.17.0.md §4 Phase 1): the MCP surface now lives in `crates/patch-ts-mcp` as real code instead of the re-export shell that only mirrored `patch_ts::` paths while depending on the root package. The crate carries the plan-assigned file set (§3.1): `server.rs` (the stdio JSON-RPC loop plus the streamable HTTP transport, moved from `mcp.rs`/`mcp_http.rs`), `handlers.rs` (tool schemas, catalogue, dispatcher and one handler per tool), `resources.rs` (the `patch-ts://…` resource catalogue and renderers), `gateway.rs` (the policy gateway) plus the MCP Apps support modules `dashboard.rs` (with its `assets/dashboard.html`) and `coverage.rs`. It depends on `patch-ts-core`, `patch-ts-gate` and `patch-ts-cli` (§3.2: MCP tool handlers reuse the same argument structs and the `apply_patch_to_file`/`apply_balance_to_file` entry points); `patch-ts` re-exports it, so every existing public path (`patch_ts::mcp`, `patch_ts::mcp_http`, `patch_ts::mcp_gateway`, `patch_ts::dashboard`, `patch_ts::coverage`) keeps resolving (§2 G5). The closure the MCP handlers need moved with the slice: the patch engine (`patch/`, `patchex.rs`), the recall engine and its session store (`recall.rs`, `session.rs`), the knowledge graph (`knowledge.rs`), patch history (`history.rs`), the symbol index (`symbols.rs`), comment re-attachment (`comment_preserve.rs`), the atomic file manager (`file.rs`), the LLM-output sanitizer (`sanitize.rs`) and SCITT provenance records (`provenance.rs`) into `patch-ts-core` (§3.1 assigns provenance there); the post-patch verification pipeline (`verify.rs`) into `patch-ts-gate`; the patch/balance handlers with their heredoc and SEARCH/REPLACE parsers (`cli/patch.rs`, `cli/balance.rs`, `cli/heritage.rs`, `cli/heredoc.rs`), the interactive TUI (`tui.rs`) and the remote diff fetchers (`remote.rs`) into `patch-ts-cli`. The §3.2 `patch-ts-cli → patch-ts-mcp` edge is realized the other way round (MCP depends on CLI, the root dispatch calls the MCP crate): the risk table's circular-dependency mitigation (§6) makes the shared argument types live with the CLI crate, and the root binary's `cli::run` dispatch stays the composition root. The `patch`/`balance` MCP tools are gated native-only like the CLI handlers they call, so `cargo check -p patch-ts-wasm --target wasm32-wasip1` (CI wasm job, §3.5) can compile the workspace again. Two protocol/robustness fixes land with the move: `tools/call` responses now echo the request id (the per-tool handlers used to answer `"id":null`, so JSON-RPC clients could not correlate responses), and the lsp gate stage degrades to a passing skip when the resolved language server dies during the `initialize` handshake — the rustup proxy shim for a component that is not installed behaves exactly like that and used to fail every `--validate-first` patch on the machine (§6 graceful degradation, same contract as a server missing from PATH). `tests/workspace_mcp_tests.rs` pins the crate boundary (tool catalogue + a real patch tool call + knowledge resource + gateway allow-list called directly through `patch_ts_mcp`, plus the `patch-ts mcp` stdio handshake end-to-end through the real binary), `cargo run --example mcp_crate` demonstrates the crate path, `benches/mcp_benchmark.rs` measures tool-catalogue and dispatch cost. The stale `patch-ts-types` re-export shell (no consumers; the shared argument types live in `patch-ts-cli` per §3.1) is retired. Remaining v1.17.0 slices: remaining handler groups (patch/balance/entity, recall/context/index, tui/lsp/watch + dispatch), module decomposition, `LspClient`/`HistoryStore` traits.
- **Real `patch-ts-cli` crate — workspace refactor slice 3** (docs/patch-ts-v1.17.0.md §4 Phase 1): the shared clap argument types and the visual diff presentation now live in `crates/patch-ts-cli` as real code instead of the re-export shell that only mirrored `patch_ts::` paths while depending on the root package. The crate depends only on `patch-ts-core` and `patch-ts-gate` (§3.2) and carries the plan-assigned file set: `cli/types.rs` (all argument structs, §3.1) plus the first handler group whose dependency surface is closed over the core and gate crates — `heal`, `semdiff`, `explain`, `gate`, `score`, `review` and `impact` (§3.1 command handlers) — and the presentation modules `highlight.rs`, `word_diff.rs`, `diff_view.rs`, `render_md.rs` and `scorecard.rs`. `patch-ts` depends on the crate and re-exports the moved modules, so every existing public path (`patch_ts::cli::types`, `patch_ts::diff_view`, `patch_ts::scorecard`, `patch_ts::render_md`, ...) keeps resolving (§2 G5); the root package's `cli::run` dispatch calls the crate handlers through those re-exports, and `patch_ts::diff_view`/`patch_ts::word_diff` stay available to `tui.rs` and `cli/patch.rs`. `syntect`/`termimad`/`similar`/`unicode-segmentation` leave the root manifest (their only users moved); `termimad` follows `render_md` behind the same `cfg(not(target_arch = "wasm32"))` gate and its only call site (`render_md::print_md`) now prints plainly on wasm32, where there is no terminal, so the crate's wasm32 contract (docs/patch-ts-v1.10.0.md §3.5) holds by construction; ungated `syntect` (pure-Rust fancy-regex backend) keeps the diff view available to browser builds. `tests/workspace_cli_tests.rs` pins the crate boundary (argument parsing + visual presentation + gate-report rendering called directly through `patch_ts_cli` + `patch-ts heal --json` / `score --json` / `review --markdown` end-to-end through the real binary), `cargo run --example cli_crate` demonstrates the crate path, `benches/cli_benchmark.rs` measures diff-view and highlighting cost. Remaining v1.17.0 slices: mcp crate, remaining handler groups (patch/balance/entity, recall/context/index, tui/lsp/watch + dispatch), module decomposition, `LspClient`/`HistoryStore` traits.
- **Real `patch-ts-gate` crate — workspace refactor slice 2** (docs/patch-ts-v1.17.0.md §4 Phase 1): the validation pipeline now lives in `crates/patch-ts-gate` as real code instead of the re-export shell that only mirrored `patch_ts::` paths while depending on the root package. The crate depends only on `patch-ts-core` (§3.2) and carries the plan-assigned file set: the gate stage registry and runners (`gate.rs`, §3.1), `score.rs`, `review.rs`, `evolve.rs` and `security.rs`, plus the stage engines the runners drive — `compile.rs` (compile stage), `audit.rs` (vuln-check stage) and `lsp_client.rs` (lsp stage); `crossfile.rs` (call graph & impact analysis, §3.1) moves into `patch-ts-core`, which the gate crate consumes through `pub use patch_ts_core::{ast, crossfile, num, semdiff}`. `patch-ts` depends on the crate and re-exports the moved modules, so every existing public path (`patch_ts::gate`, `patch_ts::score`, `patch_ts::compile`, `patch_ts::crossfile`, `patch_ts::lsp_client`, ...) keeps resolving (§2 G5). New plan-assigned seam: `patch_ts_gate::gate::STAGE_REGISTRY` enumerates every stage the runner dispatches. `wasmtime`/`wit-bindgen`/`patch-ts-plugin-interface`/`wait-timeout` leave the root manifest (unused there since slice 1; `wait-timeout` follows `compile.rs` into the gate crate behind the same `cfg(not(target_arch = "wasm32"))` gate), and the pedantic `struct_excessive_bools` exemption for the `PatchArgs` clap mirror moves from an inline `#[allow]` into `[workspace.lints.clippy]` with its rationale. `tests/workspace_gate_tests.rs` pins the crate boundary (registry + runners + review called directly through `patch_ts_gate` + `patch-ts gate --json` end-to-end through the real binary), `cargo run --example gate_stages` demonstrates the crate path, `benches/gate_benchmark.rs` measures stage-runner cost. Remaining v1.17.0 slices: cli/mcp crates, module decomposition, `LspClient`/`HistoryStore` traits.
- **Real `patch-ts-core` crate — workspace refactor slice 1** (docs/patch-ts-v1.17.0.md §4 Phase 1): the AST/language layer, matching strategies, delimiter repair and heal heuristics, the WASM plugin host, the `FileSystem` abstraction and the semantic-diff engine now live in `crates/patch-ts-core` as real code instead of the re-export shell that only mirrored `patch_ts::` paths. The crate no longer depends on the root package; `patch-ts` depends on it and re-exports the moved modules, so every existing public path (`patch_ts::ast`, `patch_ts::heal`, `patch_ts::repair::search::…`, `patch_ts::identifier`) keeps resolving (§2 G5). Plan-assigned seams land with the move: `patch_ts_core::repair::heal` (heal engine at `repair/heal.rs`, §3.1) and `patch_ts_core::identifiers` (renamed from `identifier`, §3.1); `patch_ts_core::fs::FileSystem` is now mockable from outside the monolith. `wasmtime`/`wit-bindgen`/`patch-ts-plugin-interface` move into the crate behind the same `cfg(not(target_arch = "wasm32"))` gate, keeping the wasm32 CI contract intact. `tests/workspace_core_tests.rs` pins the crate boundary (core API called directly + `patch-ts heal --json` end-to-end through the real binary), `cargo run --example core_repair` demonstrates the crate path, `benches/core_benchmark.rs` measures heal and matching cost. Remaining v1.17.0 slices: gate/cli/mcp crates, module decomposition, `LspClient`/`HistoryStore` traits.
- **Real cross-file impact in gate and patch** (docs/patch-ts-v1.10.0.md §3.6): `gate --stages cross_file` now resolves callers through the accurate tree-sitter call graph (`crossfile::build_project_call_graph`) instead of the stub lookups that always returned empty — a symbol removed or renamed while callers remain fails the stage and names every call site at risk. New `gate --old/--new` flags feed the stage pre/post-patch content; `patch --cross-file` rename warnings come from the same real graph. The dead stubs `build_project_index`/`find_callers` are removed. `benches/crossfile_benchmark.rs` measures graph build and stage cost.
- **MCP resources expansion completed** (docs/patch-ts-v1.10.0.md §3.7): the five advertised-but-unreadable resources now serve real content instead of `Unknown resource`: `patch-ts://semdiff/{file}` (semantic diff against the last recorded patch for that file), `patch-ts://coverage/{file}` (changed lines from the last patch, uncovered relative to the project's `lcov.info` when present), `patch-ts://gate/{file}` (syntax+compile gate results), `patch-ts://score/{file}` (reliability scorecard with cross-file impact from the real call graph) and `patch-ts://provenance/{file}` (per-file provenance records).
- **Interactive TUI patch review** (docs/patch-ts-v1.2.0.md BRS UC-1): `patch --tui` applies the patch to a staging copy, previews the proposed diff in the ratatui review screen (edit/comment/side-by-side already supported) and writes the real file only after you accept; rejecting leaves everything untouched. Requires an interactive terminal — non-TTY runs fail with a clear error and no file is modified. `cargo run --example tui_patch_preview` shows the headless preview path.
- **Semantic diff highlights in the TUI** (docs/patch-ts-v1.10.0.md §3.2): the diff panels highlight rows of entities that were added, removed or actually changed (signature or body); a pure formatting shift with identical entity text is never highlighted. `semdiff::compute_semantic_diff` now compares entity text instead of byte offsets, so formatting noise is ignored and same-offset body edits are reported (with a line-diff preview). `benches/tui_benchmark.rs` measures the render and highlight paths.
- **Persistent project index**: `patch-ts index` now persists the knowledge graph to `.patch-ts/index.json` and reuses it on subsequent runs, so symbol/caller queries are instant.
  - Staleness detection via file fingerprints (size + mtime); changed sources invalidate the cache automatically.
  - `--rebuild` forces a fresh scan (previously parsed but never read).
  - `index --json` output now includes a `meta` object (`cached`, `stale`, `index_path`) next to the existing `symbols`/`call_edges` fields.
  - The scan skips `target/` and `.git/` build-artifact directories and reports real line/column positions for symbols (previously placeholder values).
- **Predictive context engine**: new `patch-ts context` command emits minimal, high-value agent context for one target location.
  - Enclosing entity snippet resolved through the `Language` trait (`--line` or `--symbol` anchoring).
  - Callers of the entity resolved from the persistent project index (self-edges filtered).
  - Surrounding lines ranked by character entropy weighted by proximity to the anchor.
  - `--max-tokens` enforces a token budget with the same chars/4 heuristic as `recall`; `--json` for machine consumption.
- **WASM plugin execution**: `PluginHost::repair` now actually executes the plugin instead of returning the input unchanged (plan-v1 Chunk 3).
  - `crates/plugin-interface` (new workspace member) holds the plugin contract in WIT (`wit/repair.wit`) plus host-side wasmtime component bindings, a sandboxed `WasiCtx` store (`PluginState`: no args/env/preopens, closed stdin, null stdio, denied sockets) and the plugin linker serving the preview2 imports that Rust guests bring along.
  - `src/plugin.rs` instantiates the component and calls the `patch-ts:plugin/repair` export with the delimiter errors found in the source; a trap or invalid component is reported, never silently ignored.
  - `tests/fixtures/sample_plugin.wasm` is a real component again: rebuilt from `examples/sample_plugin` (bumped to `wit-bindgen` 0.63, `wasm32-wasip2`, which auto-componentizes); the sample crate is now buildable standalone (`[workspace]` table added).
  - `tests/plugin_tests.rs` pins real execution: the reported extra delimiter is actually removed (the old test asserted the pass-through), plus a no-errors identity case; `benches/plugin_benchmark.rs` measures component load and repair-call latency; `cargo run --example plugin_host` demonstrates the host path.
  - `docs/plugin-guide.md` extended with authoring, building (`wasm32-wasip2`), running (`balance --plugin`) and testing instructions.
- **Incremental parsing** (docs/patch-ts-v1.10.0.md §3.3): re-parses reuse the previous tree instead of parsing from scratch.
  - `Language::parse_incremental` computes the source diff as a tree-sitter `InputEdit`, applies it to a clone of the old tree and re-parses; the result is always a full, correct parse (`ParseResult::structural_signature` lets tests pin the identity).
  - The delimiter repair engine (`minimum_cost_repair`, used by `heal`/`balance`) keeps each BFS candidate's parse and re-parses children from their parent's tree; `heal`'s previously unused `incremental` flag now actually selects between incremental and full re-parsing.
  - `benches/incremental_benchmark.rs` measures incremental vs full re-parse on 400-function sources; `cargo run --example incremental_parse` demonstrates the API.
- **TOML/JSON structural patching** (docs/patch-ts-v1.10.0.md §3.4): real tree-sitter grammars (`tree-sitter-toml-ng`, `tree-sitter-json`) replace the old full-file text-replacement fallback for `.toml`/`.json`.
  - `patch --symbol <dotted.path> --old .. --new ..` resolves the path through table headers, dotted keys and inline tables/object nesting, verifies the current value and replaces the value node; string values keep their quote style.
  - Unresolvable paths list every available path; patches that would break the document are refused without writing (`--force` bypasses); line/content-based patching on config files now goes through grammar validation with rollback.
  - `tests/config_patch_tests.rs` pins the end-to-end behavior; `cargo run --example config_value_patch` shows the library path.
- **Real WASM core** (docs/patch-ts-v1.10.0.md §3.5): `apply_patch_wasm` executes the actual patching engines via `patch_ts::api` instead of returning a stub string.
  - Host-only dependencies (git2, reqwest, tower-lsp, tokio, wasmtime, hyper, notify, ratatui, crossterm, termimad, syntect, wait-timeout) are target-gated behind `cfg(not(target_arch = "wasm32"))` so the core builds for wasm32; gated subcommands report clearly on WASM builds.
  - New `api::apply_literal_patch_content` is the file-free twin of the CLI's literal patch (line-anchored replace + syntax verification).
  - CI gains a `wasm` job checking `patch-ts-wasm` for wasm32-wasip1 with wasi-sdk; the crate's contract is content-in/content-out (no filesystem).
- **MCP knowledge resource** (docs/patch-ts-v1.10.0.md §3.7): `patch-ts://knowledge/{symbol}` returns the symbol's definition, direct callers and callees from the knowledge graph.

## v1.19.0 (2026-04-27)

### Added
- **Comment-preserving patch**: `patch --preserve-comments` re-attaches all original comments to the patched output (see `docs/patch-ts-v1.19.0.md`).
  - `--preserve-orphan-comments` appends comments whose anchor entity was removed.
  - `src/comment_preserve.rs` extracts comments with entity anchors, relocates them in the patched AST and re-indents.

## v1.18.0 (2026-04-27)

### Added
- **Content‑based replacement**: Apply patches without a `--line` number; the tool locates and replaces the old content anywhere in the file.  
  - Automatic relaxation cascade: if exact match fails, the tool retries with whitespace normalization, comment stripping, and Jaccard similarity.
- **SEARCH/REPLACE blocks**: Use the `<<< SEARCH … --- …` heredoc format for reliable multi‑line patch input without line numbers.
- **Entity body replacement**: New `--entity-body` flag replaces only the body of a named function, class, or method, keeping the signature intact.
- **Hunk‑fuzzy diff application**: Unified diffs are now applied by matching context lines; hallucinated line numbers are ignored (`fix_all_hunk_headers` / `match_hunk_by_context`).
- **Byte‑span primitive**: All patching operations internally use `replace_byte_range` for robust, line‑agnostic replacements.
- **MCP node‑targeted tools**: Three new MCP tools – `replace_node`, `delete_node`, `insert_before_node` – accept tree‑sitter queries for precise AST‑level edits.
- **Enhanced recall**: `get_best_strategy` function uses historical success rates to suggest the most effective retry approach; `recall` output includes strategy history.

### Changed
- Refactored `cascade_match` and `apply_literal_patch` to accept a `content` string so matches can return byte ranges.
- Made `--line` optional in `patch` command; when omitted, content‑based or entity replacement modes are used.
- RustLanguage `find_symbol_node` and `find_all_entities` are now proper trait implementations, enabling correct `entity_body_range` resolution.
- Expanded `cli/patch.rs` with content‑based replacement branch and SEARCH/REPLACE heredoc detection.

### Fixed
- Missing `;;` closing brace in `apply_unified_diff` after hunk‑fuzzy integration.
- `heritage` module declaration and missing `entity_body` field in `PatchArgs` across multiple files.
- Compilation errors from `StreamingIterator` import in `node_patch.rs` and improper `required_unless_present_any` constraint.
- Byte‑span test ranges corrected.
- Several unused‑variable and import warnings resolved.

### Infrastructure
- Added integration tests covering content‑based patches, SEARCH/REPLACE blocks, entity body replacement, and hunk‑fuzzy diffs.
- Updated module structure: `src/patchex.rs`, `src/matching_flex.rs`, `src/cli/heritage.rs`, `src/patch/node_patch.rs`.

## v1.16.0 (2026-04-25)

### Added
- **`gate --stages lsp`** (docs/patch-ts-v1.16.0.md §3.1): the gate now actually spawns the language server for the file's language (`rust-analyzer`, `typescript-language-server`, `pyright-langserver`, `gopls`, with the spec's fallbacks), performs the LSP `initialize` handshake, sends `textDocument/didOpen` and collects diagnostics (LSP 3.17 pull request with `publishDiagnostics` fallback). The previously dead `--lsp-command`/`--lsp-args` flags override the per-language table; a server missing from `PATH` degrades to a passing `skipped` result, while an explicitly configured command that cannot be spawned fails the stage.
- **Shadow Editor** (docs/patch-ts-v1.16.0.md §3.2): `gate --stages lsp` compares diagnostics for `--old` vs `--new` in one server session (`textDocument/didChange`) and fails only on errors the baseline did not have; `patch --validate-first` runs the same shadow check against the real language server found on `PATH` and rolls the patch back when it would introduce new errors.
- `tests/lsp_gate_tests.rs` drives the real binary against `tests/fixtures/fake_lsp_server.py`, a real external process speaking LSP over stdio; `benches/lsp_benchmark.rs` measures server resolution and pre/post diagnostic diffing; `cargo run --example lsp_gate` demonstrates the stage through the library API.

### Documented
- `docs/lsp-gate.md` (LSP gate + Shadow Editor usage) and `docs/owasp-security.md` (OWASP stages + MCP gateway policy reference) complete the v1.16.0 documentation checklist; README gains the `gate --stages lsp` section.

## v1.13.0 (2026-04-24)

### Added
- **Recall Mode**: Token‑efficient patch retry context generator (`recall` command).
  - Structured JSON and human‑readable prompt outputs.
  - Strategy database mapping error codes to suggested retry approaches.
  - Recall history tracking (`.patch-ts/recall.jsonl`) for experiential learning.
  - MCP `recall` tool for agent workflows.
  - Token savings of ~86‑90% compared to full file re‑reads on retry.

### Changed
- Minor warning cleanups across the codebase.

### Fixed
- Compilation issues related to MCP tool handler generation.
- Unused variable warnings in recall and incremental parsing modules.

## v1.14.0 (2026-04-25)

### Added
- **WASM Build Target**: `crates/patch-ts-wasm` scaffold for compiling core patching to `wasm32-wasi`.
- **FileSystem Trait**: Abstraction over file I/O with `StdFileSystem` and `VirtualFileSystem` implementations.
- **Entropy‑based Recall**: `recall --entropy` uses Shannon entropy to select the most information‑dense context lines.
- **Predictive Pre‑fetch**: `recall --pre-fetch` automatically includes callers/callees and containing function body.
- **Minimal Recall Mode**: `recall --minimal` outputs a compact context (error, line, best strategy) for extreme token savings.
- **Session Memory**: `recall --session <ID>` tracks retry attempts and re‑ranks strategies based on past success.
- **Token Budget Mode**: `recall --max-tokens <N>` enforces a hard token limit with intelligent truncation.

### Changed
- `RecallArgs` CLI struct updated with all new flags.
- MCP `RecallParams` extended to support entropy, pre‑fetch, and budget options.
- Unit tests expanded to cover entropy selection and new recall features.

### Fixed
- Borrow‑checker issues in `find_containing_symbol_rich`.
- Duplicate field definitions in recall structs.
