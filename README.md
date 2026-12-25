# 🔧 patch‑ts

**Tree‑sitter‑backed universal patching CLI for AI agents**

![Version](https://img.shields.io/badge/version-1.19.0-blue) ![Rust](https://img.shields.io/badge/rust-2021%20edition-orange) ![License](https://img.shields.io/badge/license-MIT-green)

**patch‑ts** is a blazing‑fast, multi‑language code patching tool powered by [tree‑sitter](https://tree-sitter.github.io/tree-sitter/).  
It applies AI‑generated changes to 18+ languages (including TOML and JSON via tree‑sitter), validates syntax, runs security audits, and tracks every operation cryptographically – all from a single binary.  
Designed for LLM agents, **patch‑ts** now supports **content‑based replacement** (no line number required), **SEARCH/REPLACE blocks**, **entity body patching**, **hunk‑fuzzy diff application**, **automatic search relaxation**, **AST‑node‑targeted MCP tools**, and **enhanced recall with strategy history**.

---

## ✨ Features

- 🧠 **AI‑first design** – Built for LLM agents: smart matching, content‑based patches, structured entity actions, token‑efficient recall, MCP integration.
- 🌳 **Tree‑sitter powered** – AST‑aware patching ensures syntax correctness for Rust, TypeScript, Python, Go, Java, and more.
- 🔍 **Smart matching** – Cascade of exact, anchor, anchor‑pair, ellipsis, Jaccard similarity, and normalized Levenshtein strategies.
- 📄 **Content‑based replacement** – Patch without line numbers: provide the old block, and patch‑ts locates and replaces it.
- 🔍 **SEARCH/REPLACE blocks** – Use the `<<< SEARCH … --- …` heredoc format for multi‑line replacements (no line numbers).
- 🧬 **Entity patching** – Target functions/classes by name (`--symbol`); new `--entity-body` replaces only the body of an entity.
- 🔄 **Hunk‑fuzzy diff** – Apply unified diffs even when line numbers are wrong; matches context lines against the file content.
- ♻️ **Auto‑relaxation** – When an exact search fails, cascading fallbacks (whitespace normalization, comment stripping, Jaccard similarity) automatically retry.
- 🛠️ **Balance & heal** – Fix unbalanced delimiters; intelligent heuristic repair with history‑guided strategies.
- 🛡️ **Validation gate** – Multi‑stage pipeline: syntax → compile → cross‑file → semdiff → security audit → OWASP → adversarial → LSP.
- 📜 **SCITT provenance** – Ed25519‑signed, hash‑chained audit trail; EU Cyber Resilience Act (CRA) attestations.
- 🎨 **Syntax highlighting** – Colour‑coded output with selectable themes (dark, light, deuteranopia, highcontrast).
- 📝 **Word‑level diff** – See exactly which tokens changed; gutter indicators ( `+` / `-` / `~` ) in CLI and TUI.
- 🖥️ **Interactive TUI** – Side‑by‑side original vs patched view, syntax highlighting, comment collection.
- 📊 **Scorecards** – Multi‑dimensional reliability score with colour‑gradient bars.
- 📄 **Markdown reports** – Gate and review results as structured Markdown for PR comments.
- 🔌 **MCP server** – Full Model Context Protocol support (stdio + HTTP) with 12 tools and 13 resources.
- 🔑 **Key management** – Generate and rotate Ed25519 keys for SCITT signing.
- 🌐 **Cross‑file impact** – Accurate call‑graph analysis via tree‑sitter queries.
- 🔁 **Recall mode** – Token‑efficient retry context generation (entropy, minimal, session, token budget, strategy history).
- 🛂 **MCP Gateway** – Policy‑based tool allow‑listing for agentic security.
- ⚡ **High performance** – Parallel multi‑file processing with Rayon; repair candidates re‑parse incrementally from their parent's tree (tree‑sitter `parse(src, old_tree)` + `InputEdit`), identical results with less parsing work.
- 🔄 **Atomic writes** – Patches are applied atomically with optional `.bak` backups.

---

## 📦 Installation

### Homebrew (macOS/Linux)
```bash
brew install elcoosp/tap/patch-ts
```

### Scoop (Windows)
```powershell
scoop bucket add elcoosp https://github.com/elcoosp/scoop-patch-ts
scoop install patch-ts
```

### Cargo (any platform)
```bash
cargo install patch-ts
```

### Pre‑built binaries
Grab the latest from [GitHub Releases](https://github.com/elcoosp/patch-ts/releases).

---

## 🚀 Quick Start

```bash
# Replace a line with fuzzy matching
patch-ts patch --file src/main.rs --line 10 --old "let port = 3000;" --new "let port = 8080;"

# Content‑based replacement (no line number required)
patch-ts patch --file src/main.rs --old "fn old() { do_thing(); }" --new "fn old() { do_other(); }"

# Interactive TUI review: patch a staging copy, preview the diff (semantic
# changes highlighted) and write back only after you accept
patch-ts patch --file src/main.rs --old "fn old() { do_thing(); }" --new "fn old() { do_other(); }" --tui

# SEARCH/REPLACE block via heredoc
patch-ts patch --file src/main.rs --line 1 << 'EOF'
<<< SEARCH
fn old() {
    do_thing();
}
---
fn old() {
    do_other();
}
EOF

# Replace only the body of a function (entity)
patch-ts patch --file src/main.rs --symbol main --new "    let x = 42;\n    println!(\"{}\", x);\n" --entity-body

# Apply a unified diff (hunk‑fuzzy – line numbers are ignored)
pbpaste | patch-ts patch --file src/lib.rs --diff

# Balance unbalanced delimiters
patch-ts balance --file src/broken.rs --apply

# Explain a syntax error
patch-ts explain --file src/main.rs --line 42

# Run a multi‑stage validation gate
patch-ts gate --file src/main.rs --stages syntax,compile,lsp --json
```

---

## 🌍 Supported Languages

| Language | Extensions |
|----------|------------|
| Rust | `.rs` |
| TypeScript | `.ts`, `.tsx`, `.mts`, `.cts` |
| JavaScript | `.js`, `.jsx`, `.mjs`, `.cjs` |
| Python | `.py`, `.pyi` |
| Go | `.go` |
| Ruby | `.rb` |
| PHP | `.php` |
| HTML | `.html`, `.htm` |
| XML | `.xml` |
| C | `.c`, `.h` |
| C++ | `.cpp`, `.cc`, `.cxx`, `.hpp` |
| Java | `.java` |
| C# | `.cs` |
| Swift | `.swift` |
| Scala | `.scala` |
| Zig | `.zig` |
| TOML | `.toml`, `.tml` |
| JSON | `.json` |

Language detection is automatic based on file extension.  
For TOML/JSON, `patch --symbol <dotted.path> --old .. --new ..` replaces the addressed value node structurally (tree‑sitter node selection, not text search); the patched document must still parse or the patch is refused.

---

## 🦀 Library Usage (in‑memory API)

`patch-ts` is not only a CLI: the `patch_ts::api` module exposes the core
engines over plain strings so embedders (editors, bots, AI agents) never need
to round‑trip content through temporary files.

```rust
use patch_ts::api;
use patch_ts::ast::PythonLanguage;

// Unique, ambiguity‑refusing search/replace.
let patched = api::apply_search_replace("let a = 1;\n", "let a = 1;", "let a = 42;")?;

// Repair unbalanced delimiters in memory (same engine as `balance`).
let mut lang = PythonLanguage::new();
let fixed = api::balance_content("x = (1 + 2\n", &mut lang, 3)?;
assert_eq!(fixed.repaired, "x = (1 + 2)\n");

// Validate without repairing.
let report = api::validate_content("def f(:\n", &mut lang);
assert!(!report.valid);

// Build a language backend from a bare extension.
let mut lang = api::language_from_extension("rs")?;
```

---

## 📖 Commands

### `patch`

Apply a source change using various strategies.  
**New in v1.18:** Content‑based replacement, SEARCH/REPLACE blocks, entity body replacement, hunk‑fuzzy diff, auto‑relaxation.  
**New in v1.15 hardening:** `--validate-first` stages the patch on a copy, parses the proposed content with tree‑sitter and refuses syntax‑breaking patches *before* the real file is touched (exit code 3, file unchanged, recall context printed):
```bash
patch-ts patch --file <FILE> --line <N> --old "<EXPECTED>" --new "<REPLACEMENT>" --validate-first
```

#### Traditional line‑based patch
```bash
patch-ts patch --file <FILE> --line <N> --old "<EXPECTED>" --new "<REPLACEMENT>"
```

#### Content‑based replacement (no `--line` required)
```bash
patch-ts patch --file <FILE> --old "<SEARCH_BLOCK>" --new "<REPLACEMENT>"
# The tool searches for SEARCH_BLOCK as a substring anywhere in the file.
# If not found, it automatically tries relaxed matching (whitespace, comments, Jaccard).
```

#### SEARCH/REPLACE block (via stdin or heredoc)
```bash
patch-ts patch --file <FILE> --line <N> << 'EOF'
<<< SEARCH
<original code block>
---
<replacement code block>
EOF
# Note: --line is still required for the heredoc path (for compatibility);
# the actual line number is ignored when using SEARCH/REPLACE format.
```

#### Entity (symbol) patching
```bash
patch-ts patch --file <FILE> --symbol <NAME> --new "<ENTITY_BODY>"
# Replaces the entire entity (function, class, etc.) with the new text.
```

#### Entity body‑only replacement (new in v1.18)
```bash
patch-ts patch --file <FILE> --symbol <NAME> --new "<BODY>" --entity-body
# Replaces only the body of the entity, keeping its signature and outer braces intact.
```

#### Unified diff with hunk‑fuzzy matching
```bash
patch-ts patch --file <FILE> --diff < diff.patch
# Line numbers in the diff are ignored; context lines are used to locate the change.
```

#### Other patch actions
```bash
patch-ts patch --file <FILE> --delete <LINE> --expect "<EXACT_LINE>"
patch-ts patch --file <FILE> --after <LINE> --content "<MULTI_LINE_STRING>"
patch-ts patch --files "src/**/*.rs" --marker "PATCH‑ME" --new "<NEW_LINE>"
```

#### Key patch options
| Flag | Description |
|------|-------------|
| `--file <FILE>` | File to patch |
| `--files <GLOB>` | Multi‑file patching |
| `--line <N>` | Line number (optional; not needed for content‑based patches) |
| `--old <TEXT>` | Expected old content |
| `--new <TEXT>` | Replacement content |
| `--symbol <NAME>` | Replace entity by name |
| `--entity-body` | Replace only the body of an entity (requires `--symbol`) |
| `--marker <TEXT>` | Replace line containing a unique comment marker |
| `--diff` | Apply unified diff from stdin |
| `--fuzz <N>` | Search radius (default 5) |
| `--confidence <F>` | Match confidence threshold (default 0.9) |
| `--fix-indent` | Auto‑apply original indentation style |
| `--cross-file` | Check for callers after rename |
| `--dry-run` | Print patched result without writing |
| `--force` | Skip AST validation |
| `--no-backup` | Skip `.bak` creation |
| `--json` | Machine‑readable output |
| `--validate-first` | Reject patch if it introduces syntax errors |
| `--fix-headers` | Automatically correct hunk headers in unified diffs |
| `--no-compile-check` | Skip compilation check after patching |
| `--compile-timeout <SECS>` | Timeout for compilation check (default 30) |
| `--agent <NAME>`, `--model <NAME>` | Record provenance |
| `--no-provenance` | Skip provenance recording |
| `--no-sanitize` | Skip sanitization of input (e.g., LLM fences) |
| `--no-ellipsis` | Disable ellipsis pattern matching |
| `--uniqueness-weight <F>` | Uniqueness weight for matching (default 0.2) |
| `--strict-whitespace` | Do not normalize whitespace in diffs |
| `--serial` | Process multi‑file patches sequentially |

---

#### `gate --stages adversarial` (v1.15)
```bash
patch-ts gate --file <FILE> --stages adversarial [--adversarial-iterations <N>]
```
Stress‑tests the patched content before it reaches the test suite: the content must parse cleanly, and deterministic syntax‑fuzz corruptions (extra delimiter, deleted delimiter, unterminated string) must all be caught by the tree‑sitter validator. Default 5 iterations (`--adversarial-iterations 2`).

#### `gate --stages lsp` + Shadow Editor (v1.16)
```bash
patch-ts gate --file <FILE> --stages lsp [--lsp-command <CMD>] [--lsp-args <ARGS>]
```
Spawns the real language server for the file's language (`rust‑analyzer`, `typescript‑language-server`, `pyright‑langserver`, `gopls` — `--lsp-command`/`--lsp‑args` override), collects its diagnostics via LSP pull/publish and reports them as a `StageResult`. With `--old`/`--new` the stage runs the **Shadow Editor** (§3.2): it fails only when the patched content introduces errors the baseline did not have, so "fix one thing, break another" patches are caught. Missing servers degrade to a passing `skipped` result; see `docs/lsp-gate.md`. The same shadow check guards `patch --validate-first`.

### Other commands

(`balance`, `heal`, `explain`, `fix`, `git`, `semdiff`, `provenance`, `gate`, `score`, `index`, `context`, `evolve`, `review`, `attest`, `verify`, `impact`, `entity`, `key`, `recall`, `watch`, `mcp`, `mcp‑http`, `mcp‑gateway`) – updated with new flags and capabilities as described in the original README, plus:

#### `index` (persistent project index)
```bash
patch-ts index --callers main          # instant: served from .patch-ts/index.json when fresh
patch-ts index --rebuild               # force a fresh scan
patch-ts index --json                  # includes meta: {cached, stale, index_path}
```

#### `context` (v1.20 – predictive context engine)
Minimal, high‑value agent context for one target location:
```bash
patch-ts context --file src/main.rs --line 42 --max-tokens 300 --json
patch-ts context --file src/main.rs --symbol handle_request
# Bundle: enclosing entity snippet, callers (from the persistent index),
# entropy‑ranked surrounding lines, token estimate.
```

#### `recall` (v1.18 enhancements)
- **Strategy history**: `patch‑ts recall` now suggests the strategy (e.g., "increase_fuzz", "use_symbol") with the highest historical success rate for the given error code.
- Additional options: `--error-message`, `--entropy`, `--entropy-threshold`, `--pre-fetch`, `--minimal`, `--session`, `--max-tokens`.

#### `patch` (v1.20 – TOML/JSON structural patching)
```bash
patch-ts patch --file Cargo.toml --symbol package.version --old "1.19.0" --new "2.0.0"
patch-ts patch --file package.json --symbol dependencies.react --old "18.2.0" --new "19.0.0"
```
`--old` verifies the current value (string values compare unquoted); string replacements keep the node's quote style unless the caller passes a quoted literal. An unresolvable path lists every available path; a patch that would break the document is refused (`--force` bypasses).

#### MCP tools (new in v1.18)
Three new tools for AST‑node‑targeted edits:
- **`replace_node`** – replace an AST node matching a tree‑sitter query
- **`delete_node`** – delete an AST node matching a tree‑sitter query
- **`insert_before_node`** – insert text before an AST node matching a query

Example usage via MCP:
```json
{
  "method": "tools/call",
  "params": {
    "name": "replace_node",
    "arguments": {
      "file": "src/main.rs",
      "query": "(function_item name: (identifier) @name (#eq? @name \"old\"))",
      "new": "fn new() { /* ... */ }"
    }
  }
}
```

---

## 🔌 MCP Integration (updated)

**Tools (12):**  
`patch`, `balance`, `explain`, `impact`, `semdiff`, `entity_list`, `entity_replace`, `gate`, `recall`,  
**`replace_node`**, **`delete_node`**, **`insert_before_node`**

**Resources (13):** `patch-ts://knowledge/{symbol}` now returns a symbol's definition, direct callers and callees from the knowledge graph.

---

## 🎨 Visual Features

Human‑readable visual output for agents and developers (docs/patch-ts-v1.11.0.md):

- **Gutter diff view** – `patch` and `review` print the old→new transition with a `+` / `-` / `~` / space gutter column like GitHub PR diffs.
- **Word‑level highlights** – inside modified lines only the changed tokens are marked (green added, red removed); disable with `--no-word-diff`.
- **Syntax colours** – code lines are highlighted with `syntect`; pick a theme with `--theme dark|light|deuteranopia|highcontrast` (default `dark`).
- **Colour toggles** – `--no-color` on `patch`, `review`, `explain`, `gate`, `score`, `impact`, plus the standard `NO_COLOR` and `CLICOLOR=0` environment variables.
- **Markdown reports** – `gate --markdown`, `review --markdown` and `score --markdown` emit PR‑ready Markdown documents.
- **TUI side‑by‑side** – `patch --tui` review mode offers an aligned side‑by‑side view (`s` key) with line numbers, word‑level highlights and synchronised scrolling (`↑`/`↓`).

---

## 🔐 SCITT & Supply Chain (unchanged)

---

## 🧪 Testing & CI (unchanged)

---

## 🚧 Upcoming (post‑v1.18)

- ✅ **Persistent project index** for instant symbol queries (`patch-ts index` persists to `.patch-ts/index.json`, shipped v1.20.0).
- ✅ **Predictive context engine** – `patch-ts context` for minimal, high‑value agent context (shipped v1.20.0).
- ✅ **Real WASM core** – `apply_patch_wasm` executes the actual patching engines via `patch_ts::api`; the core compiles for wasm32 (shipped v1.20.0). Remaining: npm packaging.
- **LSP client improvements** – support for more language servers.
- **More language‑specific entity body ranges** (currently Rust‑focused).
- **Query‑based entity patching in CLI** (currently MCP‑only).

---

## 🤝 Contributing

We welcome contributions! See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.  
Open an issue to discuss new features or report bugs.

---

## 📄 License

MIT © [elcoosp](https://github.com/elcoosp)

---

*Built with Rust, tree‑sitter, and a lot of ☕*
