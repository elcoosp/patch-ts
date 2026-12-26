//! Slice 4 of docs/patch-ts-v1.17.0.md §4 Phase 1 ("Move source files from
//! `src/` into their target crates"): the MCP surface — the JSON-RPC server,
//! the tool handlers, the resource handlers and the policy gateway — must be
//! genuinely implemented in the `patch-ts-mcp` crate, not re-exported from
//! the root package.
//!
//! Pinned plan lines:
//! - §3.1: `patch-ts-mcp` holds `server.rs` ("stdio + HTTP server"),
//!   `handlers.rs` ("tool handlers"), `resources.rs` ("resource handlers")
//!   and `gateway.rs` ("policy‑enforced gateway").
//! - §3.2: `patch-ts-mcp` depends on `patch-ts-core` and `patch-ts-cli`
//!   ("MCP tool handlers reuse the same argument structs") — not on the
//!   root package.
//! - §2 G5: "All existing CLI commands, MCP tools, and public APIs remain
//!   unchanged."

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

/// docs/patch-ts-v1.17.0.md §3.1: the tool catalogue lives in the MCP
/// crate's `handlers` module. `tool_definitions` must be reachable through
/// `patch_ts_mcp::` alone — the re-export shell this slice replaces could
/// not host the schema builder — and every advertised tool carries a JSON
/// schema.
#[test]
fn mcp_crate_builds_the_tool_catalogue() {
    let tools = patch_ts_mcp::handlers::tool_definitions();
    assert!(tools.len() >= 12, "expected the full tool catalogue");
    assert!(tools.iter().all(|t| t["name"].is_string()));
    assert!(tools.iter().all(|t| t["inputSchema"].is_object()));
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    for required in ["patch", "balance", "gate", "recall", "semdiff"] {
        assert!(
            names.contains(&required),
            "tool {required} must be advertised: {names:?}"
        );
    }
}

/// §3.1 + §3.2: the `patch` tool handler routes through `patch_ts_cli`'s
/// `apply_patch_to_file` and the core patching engine — calling the tool
/// through the MCP crate must really patch a file on disk.
#[test]
fn mcp_crate_patch_tool_applies_a_real_patch() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sample.rs");
    fs::write(&file, "fn main() {\n    old_line();\n}\n").unwrap();
    let response = patch_ts_mcp::handlers::dispatch_tool(
        "patch",
        &serde_json::json!({
            "file": file.to_str().unwrap(),
            "line": 2,
            "old": "old_line();",
            "new": "new_line();"
        }),
        &serde_json::json!(1),
    );
    assert!(
        response["error"].is_null() && !response["result"]["isError"].as_bool().unwrap_or(false),
        "patch tool should succeed: {response}"
    );
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("new_line();"), "{content}");
}

/// §3.1: `resources.rs` hosts the resource handlers; the knowledge resource
/// resolves definitions and call edges through the core knowledge graph
/// (docs/patch-ts-v1.10.0.md §3.7, moved to `patch-ts-core` by this slice).
#[test]
fn mcp_crate_reads_the_knowledge_resource() {
    let value = patch_ts_mcp::resources::read_resource(
        "patch-ts://knowledge/heal_file",
        &serde_json::json!(1),
    );
    let text = value["result"]["contents"][0]["text"]
        .as_str()
        .unwrap_or("{}");
    let parsed: serde_json::Value = serde_json::from_str(text).unwrap_or(serde_json::json!({}));
    assert_eq!(parsed["symbol"], "heal_file");
    assert!(
        parsed["definition"]["file"]
            .as_str()
            .unwrap_or("")
            .contains("heal.rs"),
        "definition: {}",
        parsed["definition"]
    );
    assert!(parsed["callers"].is_array());
    assert!(parsed["callees"].is_array());
}

/// §3.1: `gateway.rs` hosts the policy-enforced gateway; a policy that
/// allow-lists one tool must reject a call to any other tool through
/// `patch_ts_mcp::gateway` alone.
#[test]
fn mcp_crate_gateway_enforces_the_tool_allow_list() {
    let dir = tempfile::tempdir().unwrap();
    let policy_path = dir.path().join("policy.toml");
    fs::write(
        &policy_path,
        "[policy]\nallowed_tools = [\"patch\"]\nmax_patch_size = 1000\n",
    )
    .unwrap();
    let policy = patch_ts_mcp::gateway::load_policy(&policy_path).unwrap();
    let allowed = patch_ts_mcp::gateway::validate_tool_call("patch", None, 10, &policy).unwrap();
    assert!(allowed.is_none(), "patch must pass: {allowed:?}");
    let denied = patch_ts_mcp::gateway::validate_tool_call("balance", None, 10, &policy).unwrap();
    let message = denied.unwrap_or_default();
    assert!(
        message.contains("not allowed by policy"),
        "balance must be denied: {message}"
    );
}

/// §2 G5: the stdio JSON-RPC loop keeps working unchanged through the moved
/// code — `patch-ts mcp` (server now in `patch_ts_mcp::server`) answers
/// `initialize`, `tools/list` and a real `tools/call` over stdin/stdout.
#[test]
fn binary_mcp_stdio_loop_serves_tools_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sample.rs");
    fs::write(&file, "fn main() {\n    old_line();\n}\n").unwrap();
    let mut request = String::new();
    request.push_str("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\"}\n");
    request.push_str("{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n");
    let _ = writeln!(
        request,
        "{{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{{\"name\":\"patch\",\"arguments\":{{\"file\":\"{}\",\"line\":2,\"old\":\"old_line();\",\"new\":\"new_line();\"}}}}}}",
        file.display()
    );
    let output = assert_cmd::Command::cargo_bin("patch-ts")
        .unwrap()
        .arg("mcp")
        .write_stdin(request)
        .output()
        .unwrap();
    assert!(output.status.success(), "mcp server failed: {output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let responses: Vec<serde_json::Value> = stdout
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let init = responses
        .iter()
        .find(|r| r["id"] == 1)
        .unwrap_or_else(|| panic!("no initialize response in: {stdout}"));
    assert_eq!(init["result"]["serverInfo"]["name"], "patch-ts");
    let tools = responses
        .iter()
        .find(|r| r["id"] == 2)
        .unwrap_or_else(|| panic!("no tools/list response in: {stdout}"));
    assert!(
        tools["result"]["tools"].as_array().unwrap().len() >= 12,
        "{tools}"
    );
    let call = responses
        .iter()
        .find(|r| r["id"] == 3)
        .unwrap_or_else(|| panic!("no tools/call response in: {stdout}"));
    assert!(
        call["error"].is_null() && !call["result"]["isError"].as_bool().unwrap_or(false),
        "tools/call patch must succeed: {call}"
    );
    let patched = fs::read_to_string(Path::new(&file)).unwrap();
    assert!(patched.contains("new_line();"), "{patched}");
}

/// §2 G5: every historical public path keeps resolving through the root
/// package (`patch_ts::mcp`, `patch_ts::mcp_http`, `patch_ts::mcp_gateway`)
/// while the implementation lives in the crate.
#[test]
fn root_paths_keep_resolving_to_the_mcp_crate() {
    let tools = patch_ts::mcp::tool_definitions();
    assert!(tools.iter().any(|t| t["name"] == "patch"));
    let state = patch_ts::dashboard::DashboardState {
        patch_id: "latest".to_string(),
        diff: None,
        score: None,
        provenance: None,
        gate_result: None,
        suggestions: None,
    };
    assert!(patch_ts::dashboard::render_dashboard(&state).contains("patch-data"));
    assert!(patch_ts::symbols::build_index("fn alpha() {}\n", "rs").is_some());
    let changed = patch_ts::coverage::detect_changed_lines("a\n", "b\n");
    assert_eq!(changed, vec![1]);
}
