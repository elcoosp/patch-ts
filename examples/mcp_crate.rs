//! The MCP surface through the real `patch-ts-mcp` crate
//! (docs/patch-ts-v1.17.0.md workspace slice 4): the tool catalogue, a real
//! tool call that patches a file on disk, a resource read and a policy
//! gateway check are exercised directly through `patch_ts_mcp::` — no
//! re-export detour through the root package.
//!
//! Run with `cargo run --example mcp_crate`.

use patch_ts_mcp::gateway::{load_policy, validate_tool_call};
use patch_ts_mcp::handlers::{dispatch_tool, tool_definitions};
use patch_ts_mcp::resources::read_resource;

fn main() -> anyhow::Result<()> {
    // §3.1: `handlers.rs` owns the tool catalogue. `run_mcp` answers
    // `tools/list` with exactly this array.
    let tools = tool_definitions();
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    println!("advertised tools ({}): {names:?}", tools.len());

    // §3.1 + §3.2: the `patch` tool routes through `patch_ts_cli`'s
    // `apply_patch_to_file` and the core patching engine — the same code
    // path the `patch-ts patch` subcommand runs.
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("sample.rs");
    std::fs::write(&file, "fn main() {\n    old_line();\n}\n")?;
    let response = dispatch_tool(
        "patch",
        &serde_json::json!({
            "file": file.to_str().unwrap(),
            "line": 2,
            "old": "old_line();",
            "new": "new_line();"
        }),
        &serde_json::json!(1),
    );
    let patched = std::fs::read_to_string(&file)?;
    println!(
        "patch tool: isError={} -> file now contains new_line(): {}",
        response["result"]["isError"].as_bool().unwrap_or(false),
        patched.contains("new_line();")
    );

    // §3.1: `resources.rs` serves the `patch-ts://…` resources; the
    // knowledge entry resolves through the core knowledge graph.
    let value = read_resource("patch-ts://knowledge/heal_file", &serde_json::json!(1));
    let text = value["result"]["contents"][0]["text"]
        .as_str()
        .unwrap_or("{}");
    let parsed: serde_json::Value = serde_json::from_str(text).unwrap_or(serde_json::json!({}));
    println!(
        "knowledge resource: symbol={} definition.file={}",
        parsed["symbol"],
        parsed["definition"]["file"].as_str().unwrap_or("?")
    );

    // §3.1: `gateway.rs` enforces the policy before a tool call would be
    // dispatched by the HTTP gateway.
    let policy_path = dir.path().join("policy.toml");
    std::fs::write(
        &policy_path,
        "[policy]\nallowed_tools = [\"patch\"]\nmax_patch_size = 1000\n",
    )?;
    let policy = load_policy(&policy_path)?;
    let patch_verdict = validate_tool_call("patch", None, 10, &policy)?;
    let balance_verdict = validate_tool_call("balance", None, 10, &policy)?;
    println!(
        "gateway: patch allowed={} balance denied={}",
        patch_verdict.is_none(),
        balance_verdict.is_some()
    );

    Ok(())
}
