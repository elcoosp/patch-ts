//! MCP tool handlers (docs/patch-ts-v1.17.0.md §3.1 "handlers.rs — tool
//! handlers"): the JSON-schema parameter structs, the tool catalogue, the
//! dispatcher and one handler per tool. The `patch` and `balance` tools
//! reuse the CLI crate's argument structs and its `apply_patch_to_file` /
//! `apply_balance_to_file` entry points (§3.2), so they need the native
//! binary surface and stay gated out of wasm32 builds
//! (docs/patch-ts-v1.10.0.md §3.5); every other tool runs on the core and
//! gate crates alone.

use patch_ts_core::ast::RustLanguage;
use patch_ts_core::{crossfile, num, patch, recall, repair, semdiff};
use patch_ts_gate::gate;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;

#[cfg(not(target_arch = "wasm32"))]
use patch_ts_cli::cli::balance::apply_balance_to_file;
#[cfg(not(target_arch = "wasm32"))]
use patch_ts_cli::cli::patch::apply_patch_to_file;
#[cfg(not(target_arch = "wasm32"))]
use patch_ts_cli::cli::types::{BalanceArgs, PatchArgs};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PatchParams {
    pub file: String,
    pub line: usize,
    pub old: String,
    pub new: String,
    #[serde(default = "default_fuzz")]
    pub fuzz: usize,
    #[serde(default = "default_confidence")]
    pub confidence: f64,
    pub dry_run: Option<bool>,
    pub force: Option<bool>,
}
fn default_fuzz() -> usize {
    5
}
fn default_confidence() -> f64 {
    0.9
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BalanceParams {
    pub file: String,
    pub apply: Option<bool>,
    pub max_cost: Option<usize>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ExplainParams {
    pub file: String,
    pub line: usize,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ImpactParams {
    pub symbol: String,
    pub recursive: Option<bool>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SemDiffParams {
    pub old: String,
    pub new: String,
    pub lang: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EntityListParams {
    pub file: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EntityReplaceParams {
    pub file: String,
    pub symbol: String,
    pub new: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RecallParams {
    pub file: String,
    pub line: usize,
    pub old: String,
    pub new: String,
    pub error_code: String,
    pub error_message: Option<String>,
    #[serde(default = "default_context_lines")]
    pub context_lines: usize,
    #[serde(default)]
    pub entropy: bool,
    #[serde(default = "default_entropy_threshold")]
    pub entropy_threshold: f64,
    #[serde(default)]
    pub pre_fetch: bool,
}
fn default_context_lines() -> usize {
    5
}
fn default_entropy_threshold() -> f64 {
    2.5
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GateParams {
    pub file: String,
    pub stages: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct NodeReplaceParams {
    pub file: String,
    pub query: String,
    pub new: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct NodeActionParams {
    pub file: String,
    pub query: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct NodeInsertParams {
    pub file: String,
    pub query: String,
    pub text: String,
}

fn to_schema<T: schemars::JsonSchema>() -> Value {
    let schema = schemars::schema_for!(T);
    serde_json::to_value(schema).unwrap_or(Value::Null)
}

/// Catalog of MCP tools exposed by the server. The `patch`/`balance`
/// entries are native-only (§3.5): their handlers drive the CLI crate's
/// file-writing patch pipeline.
#[must_use]
pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({"name":"patch","description":"Apply a patch","inputSchema": to_schema::<PatchParams>()}),
        json!({"name":"balance","description":"Fix unbalanced delimiters","inputSchema": to_schema::<BalanceParams>()}),
        json!({"name":"explain","description":"Explain syntax error","inputSchema": to_schema::<ExplainParams>()}),
        json!({"name":"impact","description":"Show callers of a symbol","inputSchema": to_schema::<ImpactParams>()}),
        json!({"name":"semdiff","description":"Semantic diff between two code strings","inputSchema": to_schema::<SemDiffParams>()}),
        json!({"name":"entity_list","description":"List named entities in a file","inputSchema": to_schema::<EntityListParams>()}),
        json!({"name":"entity_replace","description":"Replace entity by name","inputSchema": to_schema::<EntityReplaceParams>()}),
        json!({"name":"gate","description":"Run validation gate","inputSchema": to_schema::<GateParams>()}),
        json!({"name":"replace_node","description":"Replace an AST node using a tree‑sitter query","inputSchema": to_schema::<NodeReplaceParams>()}),
        json!({"name":"delete_node","description":"Delete an AST node using a tree‑sitter query","inputSchema": to_schema::<NodeActionParams>()}),
        json!({"name":"insert_before_node","description":"Insert text before an AST node","inputSchema": to_schema::<NodeInsertParams>()}),
        json!({"name":"recall","description":"Generate retry context when a patch fails","inputSchema": to_schema::<RecallParams>()}),
    ]
}

/// Route a `tools/call` request to the matching tool handler. The response
/// echoes the request id: the per-tool handlers answer with the result
/// payload, and JSON-RPC clients correlate responses by id.
#[must_use]
pub fn dispatch_tool(tool_name: &str, arguments: &Value, id: &Value) -> Value {
    let mut response = match tool_name {
        #[cfg(not(target_arch = "wasm32"))]
        "patch" => handle_patch_tool(arguments),
        #[cfg(target_arch = "wasm32")]
        "patch" => native_only_tool(id),
        #[cfg(not(target_arch = "wasm32"))]
        "balance" => handle_balance_tool(arguments),
        #[cfg(target_arch = "wasm32")]
        "balance" => native_only_tool(id),
        "explain" => handle_explain_tool(arguments),
        "impact" => handle_impact_tool(arguments),
        "semdiff" => handle_semdiff_tool(arguments),
        "entity_list" => handle_entity_list_tool(arguments),
        "entity_replace" => handle_entity_replace_tool(arguments),
        "gate" => handle_gate_tool(arguments),
        "recall" => handle_recall_tool(arguments),
        "replace_node" => handle_replace_node_tool(arguments),
        "delete_node" => handle_delete_node_tool(arguments),
        "insert_before_node" => handle_insert_before_node_tool(arguments),
        _ => {
            json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":format!("Unknown tool: {}", tool_name)}})
        }
    };
    if response["id"].is_null() && !id.is_null() {
        response["id"] = id.clone();
    }
    response
}

/// The `patch`/`balance` tools drive the CLI crate's file-writing pipeline
/// (§3.2), which is native-only (§3.5); WASM builds answer with the same
/// message the root binary's dispatch uses.
#[cfg(target_arch = "wasm32")]
fn native_only_tool(id: &Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":{"content":[{"type":"text","text":"this tool needs the native binary; WASM builds only carry the core patching engine (docs/patch-ts-v1.10.0.md §3.5)"}],"isError":true}})
}

fn handle_patch_tool(args: &Value) -> Value {
    let file = args.get("file").and_then(|v| v.as_str()).unwrap_or("");
    let line = args
        .get("line")
        .and_then(serde_json::Value::as_u64)
        .map_or(1, num::usize_from_u64);
    let old = args.get("old").and_then(|v| v.as_str()).unwrap_or("");
    let new = args.get("new").and_then(|v| v.as_str()).unwrap_or("");
    let fuzz = args
        .get("fuzz")
        .and_then(serde_json::Value::as_u64)
        .map_or(5, num::usize_from_u64);
    let confidence = args
        .get("confidence")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.9);
    let dry_run = args
        .get("dry_run")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let force = args
        .get("force")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let cli_args = PatchArgs {
        file: Some(file.to_string()),
        files: None,
        line: Some(line),
        fuzz,
        old: Some(old.to_string()),
        new: Some(new.to_string()),
        confidence,
        diff: false,
        delete: None,
        expect: None,
        after: None,
        content: None,
        dry_run,
        force,
        no_backup: false,
        json: false,
        no_auto_repair: false,
        marker: None,
        serial: false,
        tui: false,
        plugin: None,
        allow_all_paths: false,
        symbol: None,
        url: None,
        git_commit: None,
        no_strip_fence: false,
        no_compile_check: true,
        compile_timeout: 30,
        no_sanitize: false,
        no_ellipsis: false,
        uniqueness_weight: 0.2,
        strict_whitespace: false,
        cross_file: false,
        agent: None,
        model: None,
        no_provenance: true,
        fix_indent: false,
        validate_first: false,
        verify: false,
        verify_test: None,
        fix_headers: false,
        entity_body: false,
        preserve_comments: false,
        preserve_orphan_comments: false,
        visual: patch_ts_cli::cli::types::VisualToggles {
            theme: Some("dark".to_string()),
            no_color: true,
            no_word_diff: false,
        },
    };
    let path = PathBuf::from(file);
    match apply_patch_to_file(&path, &cli_args) {
        Ok(()) => {
            json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"Patch applied successfully."}]}})
        }
        Err(e) => {
            json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":format!("Error: {}",e)}],"isError":true}})
        }
    }
}

fn handle_balance_tool(args: &Value) -> Value {
    let file = args.get("file").and_then(|v| v.as_str()).unwrap_or("");
    let apply = args
        .get("apply")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let max_cost = args
        .get("max_cost")
        .and_then(serde_json::Value::as_u64)
        .map_or(10, num::usize_from_u64);
    let cli_args = BalanceArgs {
        file: Some(file.to_string()),
        files: None,
        function: None,
        apply,
        max_cost,
        json: false,
        plugin: None,
        toggles: patch_ts_cli::cli::types::BalanceToggles::default(),
    };
    let path = PathBuf::from(file);
    match apply_balance_to_file(&path, &cli_args) {
        Ok(()) => {
            json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"Balance completed."}]}})
        }
        Err(e) => {
            json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":format!("Error: {}",e)}],"isError":true}})
        }
    }
}
fn handle_explain_tool(args: &Value) -> Value {
    let file = args.get("file").and_then(|v| v.as_str()).unwrap_or("");
    let line = args
        .get("line")
        .and_then(serde_json::Value::as_u64)
        .map_or(1, num::usize_from_u64);
    let mut lang = RustLanguage::new();
    match repair::explain_error(&PathBuf::from(file), line, false, &mut lang) {
        Ok(Some(diag)) => {
            json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":diag.details}]}})
        }
        Ok(None) => {
            json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"No syntax error at this line."}]}})
        }
        Err(e) => {
            json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":format!("Error: {}",e)}],"isError":true}})
        }
    }
}
fn handle_impact_tool(args: &Value) -> Value {
    let symbol = args.get("symbol").and_then(|v| v.as_str()).unwrap_or("");
    let recursive = args
        .get("recursive")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let graph = crossfile::build_project_call_graph(std::path::Path::new("."));
    let edges = if recursive {
        graph.all_callers_recursive(symbol)
    } else {
        graph.callers_of(symbol)
    };
    let result: Vec<_> = edges
        .iter()
        .map(|e| json!({"file": e.caller_file, "line": e.caller_line, "column": e.caller_column}))
        .collect();
    json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":serde_json::to_string(&result).unwrap_or_default()}]}})
}
fn handle_semdiff_tool(args: &Value) -> Value {
    let old = args.get("old").and_then(|v| v.as_str()).unwrap_or("");
    let new = args.get("new").and_then(|v| v.as_str()).unwrap_or("");
    let lang = args.get("lang").and_then(|v| v.as_str()).unwrap_or("rs");
    let changes = semdiff::compute_semantic_diff(old, new, lang);
    let result = serde_json::to_string(&changes).unwrap_or_default();
    json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":result}]}})
}
fn handle_entity_list_tool(args: &Value) -> Value {
    let file = args
        .get("file")
        .and_then(|v| v.as_str())
        .unwrap_or("main.rs");
    if let Ok(content) = std::fs::read_to_string(file)
        && let Ok(mut lang) = patch_ts_core::ast::detect_language(std::path::Path::new(file))
    {
        let parse_result = lang.parse(&content);
        let entities = lang.find_all_entities(&parse_result);
        return json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":serde_json::to_string(&entities).unwrap_or_default()}]}});
    }
    json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"Error reading file"}],"isError":true}})
}
fn handle_entity_replace_tool(args: &Value) -> Value {
    let file = args
        .get("file")
        .and_then(|v| v.as_str())
        .unwrap_or("main.rs");
    let symbol = args.get("symbol").and_then(|v| v.as_str()).unwrap_or("");
    let new = args.get("new").and_then(|v| v.as_str()).unwrap_or("");
    if let Ok(mut lang) = patch_ts_core::ast::detect_language(std::path::Path::new(file)) {
        let options = patch::PatchOptions::default();
        match patch::apply_symbol_patch(
            std::path::Path::new(file),
            symbol,
            new,
            &options,
            &mut *lang,
        ) {
            Ok(()) => {
                json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"Entity replaced."}]}})
            }
            Err(e) => {
                json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":format!("Error: {}",e)}],"isError":true}})
            }
        }
    } else {
        json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"Unsupported file"}],"isError":true}})
    }
}
fn handle_gate_tool(args: &Value) -> Value {
    let file = args
        .get("file")
        .and_then(|v| v.as_str())
        .unwrap_or("main.rs");
    let stages_str = args
        .get("stages")
        .and_then(|v| v.as_str())
        .unwrap_or("syntax,compile");
    let stages: Vec<String> = stages_str
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if let Ok(content) = std::fs::read_to_string(file) {
        match gate::run_gate(
            &stages,
            std::path::Path::new(file),
            &content,
            &content,
            30,
            gate::ADVERSARIAL_DEFAULT_ITERATIONS,
        ) {
            Ok(res) => {
                json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":serde_json::to_string(&res).unwrap_or_default()}]}})
            }
            Err(e) => {
                json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":format!("Error: {}",e)}],"isError":true}})
            }
        }
    } else {
        json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"File not found"}],"isError":true}})
    }
}

fn handle_recall_tool(args: &Value) -> Value {
    let file = args
        .get("file")
        .and_then(|v| v.as_str())
        .unwrap_or("main.rs");
    let line = args
        .get("line")
        .and_then(serde_json::Value::as_u64)
        .map_or(1, num::usize_from_u64);
    let old = args.get("old").and_then(|v| v.as_str()).unwrap_or("");
    let new = args.get("new").and_then(|v| v.as_str()).unwrap_or("");
    let error_code = args
        .get("error_code")
        .and_then(|v| v.as_str())
        .unwrap_or("E000");
    let error_message = args
        .get("error_message")
        .and_then(|v| v.as_str())
        .map(std::string::ToString::to_string);
    let context_lines = args
        .get("context_lines")
        .and_then(serde_json::Value::as_u64)
        .map_or(5, num::usize_from_u64);
    let entropy = args
        .get("entropy")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let entropy_threshold = args
        .get("entropy_threshold")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(2.5);
    let pre_fetch = args
        .get("pre_fetch")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);

    let file_path = std::path::PathBuf::from(file);
    if let Ok(mut lang) = patch_ts_core::ast::detect_language(&file_path) {
        let query = recall::RecallQuery {
            file_path: &file_path,
            line,
            old_content: old,
            new_content: new,
            error_code,
            error_message: error_message.as_deref(),
            context_lines,
            use_entropy: entropy,
            entropy_threshold,
            pre_fetch,
            session_id: None,
            max_tokens: None,
        };
        match recall::generate_recall_context(&query, &mut *lang) {
            Ok(ctx) => {
                let result = serde_json::to_string(&ctx).unwrap_or_default();
                json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":result}]}})
            }
            Err(e) => {
                json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":format!("Error: {}",e)}],"isError":true}})
            }
        }
    } else {
        json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"Unsupported file"}],"isError":true}})
    }
}

fn handle_replace_node_tool(args: &Value) -> Value {
    let file = args
        .get("file")
        .and_then(|v| v.as_str())
        .unwrap_or("main.rs");
    let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
    let new = args.get("new").and_then(|v| v.as_str()).unwrap_or("");
    if let Ok(mut lang) = patch_ts_core::ast::detect_language(std::path::Path::new(file)) {
        match patch::node_patch::apply_node_replace(
            std::path::Path::new(file),
            query,
            new,
            &mut *lang,
        ) {
            Ok(()) => {
                json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"Node replaced."}]}})
            }
            Err(e) => {
                json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":format!("Error: {}",e)}],"isError":true}})
            }
        }
    } else {
        json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"Unsupported file"}],"isError":true}})
    }
}

fn handle_delete_node_tool(args: &Value) -> Value {
    let file = args
        .get("file")
        .and_then(|v| v.as_str())
        .unwrap_or("main.rs");
    let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
    if let Ok(mut lang) = patch_ts_core::ast::detect_language(std::path::Path::new(file)) {
        match patch::node_patch::apply_node_delete(std::path::Path::new(file), query, &mut *lang) {
            Ok(()) => {
                json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"Node deleted."}]}})
            }
            Err(e) => {
                json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":format!("Error: {}",e)}],"isError":true}})
            }
        }
    } else {
        json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"Unsupported file"}],"isError":true}})
    }
}

fn handle_insert_before_node_tool(args: &Value) -> Value {
    let file = args
        .get("file")
        .and_then(|v| v.as_str())
        .unwrap_or("main.rs");
    let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
    let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");
    if let Ok(mut lang) = patch_ts_core::ast::detect_language(std::path::Path::new(file)) {
        match patch::node_patch::apply_node_insert_before(
            std::path::Path::new(file),
            query,
            text,
            &mut *lang,
        ) {
            Ok(()) => {
                json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"Text inserted before node."}]}})
            }
            Err(e) => {
                json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":format!("Error: {}",e)}],"isError":true}})
            }
        }
    } else {
        json!({"jsonrpc":"2.0","id":null,"result":{"content":[{"type":"text","text":"Unsupported file"}],"isError":true}})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn call(name: &str, arguments: &Value) -> Value {
        dispatch_tool(name, arguments, &json!(1))
    }

    #[test]
    fn tool_definitions_are_advertised() {
        let tools = tool_definitions();
        assert_ne!(tools.len(), 0);
        assert!(tools.iter().all(|t| t["name"].is_string()));
        assert!(tools.iter().all(|t| t["inputSchema"].is_object()));
    }

    #[test]
    fn dispatch_echoes_the_request_id() {
        let response = dispatch_tool(
            "semdiff",
            &json!({"old": "fn a() { 1 }", "new": "fn a() { 2 }", "lang": "rs"}),
            &json!(42),
        );
        assert_eq!(
            response["id"], 42,
            "response must correlate by id: {response}"
        );
        let error = dispatch_tool("definitely_not_a_tool", &json!({}), &json!(7));
        assert_eq!(error["id"], 7, "{error}");
    }

    #[test]
    fn dispatch_unknown_tool_reports_error() {
        let response = dispatch_tool("definitely_not_a_tool", &json!({}), &json!(1));
        assert_eq!(response["error"]["code"], -32601);
        assert!(
            response["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("definitely_not_a_tool")
        );
    }

    #[test]
    fn unknown_method_produces_jsonrpc_error() {
        let response = dispatch_tool("bogus/method", &json!({}), &json!(1));
        assert!(response["error"]["code"].is_number());
    }

    #[test]
    fn patch_tool_applies_change() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("sample.rs");
        fs::write(&file, "fn main() {\n    old_line();\n}\n").unwrap();
        let response = call(
            "patch",
            &json!({"file": file.to_str().unwrap(), "line": 2, "old": "old_line();", "new": "new_line();"}),
        );
        assert!(
            response["result"]["isError"].is_null() && response["error"].is_null(),
            "patch tool should succeed: {response}"
        );
        let content = fs::read_to_string(&file).unwrap();
        assert!(content.contains("new_line();"));
    }

    #[test]
    fn balance_tool_reports_result() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("sample.rs");
        fs::write(&file, "fn main() {\n").unwrap();
        let response = call(
            "balance",
            &json!({"file": file.to_str().unwrap(), "apply": true}),
        );
        assert!(response["result"]["content"].is_array(), "{response}");
    }

    #[test]
    fn explain_tool_flags_syntax_error() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("sample.rs");
        fs::write(&file, "fn broken(\n").unwrap();
        let response = call(
            "explain",
            &json!({"file": file.to_str().unwrap(), "line": 1}),
        );
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("");
        assert!(!text.is_empty(), "{response}");
    }

    #[test]
    fn explain_tool_clean_line_reports_no_error() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("sample.rs");
        fs::write(&file, "fn main() {}\n").unwrap();
        let response = call(
            "explain",
            &json!({"file": file.to_str().unwrap(), "line": 1}),
        );
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("");
        assert!(text.contains("No syntax error"), "{response}");
    }

    #[test]
    fn entity_list_tool_lists_functions() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("sample.rs");
        fs::write(&file, "fn alpha() {}\n").unwrap();
        let response = call("entity_list", &json!({"file": file.to_str().unwrap()}));
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("");
        assert!(
            text.contains("alpha"),
            "entity list should mention alpha: {text}"
        );
    }

    #[test]
    fn entity_replace_tool_swaps_body() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("sample.rs");
        fs::write(&file, "fn alpha() { 1 }\n").unwrap();
        let response = call(
            "entity_replace",
            &json!({"file": file.to_str().unwrap(), "symbol": "alpha", "new": "fn alpha() { 2 }"}),
        );
        assert!(
            !response["result"]["isError"].as_bool().unwrap_or(false),
            "{response}"
        );
    }

    #[test]
    fn gate_tool_runs_syntax_stage() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("sample.rs");
        fs::write(&file, "fn main() {}\n").unwrap();
        let response = call(
            "gate",
            &json!({"file": file.to_str().unwrap(), "stages": "syntax"}),
        );
        assert!(response["result"]["content"].is_array(), "{response}");
    }

    #[test]
    fn gate_tool_missing_file_errors() {
        let response = call("gate", &json!({"file": "/definitely/missing.rs"}));
        assert!(
            response["result"]["isError"].as_bool().unwrap_or(false),
            "{response}"
        );
    }

    #[test]
    fn impact_tool_returns_callers_json() {
        let response = call("impact", &json!({"symbol": "build_index"}));
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("[]");
        let parsed: Value = serde_json::from_str(text).unwrap_or(json!([]));
        assert!(parsed.is_array());
    }

    #[test]
    fn semdiff_tool_compares_snippets() {
        let response = call(
            "semdiff",
            &json!({"old": "fn alpha() { 1 }", "new": "fn alpha() { 2 }", "lang": "rs"}),
        );
        assert!(response["result"]["content"].is_array(), "{response}");
    }

    #[test]
    fn replace_node_tool_replaces_first_match() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("sample.rs");
        fs::write(&file, "fn alpha() { 1 }\n").unwrap();
        let response = call(
            "replace_node",
            &json!({
                "file": file.to_str().unwrap(),
                "query": "(function_item name: (identifier) @name)",
                "new": "renamed"
            }),
        );
        assert!(
            !response["result"]["isError"].as_bool().unwrap_or(false),
            "{response}"
        );
        let content = fs::read_to_string(&file).unwrap();
        assert!(content.contains("fn renamed()"), "{content}");
    }

    #[test]
    fn delete_node_tool_removes_comment() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("sample.rs");
        fs::write(&file, "// marker comment\nfn alpha() {}\n").unwrap();
        let response = call(
            "delete_node",
            &json!({"file": file.to_str().unwrap(), "query": "(line_comment) @c"}),
        );
        assert!(
            !response["result"]["isError"].as_bool().unwrap_or(false),
            "{response}"
        );
        let content = fs::read_to_string(&file).unwrap();
        assert!(!content.contains("marker comment"), "{content}");
    }

    #[test]
    fn insert_before_node_tool_inserts_text() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("sample.rs");
        fs::write(&file, "// anchor\nfn alpha() {}\n").unwrap();
        let response = call(
            "insert_before_node",
            &json!({
                "file": file.to_str().unwrap(),
                "query": "(line_comment) @c",
                "text": "// inserted\n"
            }),
        );
        assert!(
            !response["result"]["isError"].as_bool().unwrap_or(false),
            "{response}"
        );
        let content = fs::read_to_string(&file).unwrap();
        assert!(content.contains("// inserted"), "{content}");
    }

    #[test]
    fn recall_tool_returns_payload() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("sample.rs");
        fs::write(&file, "fn main() {\n    old_line();\n}\n").unwrap();
        let response = call(
            "recall",
            &json!({
                "file": file.to_str().unwrap(),
                "line": 2,
                "old": "old_line();",
                "new": "new_line();"
            }),
        );
        assert!(response["result"]["content"].is_array(), "{response}");
    }

    #[test]
    fn default_fuzz_and_confidence_constants() {
        assert_eq!(default_fuzz(), 5);
        assert!((default_confidence() - 0.9).abs() < f64::EPSILON);
        assert_eq!(default_context_lines(), 5);
        assert!((default_entropy_threshold() - 2.5).abs() < f64::EPSILON);
    }
}
