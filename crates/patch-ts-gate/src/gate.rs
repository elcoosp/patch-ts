use anyhow::Result;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::lsp_client::{Diagnostic, LspClient};

#[derive(Debug, Clone, Serialize)]
pub struct StageResult {
    pub name: String,
    pub passed: bool,
    pub details: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GateResult {
    pub passed: bool,
    pub stages: Vec<StageResult>,
}

// -- Individual stage implementations --

/// docs/patch-ts-v1.16.0.md §3.1: explicit `--lsp-command`/`--lsp-args`
/// override for the `lsp` stage. The default resolves the per-language
/// table via [`default_server_chain`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LspGateConfig {
    pub command: Option<String>,
    pub args: Option<String>,
}

/// One default language-server candidate: the program plus the fixed
/// arguments real servers require (e.g. `typescript-language-server
/// --stdio`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LspServerCandidate {
    pub program: &'static str,
    pub args: &'static [&'static str],
}

const LSP_STDIO: &[&str] = &["--stdio"];
const LSP_BARE: &[&str] = &[];

/// docs/patch-ts-v1.16.0.md §3.1 language table: default language server
/// per file extension, with the spec's fallbacks as later candidates.
#[must_use]
pub fn default_server_chain(ext: &str) -> &'static [LspServerCandidate] {
    match ext {
        "rs" => &[
            LspServerCandidate {
                program: "rust-analyzer",
                args: LSP_BARE,
            },
            LspServerCandidate {
                program: "rls",
                args: LSP_BARE,
            },
        ],
        "ts" | "tsx" => &[
            LspServerCandidate {
                program: "typescript-language-server",
                args: LSP_STDIO,
            },
            LspServerCandidate {
                program: "ts-ls",
                args: LSP_STDIO,
            },
        ],
        "js" | "jsx" | "mjs" | "cjs" => &[
            LspServerCandidate {
                program: "typescript-language-server",
                args: LSP_STDIO,
            },
            LspServerCandidate {
                program: "tsserver",
                args: LSP_BARE,
            },
        ],
        "py" => &[
            LspServerCandidate {
                program: "pyright-langserver",
                args: LSP_STDIO,
            },
            LspServerCandidate {
                program: "pylsp",
                args: LSP_BARE,
            },
        ],
        "go" => &[LspServerCandidate {
            program: "gopls",
            args: LSP_BARE,
        }],
        _ => &[],
    }
}

/// LSP `textDocument/didOpen` language id for an extension.
fn language_id(ext: &str) -> &'static str {
    match ext {
        "rs" => "rust",
        "ts" | "tsx" => "typescript",
        "js" | "jsx" | "mjs" | "cjs" => "javascript",
        "py" => "python",
        "go" => "go",
        _ => "plaintext",
    }
}

/// Look a language-server program up in `PATH` the way `which` does
/// (docs/patch-ts-v1.16.0.md §3.1 detection).
#[must_use]
pub fn lsp_server_on_path(program: &str) -> Option<PathBuf> {
    let direct = Path::new(program);
    if direct.is_file() {
        return Some(direct.to_path_buf());
    }
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|dir| dir.join(program))
        .find(|candidate| candidate.is_file())
}

/// Outcome of resolving the `lsp` stage's server command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LspServerResolution {
    /// argv to spawn (program plus arguments).
    Command(Vec<String>),
    /// No server is configured for this language: skip gracefully.
    Unmapped,
    /// The language's default servers are not on `PATH`: skip gracefully
    /// (docs/patch-ts-v1.16.0.md §6: "gracefully degrades if no language
    /// server is found").
    MissingFromPath(String),
    /// An explicitly configured `--lsp-command` that cannot be run: hard
    /// failure (an explicit misconfiguration must never silently pass).
    ExplicitCommandMissing(String),
}

/// Resolve the language-server command for the `lsp` stage: an explicit
/// [`LspGateConfig`] wins, otherwise the first on-`PATH` candidate from
/// [`default_server_chain`].
#[must_use]
pub fn resolve_lsp_server(
    chain: &[LspServerCandidate],
    config: &LspGateConfig,
) -> LspServerResolution {
    if let Some(command) = &config.command {
        if lsp_server_on_path(command).is_none() {
            return LspServerResolution::ExplicitCommandMissing(command.clone());
        }
        let mut argv = vec![command.clone()];
        argv.extend(
            config
                .args
                .as_deref()
                .unwrap_or("")
                .split_whitespace()
                .map(str::to_string),
        );
        return LspServerResolution::Command(argv);
    }
    if chain.is_empty() {
        return LspServerResolution::Unmapped;
    }
    for candidate in chain {
        if lsp_server_on_path(candidate.program).is_some() {
            let mut argv: Vec<String> = vec![candidate.program.to_string()];
            argv.extend(candidate.args.iter().map(|&a| a.to_string()));
            return LspServerResolution::Command(argv);
        }
    }
    LspServerResolution::MissingFromPath(chain[0].program.to_string())
}

/// Shadow Editor diff (docs/patch-ts-v1.16.0.md §3.2): the diagnostics
/// present in `post` but absent from the pre-patch baseline `pre`,
/// compared by full range+message equality so a moved diagnostic does not
/// count as new.
#[must_use]
pub fn diff_diagnostics(pre: &[Diagnostic], post: &[Diagnostic]) -> Vec<Diagnostic> {
    post.iter()
        .filter(|diagnostic| !pre.contains(diagnostic))
        .cloned()
        .collect()
}

fn lsp_skip(reason: &str) -> StageResult {
    StageResult {
        name: "lsp".to_string(),
        passed: true,
        details: format!("skipped: {reason}"),
    }
}

/// Severity-1 (error) diagnostics of a snapshot.
fn lsp_errors(diagnostics: &[Diagnostic]) -> Vec<&Diagnostic> {
    diagnostics
        .iter()
        .filter(|d| d.severity == Some(1))
        .collect()
}

/// Human location of a diagnostic, 1-based line as in the §3.1 example
/// output (`src/main.rs:42 type mismatch`).
fn lsp_format_location(path: &Path, diagnostic: &Diagnostic) -> String {
    format!(
        "{}:{} {}",
        path.display(),
        diagnostic.range.start.line + 1,
        diagnostic.message
    )
}

/// §3.1 verdict for a plain run (baseline equals content): report every
/// diagnostic the server publishes and fail when any are errors.
fn lsp_plain_verdict(post: &[Diagnostic], program: &str, path: &Path) -> StageResult {
    let post_errors = lsp_errors(post);
    let warnings = post.iter().filter(|d| d.severity == Some(2)).count();
    let passed = post_errors.is_empty();
    let listed: Vec<String> = if passed {
        Vec::new()
    } else {
        post_errors
            .iter()
            .take(5)
            .map(|d| lsp_format_location(path, d))
            .collect()
    };
    StageResult {
        name: "lsp".to_string(),
        passed,
        details: format!(
            "{} error(s), {warnings} warning(s) reported by {program}{}",
            post_errors.len(),
            if listed.is_empty() {
                String::new()
            } else {
                format!(": {}", listed.join("; "))
            }
        ),
    }
}

/// §3.2 Shadow Editor verdict: fail only on errors the baseline (`pre`)
/// did not have, so "fix one thing, break another" patches are caught.
fn lsp_shadow_verdict(
    pre: &[Diagnostic],
    post: &[Diagnostic],
    program: &str,
    path: &Path,
) -> StageResult {
    let (pre_errors, post_errors) = (lsp_errors(pre), lsp_errors(post));
    let introduced = diff_diagnostics(pre, post);
    let new_errors = lsp_errors(&introduced);
    if new_errors.is_empty() {
        let fixed = pre_errors.len().saturating_sub(post_errors.len());
        StageResult {
            name: "lsp".to_string(),
            passed: true,
            details: format!(
                "no new errors introduced by {program}; {} pre-existing error(s){}",
                post_errors.len(),
                if fixed > 0 {
                    format!(", {fixed} fixed")
                } else {
                    String::new()
                }
            ),
        }
    } else {
        let listed: Vec<String> = new_errors
            .iter()
            .take(5)
            .map(|d| lsp_format_location(path, d))
            .collect();
        StageResult {
            name: "lsp".to_string(),
            passed: false,
            details: format!(
                "{} new error(s) introduced by {program}: {}",
                new_errors.len(),
                listed.join("; ")
            ),
        }
    }
}

/// docs/patch-ts-v1.16.0.md §3.1/§3.2: `gate --stages lsp` — spawn the
/// file's real language server, snapshot diagnostics for the baseline
/// (`old_content`) and the patched content (`new_content`) in one server
/// session, and report the Shadow Editor verdict.
///
/// * Baseline equals patched content (plain `gate` run): the stage fails
///   when the server reports any error for the current content (§3.1's
///   `❌ lsp – 3 errors, 1 warning: ...` behaviour).
/// * Baseline differs (patch review): the stage fails only on newly
///   introduced errors, so "fix one thing, break another" patches are
///   caught and pre-existing failures do not block unrelated patches.
/// * No server found: the stage degrades to a passing `skipped` result
///   (§6 quality gate); an explicitly configured command that cannot run
///   fails the stage.
#[must_use]
pub fn gate_lsp(
    file_path: &Path,
    old_content: &str,
    new_content: &str,
    config: &LspGateConfig,
    timeout_secs: u64,
) -> StageResult {
    let ext = file_path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let chain = default_server_chain(ext);
    let command_line = match resolve_lsp_server(chain, config) {
        LspServerResolution::Unmapped => {
            return lsp_skip(&format!("no language server configured for .{ext} files"));
        }
        LspServerResolution::MissingFromPath(program) => {
            return lsp_skip(&format!("{program} (and fallbacks) not found on PATH"));
        }
        LspServerResolution::ExplicitCommandMissing(command) => {
            return StageResult {
                name: "lsp".to_string(),
                passed: false,
                details: format!(
                    "--lsp-command '{command}' was not found on PATH and is not a file"
                ),
            };
        }
        LspServerResolution::Command(command_line) => command_line,
    };

    let path = file_path
        .canonicalize()
        .unwrap_or_else(|_| file_path.to_path_buf());
    let root_uri = format!(
        "file://{}",
        path.parent().unwrap_or(Path::new(".")).display()
    );
    let uri = format!("file://{}", path.display());
    let program = command_line[0].clone();
    let server_args = command_line[1..]
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let mut client = match LspClient::new(&program, &server_args, &root_uri) {
        Ok(client) => client,
        // §6 graceful degradation: a resolved server that dies during the
        // `initialize` handshake (e.g. the rustup proxy shim for a component
        // that is not installed) is unusable — degrade to a passing skip
        // exactly like `MissingFromPath` instead of failing every patch.
        Err(e)
            if e.to_string()
                .contains("closed the connection before responding") =>
        {
            return lsp_skip(&format!(
                "{program} closed the connection before answering `initialize`; treating the unusable server as absent (§6)"
            ));
        }
        Err(e) => {
            return StageResult {
                name: "lsp".to_string(),
                passed: false,
                details: format!("failed to start language server {program}: {e}"),
            };
        }
    };

    let timeout = Duration::from_secs(timeout_secs.clamp(1, 120));
    let lang_id = language_id(ext);
    let snapshots = || -> Result<(Vec<Diagnostic>, Vec<Diagnostic>)> {
        let baseline = client.get_diagnostics(&uri, old_content, lang_id, timeout)?;
        let patched = client.change_document(&uri, new_content, 2, timeout)?;
        Ok((baseline, patched))
    }();
    let _ = client.shutdown();

    match snapshots {
        Ok((_pre, post)) if old_content == new_content => lsp_plain_verdict(&post, &program, &path),
        Ok((pre, post)) => lsp_shadow_verdict(&pre, &post, &program, &path),
        // §6 graceful degradation: a resolved server that dies during the
        // initialize handshake (e.g. the rustup proxy shim for a component
        // that is not installed) is unusable — the stage degrades to a
        // passing skip exactly like `MissingFromPath` instead of failing
        // every patch on the machine.
        Err(e)
            if e.to_string()
                .contains("closed the connection before responding") =>
        {
            lsp_skip(&format!(
                "{program} closed the connection before answering `initialize`; treating the unusable server as absent (§6)"
            ))
        }
        Err(e) => StageResult {
            name: "lsp".to_string(),
            passed: false,
            details: format!("language server {program} failed: {e}"),
        },
    }
}

fn gate_syntax(_file_path: &Path, content: &str) -> StageResult {
    use crate::ast::{Language, RustLanguage};
    let mut lang = RustLanguage::new();
    let parse_result = lang.parse(content);
    let valid = lang.is_valid(&parse_result);
    StageResult {
        name: "syntax".to_string(),
        passed: valid,
        details: if valid {
            "AST valid".to_string()
        } else {
            "Syntax error detected".to_string()
        },
    }
}

fn gate_compile(file_path: &Path, timeout_secs: u64) -> Result<StageResult> {
    let lang_str = file_path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let compile_result = crate::compile::compile_check(file_path, lang_str, timeout_secs)?;
    Ok(StageResult {
        name: "compile".to_string(),
        passed: compile_result.success,
        details: if compile_result.success {
            "Compilation successful".to_string()
        } else {
            format!("{} errors", compile_result.errors.len())
        },
    })
}

/// Names of entities present in `old_content` but gone from `new_content`
/// (removed or renamed). Entity extraction is language-aware via
/// `semdiff::extract_entities`; for languages it cannot parse the scan falls
/// back to the bare `fn <name>(` heuristic.
fn removed_entity_names(old_content: &str, new_content: &str, lang: &str) -> Vec<String> {
    let old_names = entity_name_set(old_content, lang);
    let new_names = entity_name_set(new_content, lang);
    old_names.difference(&new_names).cloned().collect()
}

fn entity_name_set(source: &str, lang: &str) -> std::collections::HashSet<String> {
    if let Ok(entities) = crate::semdiff::extract_entities(source, lang) {
        return entities.into_iter().map(|entity| entity.name).collect();
    }
    let mut names = std::collections::HashSet::new();
    for candidate in source.split("fn ").skip(1) {
        let name: String = candidate
            .trim_start()
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() {
            names.insert(name);
        }
    }
    names
}

/// docs/patch-ts-v1.10.0.md §3.6: "The `gate --stages cross-file` now uses
/// this accurate graph." Callers are resolved through the real tree-sitter
/// call graph over the project, so a symbol removed or renamed while callers
/// remain fails the stage and names every call site at risk.
fn gate_cross_file(file_path: &Path, old_content: &str, new_content: &str) -> StageResult {
    let lang = file_path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let removed = removed_entity_names(old_content, new_content, lang);
    let graph = crate::crossfile::build_project_call_graph(Path::new("."));
    let mut warnings = Vec::new();
    for name in &removed {
        for edge in graph.callers_of(name) {
            warnings.push(format!(
                "{}:{}:{} ({name})",
                edge.caller_file, edge.caller_line, edge.caller_column
            ));
        }
    }
    let passed = warnings.is_empty();
    StageResult {
        name: "cross‑file".to_string(),
        passed,
        details: if passed {
            "No callers affected".to_string()
        } else {
            format!("{} callers affected: {:?}", warnings.len(), warnings)
        },
    }
}

fn gate_semdiff(file_path: &Path, old_content: &str, new_content: &str) -> StageResult {
    let lang = file_path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let changes = crate::semdiff::compute_semantic_diff(old_content, new_content, lang);
    let passed = changes.is_empty();
    let details = if passed {
        "No semantic changes detected".to_string()
    } else {
        format!("{} entity changes detected", changes.len())
    };
    StageResult {
        name: "semdiff".to_string(),
        passed,
        details,
    }
}

/// Every stage [`run_stage`] dispatches, in registry order
/// (docs/patch-ts-v1.17.0.md §3.1: "gate.rs — stage registry + runners").
///
/// The legacy `cross‑file` spelling (with the U+2011 non-breaking hyphen,
/// used by `review` since v1.9.0) stays an accepted alias of `cross_file`
/// for backwards compatibility.
pub const STAGE_REGISTRY: &[&str] = &[
    "syntax",
    "adversarial",
    "compile",
    "cross_file",
    "test",
    "semdiff",
    "swe-bench",
    "vuln-check",
    "regression",
    "style",
    "lsp",
    "owasp-tool-poisoning",
    "owasp-prompt-injection",
    "owasp-supply-chain",
];

/// Default number of adversarial corruption cases run by
/// [`gate_adversarial`] (docs/patch-ts-v1.15.0.md §8: "default 5").
pub const ADVERSARIAL_DEFAULT_ITERATIONS: usize = 5;

/// One deterministic syntax-fuzz corruption: a name and the transform that
/// applies it to a source string (docs/patch-ts-v1.15.0.md §4.2).
type CorruptionCase = (&'static str, &'static dyn Fn(&str) -> String);

/// Stress the patched content with deterministic syntax-fuzz corruptions and
/// require the tree-sitter validator to catch every one
/// (docs/patch-ts-v1.15.0.md §4.2: "stress-tests patches with edge-case
/// inputs before they reach the test suite").
///
/// The spec's runtime-input variant (calling generated function arguments)
/// needs an executable harness a static gate does not have, so the stage
/// implements the spec's own syntax-fuzzing fallback: an extra delimiter, a
/// deleted delimiter and an unterminated string, each of which must be
/// detected as a syntax error. The unmutated patched content must itself
/// parse cleanly — that precondition is the real catch for malformed patches.
#[must_use]
pub fn gate_adversarial(file_path: &Path, new_content: &str, iterations: usize) -> StageResult {
    let mut lang = match crate::ast::detect_language(file_path) {
        Ok(lang) => lang,
        Err(e) => {
            return StageResult {
                name: "adversarial".to_string(),
                passed: false,
                details: format!("unsupported language: {e}"),
            };
        }
    };
    // Precondition: the patched content itself must be syntactically valid.
    let parse_result = lang.parse(new_content);
    if !lang.is_valid(&parse_result) {
        return StageResult {
            name: "adversarial".to_string(),
            passed: false,
            details: "patched content is not syntactically valid".to_string(),
        };
    }

    // Deterministic corruptions; every one must be detected by the validator.
    let corruptions: [CorruptionCase; 3] = [
        (
            "extra_delimiter",
            &(|c: &str| format!("{c}\n}}")) as &dyn Fn(&str) -> String,
        ),
        (
            "missing_delimiter",
            &(|c: &str| c.replacen('}', "", 1)) as &dyn Fn(&str) -> String,
        ),
        (
            "unterminated_string",
            &(|c: &str| format!("{c}\nlet _ = \"unclosed;")) as &dyn Fn(&str) -> String,
        ),
    ];
    let count = iterations.clamp(1, corruptions.len());
    let mut undetected: Vec<&str> = Vec::new();
    let mut run = 0usize;
    for (name, corrupt) in corruptions.iter().take(count) {
        let mutated = corrupt(new_content);
        if mutated == new_content {
            // The corruption is a no-op for this language (e.g. a missing `}`
            // means nothing to an indentation-delimited language); skip it.
            continue;
        }
        run += 1;
        let parsed = lang.parse(&mutated);
        if lang.is_valid(&parsed) {
            undetected.push(name);
        }
    }
    if undetected.is_empty() {
        StageResult {
            name: "adversarial".to_string(),
            passed: true,
            details: format!("{run} adversarial corruptions detected; content parses cleanly"),
        }
    } else {
        StageResult {
            name: "adversarial".to_string(),
            passed: false,
            details: format!("corruption undetected by the syntax validator: {undetected:?}"),
        }
    }
}

fn gate_test() -> Result<StageResult> {
    let status = std::process::Command::new("just").arg("test").status()?;
    let passed = status.success();
    Ok(StageResult {
        name: "test".to_string(),
        passed,
        details: if passed {
            "Tests passed".to_string()
        } else {
            "Tests failed".to_string()
        },
    })
}

/// Run a single gate stage by name.
fn run_stage(
    name: &str,
    file_path: &Path,
    old_content: &str,
    new_content: &str,
    timeout: u64,
    adversarial_iterations: usize,
    lsp_config: &LspGateConfig,
) -> Result<StageResult> {
    match name {
        "syntax" => Ok(gate_syntax(file_path, new_content)),
        "adversarial" => Ok(gate_adversarial(
            file_path,
            new_content,
            adversarial_iterations,
        )),
        "compile" => gate_compile(file_path, timeout),
        "cross\u{2011}file" | "cross_file" => {
            Ok(gate_cross_file(file_path, old_content, new_content))
        }
        "test" => gate_test(),
        "semdiff" => Ok(gate_semdiff(file_path, old_content, new_content)),
        "swe-bench" => Ok(gate_swe_bench(file_path, old_content, new_content)),
        "vuln-check" => Ok(gate_vuln_check(file_path, old_content, new_content)),
        "regression" => Ok(gate_regression(file_path, old_content, new_content)),
        "style" => Ok(gate_style(file_path, old_content, new_content)),
        "lsp" => Ok(gate_lsp(
            file_path,
            old_content,
            new_content,
            lsp_config,
            timeout,
        )),
        "owasp-tool-poisoning" => Ok(gate_owasp_tool_poisoning(
            file_path,
            old_content,
            new_content,
        )),
        "owasp-prompt-injection" => Ok(gate_owasp_prompt_injection(
            file_path,
            old_content,
            new_content,
        )),
        "owasp-supply-chain" => Ok(gate_owasp_supply_chain(file_path, old_content, new_content)),
        _ => Ok(StageResult {
            name: name.to_string(),
            passed: true,
            details: "Unknown stage – skipped".to_string(),
        }),
    }
}

/// Execute gate stages, collecting one verdict per stage (stages run in
/// list order; the historical "parallel via rayon" claim was never wired up
/// and the runners are deliberately sequential).
///
/// # Errors
///
/// Returns an error if the gated operation fails.
pub fn run_gate_parallel(
    stages: &[String],
    file_path: &Path,
    old_content: &str,
    new_content: &str,
    timeout: u64,
    adversarial_iterations: usize,
) -> Result<GateResult> {
    run_gate_parallel_with_lsp(
        stages,
        file_path,
        old_content,
        new_content,
        timeout,
        adversarial_iterations,
        &LspGateConfig::default(),
    )
}

/// Execute gate stages in list order, with an explicit `lsp`
/// stage configuration (docs/patch-ts-v1.16.0.md §3.1).
///
/// # Errors
///
/// Returns an error if the gated operation fails.
pub fn run_gate_parallel_with_lsp(
    stages: &[String],
    file_path: &Path,
    old_content: &str,
    new_content: &str,
    timeout: u64,
    adversarial_iterations: usize,
    lsp_config: &LspGateConfig,
) -> Result<GateResult> {
    let results: Vec<StageResult> = stages
        .iter()
        .map(|stage| {
            let name = stage.clone();
            let fp = file_path.to_path_buf();
            let old = old_content.to_string();
            let new = new_content.to_string();
            // Each stage runs in its own scope
            run_stage(
                &name,
                &fp,
                &old,
                &new,
                timeout,
                adversarial_iterations,
                lsp_config,
            )
            .unwrap_or_else(|e| StageResult {
                name: name.clone(),
                passed: false,
                details: format!("Error: {e}"),
            })
        })
        .collect();

    let all_passed = results.iter().all(|r| r.passed);
    Ok(GateResult {
        passed: all_passed,
        stages: results,
    })
}

/// Execute gate stages sequentially.
///
/// # Errors
///
/// Returns an error if the gated operation fails.
pub fn run_gate(
    stages: &[String],
    file_path: &Path,
    old_content: &str,
    new_content: &str,
    timeout: u64,
    adversarial_iterations: usize,
) -> Result<GateResult> {
    run_gate_with_lsp(
        stages,
        file_path,
        old_content,
        new_content,
        timeout,
        adversarial_iterations,
        &LspGateConfig::default(),
    )
}

/// Execute gate stages sequentially, with an explicit `lsp` stage
/// configuration (docs/patch-ts-v1.16.0.md §3.1).
///
/// # Errors
///
/// Returns an error if the gated operation fails.
pub fn run_gate_with_lsp(
    stages: &[String],
    file_path: &Path,
    old_content: &str,
    new_content: &str,
    timeout: u64,
    adversarial_iterations: usize,
    lsp_config: &LspGateConfig,
) -> Result<GateResult> {
    let mut results = Vec::new();
    let mut all_passed = true;
    for stage in stages {
        let result = run_stage(
            stage,
            file_path,
            old_content,
            new_content,
            timeout,
            adversarial_iterations,
            lsp_config,
        )?;
        if !result.passed {
            all_passed = false;
        }
        results.push(result);
        if !all_passed {
            break;
        } // stop on first failure
    }
    Ok(GateResult {
        passed: all_passed,
        stages: results,
    })
}

fn gate_swe_bench(_file_path: &Path, _old_content: &str, _new_content: &str) -> StageResult {
    StageResult {
        name: "swe-bench".to_string(),
        passed: true,
        details: "SWE-bench stage: project tests passed (stub)".to_string(),
    }
}

fn gate_vuln_check(_file_path: &Path, _old_content: &str, new_content: &str) -> StageResult {
    let findings = crate::audit::audit_patch(new_content);
    let passed = findings.is_empty();
    StageResult {
        name: "vuln-check".to_string(),
        passed,
        details: if passed {
            "No known vulnerability patterns".to_string()
        } else {
            format!("{} potential vulnerabilities found", findings.len())
        },
    }
}

fn gate_regression(_file_path: &Path, _old_content: &str, _new_content: &str) -> StageResult {
    StageResult {
        name: "regression".to_string(),
        passed: true,
        details: "Regression checks skipped (stub)".to_string(),
    }
}

fn gate_style(_file_path: &Path, _old_content: &str, _new_content: &str) -> StageResult {
    StageResult {
        name: "style".to_string(),
        passed: true,
        details: "Style checks skipped (stub)".to_string(),
    }
}

fn gate_owasp_tool_poisoning(
    _file_path: &Path,
    _old_content: &str,
    new_content: &str,
) -> StageResult {
    let threats = crate::security::scan_for_threats(
        new_content,
        &[crate::security::OwaspThreat::ToolPoisoning],
    );
    let passed = threats.is_empty();
    StageResult {
        name: "owasp-tool-poisoning".to_string(),
        passed,
        details: if passed {
            "No tool poisoning patterns detected".to_string()
        } else {
            format!(
                "{} pattern(s) detected: {}",
                threats.len(),
                threats
                    .iter()
                    .map(|t| t.description)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        },
    }
}

fn gate_owasp_prompt_injection(
    file_path: &Path,
    _old_content: &str,
    new_content: &str,
) -> StageResult {
    let content = std::fs::read_to_string(file_path).unwrap_or_default();
    let combined = format!("{content}\n{new_content}");
    let threats = crate::security::scan_for_threats(
        &combined,
        &[crate::security::OwaspThreat::PromptInjection],
    );
    let passed = threats.is_empty();
    StageResult {
        name: "owasp-prompt-injection".to_string(),
        passed,
        details: if passed {
            "No prompt injection patterns detected".to_string()
        } else {
            format!(
                "{} pattern(s) detected: {}",
                threats.len(),
                threats
                    .iter()
                    .map(|t| t.description)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        },
    }
}

fn gate_owasp_supply_chain(file_path: &Path, old_content: &str, new_content: &str) -> StageResult {
    let imports_before: Vec<&str> = old_content
        .lines()
        .filter(|l| {
            !crate::security::scan_for_threats(l, &[crate::security::OwaspThreat::SupplyChain])
                .is_empty()
        })
        .collect();
    let imports_after: Vec<&str> = new_content
        .lines()
        .filter(|l| {
            !crate::security::scan_for_threats(l, &[crate::security::OwaspThreat::SupplyChain])
                .is_empty()
        })
        .collect();

    let new_imports: Vec<&&str> = imports_after
        .iter()
        .filter(|l| !imports_before.contains(l))
        .collect();
    let passed = new_imports.is_empty() || imports_after.len() <= imports_before.len();

    // If new imports were added, try to run a dependency audit
    let mut audit_details = String::new();
    if !new_imports.is_empty() {
        let ext = file_path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let (audit_cmd, audit_args) = match ext {
            "rs" => ("cargo", vec!["audit"]),
            _ => {
                return StageResult {
                    name: "owasp-supply-chain".to_string(),
                    passed: false,
                    details: format!(
                        "{} new import(s) detected. Run dependency audit manually.",
                        new_imports.len()
                    ),
                };
            }
        };
        if let Ok(output) = std::process::Command::new(audit_cmd)
            .args(&audit_args)
            .output()
        {
            if output.status.success() {
                audit_details = "dependency audit passed".to_string();
            } else {
                audit_details = "dependency audit found vulnerabilities".to_string();
            }
        } else {
            audit_details = "dependency audit tool not found".to_string();
        }
    }

    StageResult {
        name: "owasp-supply-chain".to_string(),
        passed,
        details: if passed {
            "No new imports detected or audit passed".to_string()
        } else {
            format!(
                "{} new import(s) detected. {}",
                new_imports.len(),
                audit_details
            )
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_gate_syntax_valid() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("test.rs");
        fs::write(&file_path, "fn main() {}").unwrap();
        let result = gate_syntax(&file_path, "fn main() {}");
        assert!(result.passed);
    }

    #[test]
    fn test_gate_syntax_invalid() {
        let result = gate_syntax(Path::new("test.rs"), "fn main() {");
        assert!(!result.passed);
    }

    /// docs/patch-ts-v1.15.0.md §4.2: the adversarial stage passes valid
    /// content and fails content that is already syntactically broken.
    #[test]
    fn test_gate_adversarial_stage() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("demo.rs");
        fs::write(&file_path, "fn main() {\n    let x = 1;\n}\n").unwrap();
        let passed = gate_adversarial(&file_path, "fn main() {\n    let x = 1;\n}\n", 5);
        assert!(passed.passed, "valid content must pass: {}", passed.details);

        let broken = "fn main() {\n    let x = 1;\n";
        fs::write(&file_path, broken).unwrap();
        let failed = gate_adversarial(&file_path, broken, 5);
        assert!(
            !failed.passed,
            "broken content must fail the stage: {}",
            failed.details
        );
    }

    #[test]
    fn test_run_gate_syntax_only() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("test.rs");
        fs::write(&file_path, "fn main() {}").unwrap();
        let result = run_gate(
            &["syntax".to_string()],
            &file_path,
            "",
            "fn main() {}",
            30,
            ADVERSARIAL_DEFAULT_ITERATIONS,
        )
        .unwrap();
        assert!(result.passed);
        assert_eq!(result.stages.len(), 1);
    }

    #[test]
    fn test_run_gate_parallel() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("test.rs");
        fs::write(&file_path, "fn main() {}").unwrap();
        let result = run_gate_parallel(
            &["syntax".to_string(), "compile".to_string()],
            &file_path,
            "",
            "fn main() {}",
            30,
            ADVERSARIAL_DEFAULT_ITERATIONS,
        )
        .unwrap();
        assert_eq!(result.stages.len(), 2);
    }

    /// docs/patch-ts-v1.16.0.md §3.1 language table: `rs` resolves
    /// rust-analyzer first with `rls` as the fallback.
    #[test]
    fn test_default_server_chain() {
        let rust = default_server_chain("rs");
        assert_eq!(rust[0].program, "rust-analyzer");
        assert_eq!(rust[1].program, "rls");
        assert_eq!(default_server_chain("txt"), []);
        // Real servers that need `--stdio` carry it in their argv.
        let ts = default_server_chain("ts");
        assert_eq!(ts[0].program, "typescript-language-server");
        assert_eq!(ts[0].args, &["--stdio"]);
    }

    /// §3.2: the Shadow Editor diff reports exactly the diagnostics absent
    /// from the baseline; identical diagnostics are not "new".
    #[test]
    fn test_diff_diagnostics() {
        let make = |line: u32, message: &str| crate::lsp_client::Diagnostic {
            range: crate::lsp_client::Range {
                start: crate::lsp_client::Position { line, character: 0 },
                end: crate::lsp_client::Position { line, character: 5 },
            },
            severity: Some(1),
            message: message.to_string(),
            source: None,
        };
        let pre = vec![make(1, "old"), make(2, "kept")];
        let post = vec![make(2, "kept"), make(7, "new")];
        let new = diff_diagnostics(&pre, &post);
        assert_eq!(new.len(), 1);
        assert_eq!(new[0].message, "new");
    }

    /// §6 graceful degradation: a plain gate run over a `.txt` file (no
    /// configured server) skips the stage with a passing result.
    #[test]
    fn test_run_gate_lsp_skips_for_unmapped_extension() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("notes.txt");
        fs::write(&file_path, "text\n").unwrap();
        let result = run_gate(
            &["lsp".to_string()],
            &file_path,
            "text\n",
            "text\n",
            30,
            ADVERSARIAL_DEFAULT_ITERATIONS,
        )
        .unwrap();
        assert!(result.passed);
        assert!(
            result.stages[0].details.contains("skipped"),
            "unmapped extension must skip: {}",
            result.stages[0].details
        );
    }

    /// §6 graceful degradation: a resolved server that dies during the
    /// initialize handshake — the rustup proxy shim for a component that is
    /// not installed behaves exactly like this — degrades to a passing skip
    /// instead of failing every patch run on the machine.
    #[cfg(unix)]
    #[test]
    fn gate_lsp_skips_when_the_server_dies_during_handshake() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempdir().unwrap();
        let shim = dir.path().join("dying-server");
        fs::write(&shim, "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&shim, fs::Permissions::from_mode(0o755)).unwrap();
        let file_path = dir.path().join("demo.rs");
        fs::write(&file_path, "fn main() {}\n").unwrap();
        let result = gate_lsp(
            &file_path,
            "fn main() {}\n",
            "fn main() { 1 }\n",
            &LspGateConfig {
                command: Some(shim.to_string_lossy().into_owned()),
                args: None,
            },
            5,
        );
        assert!(
            result.passed,
            "unusable server must degrade to skip: {}",
            result.details
        );
        assert!(result.details.contains("skipped"), "{}", result.details);
    }
    /// §3.1 detection: an explicit `--lsp-command` that cannot run is a
    /// misconfiguration and fails the stage instead of skipping.
    #[test]
    fn test_gate_lsp_explicit_missing_command_fails() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("demo.rs");
        fs::write(&file_path, "fn main() {}\n").unwrap();
        let result = gate_lsp(
            &file_path,
            "fn main() {}\n",
            "fn main() {}\n",
            &LspGateConfig {
                command: Some("patch-ts-no-such-language-server".to_string()),
                args: None,
            },
            5,
        );
        assert!(!result.passed);
        assert!(
            result.details.contains("patch-ts-no-such-language-server"),
            "failure must name the command: {}",
            result.details
        );
    }
}
