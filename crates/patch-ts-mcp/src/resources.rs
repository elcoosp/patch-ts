//! MCP resource handlers (docs/patch-ts-v1.17.0.md §3.1 "resources.rs —
//! resource handlers"): the `resources/list` catalogue and the
//! `resources/read` renderers. Per-file state comes from the core crate's
//! history/provenance/knowledge stores and the gate crate's runners
//! (docs/patch-ts-v1.10.0.md §3.7); the dashboard HTML and the changed-line
//! detector are the MCP Apps support modules of this crate.

use patch_ts_core::{ast, crossfile, history, knowledge, provenance, semdiff};
use patch_ts_gate::{compile, gate, score};
use serde_json::{Value, json};

/// The list of resources advertised over MCP `resources/list`.
#[must_use]
pub fn resource_list() -> Value {
    json!([
        {"uri":"patch-ts://symbols/main.rs","name":"Symbols"},
        {"uri":"patch-ts://history","name":"Patch history"},
        {"uri":"patch-ts://provenance","name":"Provenance records"},
        {"uri":"patch-ts://dashboard","name":"Dashboard","mimeType":"text/html"},
        {"uri":"patch-ts://review","name":"Code Review","mimeType":"text/html"},
        {"uri":"patch-ts://entities/{file}","name":"Entity listing"},
        {"uri":"patch-ts://impact/{symbol}?recursive=true","name":"Call graph lookup"},
        {"uri":"patch-ts://knowledge/{symbol}","name":"Knowledge graph entry"},
        {"uri":"patch-ts://semdiff/{file}","name":"Semantic diff"},
        {"uri":"patch-ts://coverage/{file}","name":"Coverage report"},
        {"uri":"patch-ts://gate/{file}","name":"Gate results"},
        {"uri":"patch-ts://score/{file}","name":"Score card"},
        {"uri":"patch-ts://provenance/{file}","name":"Provenance for file"},
    ])
}
/// Render the text contents of an MCP `resources/read` request.
pub fn read_resource(uri: &str, id: &Value) -> Value {
    match uri {
        "patch-ts://symbols/main.rs" => {
            if let Ok(source) = std::fs::read_to_string("main.rs") {
                patch_ts_core::symbols::build_index(&source, "rs")
                    .map(|idx| json!(idx))
                    .unwrap_or(json!({}))
            } else {
                json!({"error":"File not found"})
            }
        }
        "patch-ts://history" => {
            let mgr = history::HistoryManager::new();
            json!(mgr.list().unwrap_or_default())
        }
        "patch-ts://provenance" => {
            json!(provenance::query_provenance(None, None).unwrap_or_default())
        }
        "patch-ts://dashboard" | "patch-ts://review" => {
            let state = crate::dashboard::DashboardState {
                patch_id: "latest".to_string(),
                diff: None,
                score: None,
                provenance: None,
                gate_result: None,
                suggestions: None,
            };
            let html = crate::dashboard::render_dashboard(&state);
            json!({"jsonrpc":"2.0","id":id,"result":{"contents":[{"uri":uri,"text":html,"mimeType":"text/html"}]}})
        }
        uri if uri.starts_with("patch-ts://entities/") => {
            let file = uri
                .strip_prefix("patch-ts://entities/")
                .unwrap_or("main.rs");
            if let Ok(content) = std::fs::read_to_string(file) {
                if let Ok(mut lang) = ast::detect_language(std::path::Path::new(file)) {
                    let parse_result = lang.parse(&content);
                    let entities = lang.find_all_entities(&parse_result);
                    json!({"jsonrpc":"2.0","id":id,"result":{"contents":[{"uri":uri,"text":serde_json::to_string(&entities).unwrap_or_default(),"mimeType":"application/json"}]}})
                } else {
                    json!({"error":"Language not detected"})
                }
            } else {
                json!({"error":"File not found"})
            }
        }
        uri if uri.starts_with("patch-ts://impact/") => {
            let symbol = uri.strip_prefix("patch-ts://impact/").unwrap_or("");
            let graph = crossfile::build_project_call_graph(std::path::Path::new("."));
            let edges = graph.callers_of(symbol);
            let result: Vec<_> = edges.iter().map(|e| json!({"file": e.caller_file, "line": e.caller_line, "column": e.caller_column})).collect();
            json!({"jsonrpc":"2.0","id":id,"result":{"contents":[{"uri":uri,"text":serde_json::to_string(&result).unwrap_or_default(),"mimeType":"application/json"}]}})
        }
        uri if uri.starts_with("patch-ts://knowledge/") => {
            // Knowledge-graph entry for one symbol: definition plus direct
            // callers and callees (docs/patch-ts-v1.10.0.md §3.7).
            let symbol = uri.strip_prefix("patch-ts://knowledge/").unwrap_or("");
            let graph = knowledge::build_project_index(std::path::Path::new("."));
            let definition = graph
                .symbols
                .get(symbol)
                .map(|info| {
                    json!({
                        "kind": info.kind,
                        "file": info.file,
                        "line": info.line,
                        "column": info.column,
                    })
                })
                .unwrap_or(json!(null));
            let inbound_calls: Vec<_> = graph
                .callers_of(symbol)
                .iter()
                .map(|e| json!({"file": e.caller_file, "line": e.caller_line}))
                .collect();
            let outbound_calls = graph
                .symbols
                .get(symbol)
                .map_or_else(Vec::new, |info| knowledge_callees(&graph, symbol, info));
            let entry = json!({
                "symbol": symbol,
                "definition": definition,
                "callers": inbound_calls,
                "callees": outbound_calls,
            });
            json!({"jsonrpc":"2.0","id":id,"result":{"contents":[{"uri":uri,"text":serde_json::to_string(&entry).unwrap_or_default(),"mimeType":"application/json"}]}})
        }
        uri if uri.starts_with("patch-ts://semdiff/")
            || uri.starts_with("patch-ts://coverage/")
            || uri.starts_with("patch-ts://gate/")
            || uri.starts_with("patch-ts://score/")
            || uri.starts_with("patch-ts://provenance/") =>
        {
            read_project_resource(uri, id)
        }
        _ => json!({"error":"Unknown resource"}),
    }
}

/// Resources that read per-file state: semantic diff, coverage, gate
/// results, reliability score and provenance
/// (docs/patch-ts-v1.10.0.md §3.7).
fn read_project_resource(uri: &str, id: &Value) -> Value {
    match uri {
        uri if uri.starts_with("patch-ts://semdiff/") => {
            // Semantic diff JSON for a file; the baseline is the most
            // recent patch recorded in history.
            let file = uri.strip_prefix("patch-ts://semdiff/").unwrap_or("");
            let lang = std::path::Path::new(file)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("");
            let (changes, baseline) = match latest_patch_record(file) {
                Some(record) => (
                    json!(semdiff::compute_semantic_diff(
                        &record.original_content,
                        &record.patched_content,
                        lang,
                    )),
                    "history",
                ),
                None => (json!([]), "none"),
            };
            let payload = json!({"file": file, "baseline": baseline, "changes": changes});
            resource_read(uri, id, &payload)
        }
        uri if uri.starts_with("patch-ts://coverage/") => {
            // Changed lines and uncovered lines. Changed lines come from the
            // last recorded patch; uncovered means not covered by the
            // project's lcov tracefile (`just coverage-lcov`) when one
            // exists.
            let file = uri.strip_prefix("patch-ts://coverage/").unwrap_or("");
            let (changed, baseline) = match latest_patch_record(file) {
                Some(record) => (
                    crate::coverage::detect_changed_lines(
                        &record.original_content,
                        &record.patched_content,
                    ),
                    "history",
                ),
                None => (Vec::new(), "none"),
            };
            let covered = covered_lines_from_lcov(std::path::Path::new("lcov.info"), file);
            let uncovered: Vec<usize> = changed
                .iter()
                .copied()
                .filter(|line| !covered.contains(line))
                .collect();
            let coverage_source = if covered.is_empty() { "none" } else { "lcov" };
            let payload = json!({
                "file": file,
                "baseline": baseline,
                "changed_lines": changed,
                "uncovered_lines": uncovered,
                "coverage_source": coverage_source,
            });
            resource_read(uri, id, &payload)
        }
        uri if uri.starts_with("patch-ts://gate/") => {
            // Gate results for a file: the same default stages the CLI runs.
            let file = uri.strip_prefix("patch-ts://gate/").unwrap_or("main.rs");
            if let Ok(content) = std::fs::read_to_string(file) {
                let stages = ["syntax".to_string(), "compile".to_string()];
                match gate::run_gate(
                    &stages,
                    std::path::Path::new(file),
                    &content,
                    &content,
                    30,
                    gate::ADVERSARIAL_DEFAULT_ITERATIONS,
                ) {
                    Ok(result) => resource_read(uri, id, &json!(result)),
                    Err(e) => json!({"error": format!("Gate failed: {e}")}),
                }
            } else {
                json!({"error":"File not found"})
            }
        }
        uri if uri.starts_with("patch-ts://score/") => {
            // Reliability scorecard for a file; the cross-file dimension is
            // fed from the accurate tree-sitter call graph (§3.6).
            let file = uri.strip_prefix("patch-ts://score/").unwrap_or("main.rs");
            match score_file(std::path::Path::new(file)) {
                Some(score) => resource_read(uri, id, &json!(score)),
                None => json!({"error":"File not found"}),
            }
        }
        _ => {
            let file = uri.strip_prefix("patch-ts://provenance/").unwrap_or("");
            let records = provenance::query_provenance(None, Some(file)).unwrap_or_default();
            resource_read(uri, id, &json!({"file": file, "records": records}))
        }
    }
}

/// Wrap a payload as the contents of an MCP `resources/read` result.
fn resource_read(uri: &str, id: &Value, payload: &Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":{"contents":[{"uri":uri,"text":serde_json::to_string(payload).unwrap_or_default(),"mimeType":"application/json"}]}})
}

/// Most recent patch history record for `file`, if any. The record's
/// original/patched contents are the natural baselines for the semantic
/// diff and coverage resources.
fn latest_patch_record(file: &str) -> Option<history::PatchRecord> {
    history::HistoryManager::new()
        .list()
        .unwrap_or_default()
        .into_iter()
        .rev()
        .find(|record| record.file == file)
}

/// Lines of `file` with a nonzero hit count in an lcov tracefile, as written
/// by `just coverage-lcov`. A missing tracefile yields an empty set, so every
/// changed line counts as uncovered.
fn covered_lines_from_lcov(
    tracefile: &std::path::Path,
    file: &str,
) -> std::collections::HashSet<usize> {
    let Ok(content) = std::fs::read_to_string(tracefile) else {
        return std::collections::HashSet::new();
    };
    let mut covered = std::collections::HashSet::new();
    let mut in_record = false;
    let mut matches_file = false;
    let mut record_lines = std::collections::HashSet::new();
    for line in content.lines() {
        if let Some(path) = line.strip_prefix("SF:") {
            in_record = true;
            matches_file = path == file || path.ends_with(&format!("/{file}"));
            record_lines.clear();
        } else if line == "end_of_record" {
            if matches_file {
                covered.extend(record_lines.iter().copied());
            }
            in_record = false;
            matches_file = false;
        } else if in_record && let Some(hit) = line.strip_prefix("DA:") {
            // `DA:<line>,<count>[,<checksum>]`
            let mut fields = hit.split(',');
            if let (Some(line_no), Some(count)) = (fields.next(), fields.next())
                && let (Ok(line_no), Ok(count)) = (line_no.parse::<usize>(), count.parse::<usize>())
                && count > 0
            {
                record_lines.insert(line_no);
            }
        }
    }
    covered
}

/// Reliability scorecard for a file: syntax and compile checks plus the
/// caller count of the file's entities from the project call graph.
fn score_file(file: &std::path::Path) -> Option<score::ReliabilityScore> {
    let content = std::fs::read_to_string(file).ok()?;
    let syntax_valid = ast::detect_language(file).is_ok_and(|mut lang| {
        let parse_result = lang.parse(&content);
        lang.is_valid(&parse_result)
    });
    let lang_str = file.extension().and_then(|e| e.to_str()).unwrap_or("rs");
    let compile_success =
        compile::compile_check(file, lang_str, 30).is_ok_and(|result| result.success);
    let cross_file_impact = crossfile_caller_count(file, &content);
    let ctx = score::ScoreContext {
        syntax_valid,
        compile_success,
        confidence: 0.9,
        uniqueness_score: 0.5,
        cross_file_impact,
        historical_success_rate: score::historical_success_rate(),
    };
    Some(score::calculate_score(&ctx))
}

/// Number of call sites in other files that call entities defined in `file`.
fn crossfile_caller_count(file: &std::path::Path, content: &str) -> usize {
    let lang = file.extension().and_then(|e| e.to_str()).unwrap_or("");
    let Ok(entities) = semdiff::extract_entities(content, lang) else {
        return 0;
    };
    let graph = crossfile::build_project_call_graph(std::path::Path::new("."));
    let self_file = file.to_string_lossy();
    graph
        .edges
        .iter()
        .filter(|edge| {
            edge.caller_file != self_file
                && entities.iter().any(|entity| entity.name == edge.callee)
        })
        .count()
}

/// Callees of a symbol: knowledge-graph call sites whose line falls inside
/// the symbol's own entity span in its defining file.
fn knowledge_callees(
    graph: &knowledge::KnowledgeGraph,
    symbol: &str,
    info: &knowledge::SymbolInfo,
) -> Vec<String> {
    let Ok(content) = std::fs::read_to_string(&info.file) else {
        return Vec::new();
    };
    let Ok(entities) = semdiff::extract_entities(&content, "rs") else {
        return Vec::new();
    };
    let Some(entity) = entities.iter().find(|e| e.name == symbol) else {
        return Vec::new();
    };
    let start_line = content[..entity.start_byte].matches('\n').count() + 1;
    let end_line = content[..entity.end_byte].matches('\n').count() + 1;
    let mut callees: Vec<String> = graph
        .call_edges
        .iter()
        .filter(|edge| {
            edge.caller_file == info.file
                && edge.caller_line >= start_line
                && edge.caller_line <= end_line
                && edge.callee != symbol
        })
        .map(|edge| edge.callee.clone())
        .collect();
    callees.sort();
    callees.dedup();
    callees
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn resource_list_contains_dashboard() {
        let resources = resource_list();
        let list = resources.as_array().unwrap();
        assert!(
            list.iter()
                .any(|r| r["uri"].as_str() == Some("patch-ts://dashboard"))
        );
    }

    #[test]
    fn read_resource_unknown_uri_errors() {
        let content = read_resource("patch-ts://unknown", &json!(1));
        assert!(content["error"].as_str().is_some());
    }

    #[test]
    fn read_resource_history_and_provenance_return_arrays() {
        let history = read_resource("patch-ts://history", &json!(1));
        assert!(history.is_array() || history.is_object());
        let provenance = read_resource("patch-ts://provenance", &json!(1));
        assert!(provenance.is_array() || provenance.is_object());
    }

    #[test]
    fn resource_list_contains_knowledge_template() {
        let resources = resource_list();
        let list = resources.as_array().unwrap();
        assert!(
            list.iter()
                .any(|r| r["uri"].as_str() == Some("patch-ts://knowledge/{symbol}"))
        );
    }

    #[test]
    fn knowledge_resource_returns_definition_and_edges() {
        // The knowledge graph walks the project under the server's working
        // directory; the test pins the repo root explicitly because member
        // crates run their tests with the member dir as cwd.
        let _lock = CWD_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _guard = CwdGuard(std::env::current_dir().unwrap());
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
        let content = read_resource("patch-ts://knowledge/heal_file", &json!(1));
        let text = content["result"]["contents"][0]["text"]
            .as_str()
            .unwrap_or("{}");
        let parsed: Value = serde_json::from_str(text).unwrap_or(json!({}));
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
        assert!(
            !parsed["callers"].as_array().unwrap().is_empty(),
            "callers: {}",
            parsed["callers"]
        );
    }

    #[test]
    fn read_resource_dashboard_renders_html() {
        let value = read_resource("patch-ts://dashboard", &json!(1));
        let text = value["result"]["contents"][0]["text"]
            .as_str()
            .unwrap_or("");
        assert_ne!(text.len(), 0);
    }

    #[test]
    fn read_resource_entities_lists_code_owners() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("sample.rs");
        fs::write(&file, "fn alpha() {}\n").unwrap();
        let uri = format!("patch-ts://entities/{}", file.to_str().unwrap());
        let value = read_resource(&uri, &json!(1));
        let text = serde_json::to_string(&value).unwrap();
        assert!(text.contains("alpha"), "{text}");
    }

    #[test]
    fn read_resource_missing_file_errors() {
        let value = read_resource("patch-ts://entities/definitely-missing.rs", &json!(1));
        assert!(
            serde_json::to_string(&value).unwrap().contains("not found")
                || value["error"].is_string()
        );
    }

    #[test]
    fn read_resource_impact_returns_json_array() {
        let value = read_resource("patch-ts://impact/nothing", &json!(1));
        let text = serde_json::to_string(&value).unwrap();
        assert!(text.contains("result") || text.contains("[]"));
    }

    /// Restores the process-wide working directory on drop. Same pattern as
    /// `provenance`'s tests: `set_current_dir` is process-global and other
    /// tests rely on the package root, so the switch must never leak.
    struct CwdGuard(std::path::PathBuf);

    impl Drop for CwdGuard {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.0);
        }
    }

    /// `set_current_dir` is process-global; serialize every test that
    /// switches the working directory so parallel tests cannot observe each
    /// other's cwd (and cannot write into the package root's `.patch-ts`).
    static CWD_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Parse the JSON payload carried by a `resources/read` result.
    fn payload_of(value: &Value) -> Value {
        let text = value["result"]["contents"][0]["text"]
            .as_str()
            .unwrap_or_default();
        serde_json::from_str(text).unwrap_or(Value::Null)
    }

    /// Write a patch history record for `file` into the tempdir that will be
    /// the working directory of the test.
    fn seed_history(file: &str, original: &str, patched: &str) {
        fs::create_dir_all(".patch-ts").unwrap();
        let record = history::PatchRecord {
            timestamp: "2026-04-24T00:00:00+00:00".to_string(),
            file: file.to_string(),
            original_content: original.to_string(),
            patched_content: patched.to_string(),
        };
        let json = serde_json::to_string(&record).unwrap();
        let mut content = fs::read_to_string(".patch-ts/history.jsonl").unwrap_or_default();
        content.push_str(&json);
        content.push('\n');
        fs::write(".patch-ts/history.jsonl", content).unwrap();
    }

    /// §3.7: `patch-ts://semdiff/{file}` returns semantic diff JSON.
    /// The baseline is the last recorded patch for that file.
    #[test]
    fn read_resource_semdiff_uses_last_patch_record() {
        let _lock = CWD_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _guard = CwdGuard(std::env::current_dir().unwrap());
        let dir = tempdir().unwrap();
        std::env::set_current_dir(dir.path()).unwrap();
        fs::create_dir_all("src").unwrap();
        fs::write("src/app.rs", "pub fn beta() -> u32 { 2 }\n").unwrap();
        seed_history(
            "src/app.rs",
            "pub fn alpha() -> u32 { 1 }\n",
            "pub fn beta() -> u32 { 2 }\n",
        );
        let value = read_resource("patch-ts://semdiff/src/app.rs", &json!(1));
        let payload = payload_of(&value);
        let changes = payload["changes"].as_array().unwrap();
        assert!(
            changes
                .iter()
                .any(|c| c["change_type"] == "Removed" && c["entity"]["name"] == "alpha"),
            "expected removed entity alpha: {payload}"
        );
        assert_eq!(payload["baseline"], "history", "{payload}");
    }

    #[test]
    fn read_resource_semdiff_without_baseline_reports_none() {
        let _lock = CWD_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _guard = CwdGuard(std::env::current_dir().unwrap());
        let dir = tempdir().unwrap();
        std::env::set_current_dir(dir.path()).unwrap();
        let value = read_resource("patch-ts://semdiff/absent.rs", &json!(1));
        let payload = payload_of(&value);
        assert_eq!(payload["baseline"], "none", "{payload}");
        assert_eq!(payload["changes"], json!([]), "{payload}");
    }

    /// §3.7: `patch-ts://coverage/{file}` returns changed lines and
    /// uncovered lines. Without lcov data every changed line is uncovered.
    #[test]
    fn read_resource_coverage_reports_changed_and_uncovered_lines() {
        let _lock = CWD_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _guard = CwdGuard(std::env::current_dir().unwrap());
        let dir = tempdir().unwrap();
        std::env::set_current_dir(dir.path()).unwrap();
        fs::create_dir_all("src").unwrap();
        fs::write("src/app.rs", "pub fn beta() -> u32 { 2 }\n").unwrap();
        seed_history(
            "src/app.rs",
            "pub fn alpha() -> u32 { 1 }\n",
            "pub fn beta() -> u32 { 2 }\n\npub fn gamma() -> u32 { 3 }\n",
        );
        let value = read_resource("patch-ts://coverage/src/app.rs", &json!(1));
        let payload = payload_of(&value);
        assert_eq!(
            payload["changed_lines"],
            json!([1, 2, 3]),
            "expected changed lines 1-3: {payload}"
        );
        assert_eq!(payload["coverage_source"], "none", "{payload}");
        assert_eq!(payload["uncovered_lines"], json!([1, 2, 3]), "{payload}");
    }

    /// `patch-ts://gate/{file}` runs the gate stages on the file's content.
    #[test]
    fn read_resource_gate_runs_stages_on_file() {
        let _lock = CWD_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _guard = CwdGuard(std::env::current_dir().unwrap());
        let dir = tempdir().unwrap();
        std::env::set_current_dir(dir.path()).unwrap();
        fs::write("ok.rs", "pub fn fine() -> u32 { 1 }\n").unwrap();
        let value = read_resource("patch-ts://gate/ok.rs", &json!(1));
        let payload = payload_of(&value);
        let stages = payload["stages"].as_array().unwrap();
        assert!(
            stages
                .iter()
                .any(|s| s["name"] == "syntax" && s["passed"] == true),
            "expected syntax stage result: {payload}"
        );
    }

    /// `patch-ts://score/{file}` computes the reliability scorecard.
    #[test]
    fn read_resource_score_computes_reliability_score() {
        let _lock = CWD_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _guard = CwdGuard(std::env::current_dir().unwrap());
        let dir = tempdir().unwrap();
        std::env::set_current_dir(dir.path()).unwrap();
        fs::write("ok.rs", "pub fn fine() -> u32 { 1 }\n").unwrap();
        let value = read_resource("patch-ts://score/ok.rs", &json!(1));
        let payload = payload_of(&value);
        assert!(
            payload["overall"].is_u64(),
            "expected overall score: {payload}"
        );
        assert!(payload["dimensions"].is_object(), "{payload}");
    }

    /// `patch-ts://provenance/{file}` filters records by file.
    #[test]
    fn read_resource_provenance_filters_by_file() {
        let _lock = CWD_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _guard = CwdGuard(std::env::current_dir().unwrap());
        let dir = tempdir().unwrap();
        std::env::set_current_dir(dir.path()).unwrap();
        let record = provenance::ProvenanceRecord::new(
            "src/target.rs",
            "patch",
            Some("agent"),
            Some("model"),
            json!({"syntax": true}),
        );
        provenance::emit_record(&record).unwrap();
        let value = read_resource("patch-ts://provenance/src/target.rs", &json!(1));
        let text = serde_json::to_string(&value).unwrap();
        assert!(text.contains("src/target.rs"), "{text}");
        let other = read_resource("patch-ts://provenance/src/other.rs", &json!(1));
        let other_text = serde_json::to_string(&other).unwrap();
        assert!(
            !other_text.contains("src/target.rs"),
            "expected no records for other file: {other_text}"
        );
    }
}
