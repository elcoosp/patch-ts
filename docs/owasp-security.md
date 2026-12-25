# OWASP Security Gates & MCP Gateway Reference

*Row: docs/patch-ts-v1.16.0.md §3.3 and §3.4.*

patch-ts ships three OWASP-aligned gate stages backed by the curated regex
database in `src/security.rs` (`OWASP_PATTERNS`, category
`OwaspThreat`), plus an MCP safety wrapper that reuses the same stages.

## `owasp-tool-poisoning`

Scans the **new content** for hidden-instruction and tool-poisoning
markers from the OWASP Agentic Top 10 set: `ignore_above`, `noqa`,
`# pragma:`, dynamic execution via `eval(`/`exec(` and friends. Each hit
names its pattern in the stage details.

```bash
patch-ts gate --file tool.md --stages owasp-tool-poisoning
```

## `owasp-prompt-injection`

Scans the **full file** after patching (the on-disk content combined with
the proposed `--new` content) for prompt-injection vectors: comment and
string-literal keywords such as `system:`, `instructions:`, `ignore
previous`, `new instruction`, and hidden Unicode bidirectional characters
(Trojan Source attacks).

```bash
patch-ts gate --file src/agent.py --stages owasp-prompt-injection
```

## `owasp-supply-chain`

Diffs the `--old` and `--new` contents line by line through the
supply-chain pattern set (new `use`/`import` lines). When the patch adds
dependencies the stage fails for non-Rust files and asks for a manual
audit; for `.rs` files it runs `cargo audit` when that tool is available
and reports its verdict. No new imports → pass.

```bash
patch-ts gate --file Cargo.toml --stages owasp-supply-chain \
    --old "$(git show HEAD:Cargo.toml)" --new "$(cat Cargo.toml)"
```

## MCP gateway — `patch-ts mcp-gateway`

`src/mcp_gateway.rs` wraps the MCP HTTP server with a policy layer read
from a TOML file:

```bash
patch-ts mcp-gateway --port 9090 --policy policy.toml
```

```toml
[policy]
max_patch_size = 5000         # bytes
allowed_tools = ["patch", "balance", "explain", "recall"]
allowed_files = ["src/**/*.rs", "tests/**/*.rs"]
blocked_patterns = ["rm -rf", "DROP TABLE"]

[policy.owasp]
tool_poisoning_check = true
prompt_injection_check = true
supply_chain_check = false
```

Every incoming `tools/call` is validated against the policy before it is
forwarded: the tool must be in `allowed_tools`, the target file must match
`allowed_files` (glob syntax), the payload must stay under
`max_patch_size`, and no `blocked_patterns` may appear in the arguments.
When the `[policy.owasp]` toggles are on, the corresponding gate stages
run against the proposed content and a finding rejects the call with a
JSON-RPC error response.

All stages honour the shared gate plumbing (`--json`, `--markdown`,
`--no-color`) and appear in `gate` reports by their dasherised names.
