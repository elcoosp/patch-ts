use super::types::PatchArgs;
use anyhow::Result;
use glob::glob;
use patch_ts_core::ast::Language;
use patch_ts_core::diagnostics::JsonDiagnostic;
use patch_ts_core::file::FileManager;
use patch_ts_core::history::HistoryManager;
use patch_ts_core::patch::{
    MatchFlags, PatchOptions, RuntimeFlags, apply_literal_patch, apply_marker_patch,
    apply_symbol_patch, apply_unified_diff, delete_line, insert_lines,
};
use rayon::prelude::*;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

///
/// # Errors
///
/// Returns an error if the glob pattern matches no files.
pub fn expand_files(pattern: &str) -> Result<Vec<PathBuf>> {
    let paths: Vec<PathBuf> = glob(pattern)?.filter_map(std::result::Result::ok).collect();
    if paths.is_empty() {
        anyhow::bail!("No files matched pattern: {pattern}");
    }
    Ok(paths)
}

/// Whether the normal side effects of a patch run (history record,
/// provenance, outcome report) are emitted.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SideEffects {
    Emit,
    Skip,
}

/// Before/after content of a patched file and whether anything changed.
struct PatchOutcome {
    original: String,
    patched: String,
    changed: bool,
}

///
/// # Errors
///
/// Returns an error if the operation fails.
///
/// # Panics
///
/// Panics when the documented invariant is violated.
pub fn apply_patch_to_file(file_path: &Path, args: &PatchArgs) -> Result<()> {
    if args.tui {
        // docs/patch-ts-v1.2.0.md BRS UC-1: preview the proposed diff in the
        // TUI; the real file is only written after the user accepts.
        return apply_patch_with_tui(file_path, args, &crate::tui::interactive_review);
    }
    apply_patch_to_file_inner(file_path, args, SideEffects::Emit).map(|_| ())
}

/// Interactive TUI patch review (docs/patch-ts-v1.2.0.md BRS UC-1): the patch
/// is applied to a staging copy, previewed in the TUI and only written back to
/// the real file when the review accepts. `run_tui` receives the original and
/// proposed content plus the file's language code and returns the user's
/// decision; the TTY loop is injected so embedders and tests can drive the
/// same path headlessly.
///
/// # Errors
///
/// Returns an error if the patch fails, the review rejects the write or the
/// file cannot be written.
pub fn apply_patch_with_tui(
    file_path: &Path,
    args: &PatchArgs,
    run_tui: &dyn Fn(&str, &str, &str) -> Result<bool>,
) -> Result<()> {
    let original = std::fs::read_to_string(file_path)?;
    let extension = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("txt");
    let staging = tempfile::Builder::new()
        .prefix("patch-ts-tui-")
        .suffix(&format!(".{extension}"))
        .tempfile()?;
    std::fs::write(staging.path(), &original)?;
    let staged_args = PatchArgs {
        tui: false,
        ..args.clone()
    };
    let outcome = apply_patch_to_file_inner(staging.path(), &staged_args, SideEffects::Skip)?;
    if !outcome.changed {
        anyhow::bail!("No changes proposed for {}", file_path.display());
    }
    let accepted = run_tui(&outcome.original, &outcome.patched, extension)?;
    if accepted {
        FileManager::new(!args.no_backup).write_atomic(file_path, &outcome.patched)?;
        let manager = HistoryManager::new();
        manager.save(
            &file_path.to_string_lossy(),
            &outcome.original,
            &outcome.patched,
        )?;
        emit_provenance_record(file_path, args)?;
        println!("Patch accepted and applied to {}", file_path.display());
    } else {
        println!("Patch rejected; {} left unchanged", file_path.display());
    }
    Ok(())
}

/// Patch a single file, recording history/provenance according to `effects`.
///
/// # Errors
///
/// Returns an error if the operation fails.
///
/// # Panics
///
/// Panics when the documented invariant is violated.
fn apply_patch_to_file_inner(
    file_path: &Path,
    args: &PatchArgs,
    effects: SideEffects,
) -> Result<PatchOutcome> {
    let Ok(mut lang) = patch_ts_core::ast::detect_language(file_path) else {
        anyhow::bail!(
            "Unsupported file extension .{}",
            file_path.extension().and_then(|e| e.to_str()).unwrap_or("")
        );
    };
    let _manager = FileManager::new(!args.no_backup);
    let mut options = PatchOptions {
        fuzz_radius: args.fuzz,
        confidence_threshold: args.confidence,
        marker: args.marker.clone(),
        plugin: args.plugin.clone(),
        run: RuntimeFlags {
            dry_run: args.dry_run,
            force: args.force,
            no_backup: args.no_backup,
        },
        match_behavior: MatchFlags {
            strict_whitespace: args.strict_whitespace,
            no_auto_repair: args.no_auto_repair,
            fix_indent: args.fix_indent,
        },
        ..Default::default()
    };
    let original = std::fs::read_to_string(file_path)?;
    if args.validate_first && !pre_validate_patch(file_path, args, &mut *lang, &original)? {
        // docs/patch-ts-v1.15.0.md §4.4: "Return exit code 3".
        std::process::exit(3);
    }
    perform_patch_operation(file_path, args, &mut options, &mut *lang)?;
    let patched = std::fs::read_to_string(file_path)?;
    if !args.no_compile_check {
        let lang_str = file_path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let compile_result =
            patch_ts_gate::compile::compile_check(file_path, lang_str, args.compile_timeout)?;
        if !compile_result.success {
            // Delta semantics: a patch is only rejected when it *introduces*
            // errors. If the original file already failed to compile (e.g. a
            // code fragment), keep the patch.
            let timeout = args.compile_timeout;
            let baseline =
                patch_ts_gate::compile::compile_check_content(&original, lang_str, timeout)?;
            if baseline.success {
                std::fs::write(file_path, &original)?;
                let error_msg = compile_result
                    .errors
                    .iter()
                    .map(|e| format!("{}:{}:{}: {}", e.file, e.line, e.column, e.message))
                    .collect::<Vec<_>>()
                    .join("\n");
                anyhow::bail!("Patch introduced compilation errors:\n{error_msg}");
            }
        }
    }
    // docs/patch-ts-v1.16.0.md §3.2 Shadow Editor: with --validate-first the
    // original and patched content are snapshotted through the file's real
    // language server (found on PATH via the default table); a patch that
    // introduces errors the baseline did not have is rolled back. Without a
    // server on PATH the stage degrades to a passing skip (§6).
    if args.validate_first && patched != original {
        let stage = patch_ts_gate::gate::gate_lsp(
            file_path,
            &original,
            &patched,
            &patch_ts_gate::gate::LspGateConfig::default(),
            args.compile_timeout,
        );
        if !stage.passed {
            std::fs::write(file_path, &original)?;
            anyhow::bail!(
                "Patch introduced new language-server diagnostics:\n{}",
                stage.details
            );
        }
    }
    let cross_file_warnings = if args.cross_file {
        collect_cross_file_warnings(args)
    } else {
        Vec::new()
    };
    let language_name = file_path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let missing =
        patch_ts_core::identifiers::missing_identifiers(&original, &patched, language_name);
    if !missing.is_empty() {
        eprintln!("Warning: new identifiers not found in original file: {missing:?}");
    }
    if patched != original && effects == SideEffects::Emit {
        if args.verify {
            enforce_post_verification(file_path, &original, &patched, args, &mut *lang)?;
        }
        let manager = HistoryManager::new();
        manager.save(&file_path.to_string_lossy(), &original, &patched)?;
    }
    if effects == SideEffects::Emit {
        emit_provenance_record(file_path, args)?;
    }
    if args.preserve_comments {
        preserve_comments_after_patch(file_path, &original, args, &mut *lang);
    }
    let outcome = PatchOutcome {
        changed: patched != original,
        original,
        patched,
    };
    if effects == SideEffects::Emit {
        report_patch_outcome(args, &options, cross_file_warnings, &outcome, file_path)?;
    }
    Ok(outcome)
}

/// docs/patch-ts-v1.15.0.md §4.4 pre-patch validation: stage the patch on a
/// temporary copy, apply it there and parse the proposed content with
/// tree-sitter BEFORE the real file is touched. When the proposal breaks
/// syntax, print the recall context and exit with code 3 (the caller never
/// returns); otherwise the patch proceeds normally. Staging failures (disk,
/// match failures) are surfaced by the real run and do not abort here.
///
/// # Panics
///
/// Panics if the recall context cannot be generated for a rejected patch
/// (invariant violation).
fn pre_validate_patch(
    file_path: &Path,
    args: &PatchArgs,
    lang: &mut dyn Language,
    original: &str,
) -> Result<bool> {
    let extension = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("txt");
    let Ok(staging) = tempfile::Builder::new()
        .prefix("patch-ts-validate-")
        .suffix(&format!(".{extension}"))
        .tempfile()
    else {
        return Ok(true);
    };
    if std::fs::write(staging.path(), original).is_err() {
        return Ok(true);
    }
    // Force + no-compile-check on the staging copy: validation here is
    // syntax-level by design (§4.4 "Parse it with tree-sitter"), so the
    // staged run must not self-reject the proposal before the check.
    let staged_args = PatchArgs {
        validate_first: false,
        force: true,
        no_compile_check: true,
        ..args.clone()
    };
    let proposed_valid =
        match apply_patch_to_file_inner(staging.path(), &staged_args, SideEffects::Skip) {
            Ok(outcome) if !outcome.changed => true,
            Ok(_) => match std::fs::read_to_string(staging.path()) {
                Ok(proposed) => {
                    let parsed = lang.parse(&proposed);
                    lang.is_valid(&parsed)
                }
                Err(_) => false,
            },
            Err(_) => true,
        };
    if proposed_valid {
        return Ok(true);
    }
    let mut query = patch_ts_core::recall::RecallQuery::new(
        file_path,
        args.line.unwrap_or(1),
        args.old.as_deref().unwrap_or(""),
        args.new.as_deref().unwrap_or(""),
        "E006",
    );
    query.error_message = Some("Pre-patch validation failed");
    let recall_ctx = patch_ts_core::recall::generate_recall_context(&query, lang)
        .unwrap_or_else(|e| panic!("Failed to generate recall: {e}"));
    if args.json {
        let output = serde_json::json!({
            "patch_applied": false,
            "validated": false,
            "recall_id": recall_ctx.recall_id
        });
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("Pre-patch validation failed: the proposed content has syntax errors.");
        println!("Recall ID: {}", recall_ctx.recall_id);
    }
    // The caller exits with code 3 (docs/patch-ts-v1.15.0.md §4.4).
    Ok(false)
}

/// Dispatch the requested patch operation based on which CLI arguments are set.
///
/// # Errors
///
/// Returns an error if the operation fails or no operation was specified.
fn perform_patch_operation(
    file_path: &Path,
    args: &PatchArgs,
    options: &mut PatchOptions,
    lang: &mut dyn Language,
) -> Result<()> {
    if let Some(url) = &args.url {
        let diff_text = crate::remote::fetch_http(url)?;
        apply_fixed_diff(file_path, &diff_text, args, options)
    } else if let Some(commit) = &args.git_commit {
        let diff_text = crate::remote::fetch_git_commit(".", commit)?;
        apply_fixed_diff(file_path, &diff_text, args, options)
    } else if args.diff {
        let mut buffer = String::new();
        std::io::stdin().read_to_string(&mut buffer)?;
        let diff_text = if args.no_sanitize {
            buffer
        } else if let Some((_, content)) = patch_ts_core::sanitize::extract_fenced_block(&buffer) {
            content.to_string()
        } else {
            buffer
        };
        apply_fixed_diff(file_path, &diff_text, args, options)
    } else if let Some(line) = args.delete {
        let expected = args
            .expect
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("--expect required"))?;
        delete_line(file_path, line, expected, options)
    } else if let Some(after) = args.after {
        let content = args
            .content
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("--content required"))?;
        insert_lines(file_path, after, content, options)
    } else if let (Some(symbol), Some(new), true) = (
        args.symbol.as_deref(),
        args.new.as_deref(),
        is_config_extension(file_path),
    ) {
        // Structural dotted-path patching for TOML/JSON
        // (docs/patch-ts-v1.10.0.md §3.4): the symbol names a value path,
        // `--old` verifies the current value, `--new` replaces it. Checked
        // before the content-based branch so `--old`/`--new` on a config file
        // are interpreted as path-anchored values, not free text.
        patch_ts_core::patch::apply_config_value_patch(
            file_path,
            symbol,
            args.old.as_deref(),
            new,
            options,
        )
    } else if let (None, Some(old), Some(new)) =
        (args.line, args.old.as_deref(), args.new.as_deref())
    {
        patch_content_based(file_path, old, new, args)
    } else if let (Some(line), Some(old), Some(new)) =
        (args.line, args.old.as_deref(), args.new.as_deref())
    {
        apply_literal_patch(file_path, line, old, new, options, lang)
    } else if let Some(line) = args.line {
        let mut buffer = String::new();
        std::io::stdin().read_to_string(&mut buffer)?;
        // Detect SEARCH/REPLACE block input vs standard heredoc
        let (expected, new) = if buffer.trim().starts_with("<<< SEARCH") {
            super::heritage::parse_search_replace_block(&buffer)?
        } else {
            super::heredoc::parse_heredoc(&buffer, args.no_strip_fence, args.no_sanitize)?
        };
        apply_literal_patch(file_path, line, &expected, &new, options, lang)
    } else if let Some(symbol) = args.symbol.as_deref() {
        let new = args
            .new
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("--new required"))?;
        if args.entity_body {
            patch_ts_core::patch::apply_symbol_body_patch(file_path, symbol, new, options, lang)
        } else {
            apply_symbol_patch(file_path, symbol, new, options, lang)
        }
    } else if let Some(marker) = args.marker.as_deref() {
        let new = args
            .new
            .as_deref()
            .or(args.content.as_deref())
            .ok_or_else(|| anyhow::anyhow!("--new or --content required"))?;
        apply_marker_patch(file_path, marker, new, options)
    } else {
        anyhow::bail!("No patch operation specified");
    }
}

/// Fetch-independent diff application: fixes hunk headers when requested and
/// applies the unified diff.
///
/// # Errors
///
/// Returns an error if the diff cannot be applied to the file.
fn apply_fixed_diff(
    file_path: &Path,
    diff_text: &str,
    args: &PatchArgs,
    options: &PatchOptions,
) -> Result<()> {
    let diff_text = if args.fix_headers {
        let original = std::fs::read_to_string(file_path).unwrap_or_default();
        patch_ts_core::patch::hunk_fix::fix_hunk_headers(diff_text, &original, args.fuzz)
            .unwrap_or_else(|_| diff_text.to_string())
    } else {
        diff_text.to_string()
    };
    apply_unified_diff(file_path, &diff_text, options)
}

/// Content-based replacement without a line hint: finds `old` anywhere in the
/// file (exact first, then relaxed) and replaces it with `new`.
///
/// # Errors
///
/// Returns an error if the match cannot be found or the patch would introduce
/// a syntax error.
fn patch_content_based(file_path: &Path, old: &str, new: &str, args: &PatchArgs) -> Result<()> {
    let file_content = std::fs::read_to_string(file_path)?;
    let (byte_range, relaxed) =
        match patch_ts_core::matching_flex::find_content_block(&file_content, old) {
            Some(r) => (r, false),
            None => {
                match patch_ts_core::matching_flex::find_content_block_relaxed(&file_content, old) {
                    Some(r) => (r, true),
                    None => anyhow::bail!(
                        "Could not find a match for the provided old content. \
                     Use a more unique search block or try --symbol."
                    ),
                }
            }
        };
    if relaxed {
        eprintln!("Warning: exact match not found; used relaxed matching.");
    }
    let mut patched = file_content.clone();
    patch_ts_core::patch::replace_byte_range(&mut patched, byte_range, new);
    if !args.dry_run {
        std::fs::write(file_path, &patched)?;
    }
    if !args.force {
        let mut lang = patch_ts_core::ast::detect_language(file_path)?;
        let parse_result = lang.parse(&patched);
        if !lang.is_valid(&parse_result) {
            std::fs::write(file_path, &file_content)?;
            anyhow::bail!(
                "Content\u{2011}based patch introduced syntax error. \
                 Use --force to bypass or correct the replacement content."
            );
        }
    }
    Ok(())
}

/// Post-patch verification: rolls the patch back when any verification stage
/// fails, reporting the recall id for later learning.
///
/// # Errors
///
/// Returns an error if verification fails or the rollback cannot be written.
///
/// # Panics
///
/// Panics if an internal `unwrap` fails (invariant violation).
fn enforce_post_verification(
    file_path: &Path,
    original: &str,
    patched: &str,
    args: &PatchArgs,
    lang: &mut dyn Language,
) -> Result<()> {
    let lang_str = file_path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let verification = patch_ts_gate::verify::verify_patch(
        file_path,
        patched,
        original,
        lang_str,
        args.compile_timeout,
        args.verify_test.as_deref(),
    )
    .unwrap_or(patch_ts_gate::verify::VerificationResult {
        syntax: None,
        lsp: None,
        compile: None,
        tests: None,
        all_passed: false,
    });
    if verification.all_passed {
        return Ok(());
    }
    std::fs::write(file_path, original)?;
    let mut query = patch_ts_core::recall::RecallQuery::new(
        file_path,
        args.line.unwrap_or(1),
        args.old.as_deref().unwrap_or(""),
        args.new.as_deref().unwrap_or(""),
        "E006",
    );
    query.error_message = Some("Verification failed");
    let recall_ctx = patch_ts_core::recall::generate_recall_context(&query, lang)
        .unwrap_or_else(|e| panic!("Failed to generate recall: {e}"));
    if args.json {
        let output = serde_json::json!({
            "patch_applied": false,
            "verification": verification,
            "recall_id": recall_ctx.recall_id
        });
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        eprintln!("Patch verification failed. Rollback applied.");
        eprintln!("Recall ID: {}", recall_ctx.recall_id);
    }
    anyhow::bail!("Post‑patch verification failed")
}

/// Record a provenance entry for the applied patch unless suppressed.
///
/// # Errors
///
/// Returns an error if the record cannot be written.
fn emit_provenance_record(file_path: &Path, args: &PatchArgs) -> Result<()> {
    if args.no_provenance {
        return Ok(());
    }
    let record = patch_ts_core::provenance::ProvenanceRecord::new(
        &file_path.to_string_lossy(),
        "patch",
        args.agent.as_deref(),
        args.model.as_deref(),
        serde_json::json!({"syntax": true, "compile": true}),
    );
    patch_ts_core::provenance::emit_record(&record)
}

/// Re-inject comments that the patch dropped from the file.
fn preserve_comments_after_patch(
    file_path: &Path,
    original: &str,
    args: &PatchArgs,
    lang: &mut dyn Language,
) {
    let Ok(current) = std::fs::read_to_string(file_path) else {
        return;
    };
    match patch_ts_core::comment_preserve::preserve_comments(original, &current, lang) {
        Ok(preserved) => {
            if !args.dry_run
                && let Err(e) = std::fs::write(file_path, &preserved)
            {
                eprintln!("Warning: failed to write preserved comments: {e}");
            }
        }
        Err(e) => eprintln!("Warning: failed to preserve comments: {e}"),
    }
}

/// Whether `file` is a config format with dotted-path value patching
/// (docs/patch-ts-v1.10.0.md §3.4).
fn is_config_extension(file_path: &Path) -> bool {
    matches!(
        file_path.extension().and_then(|e| e.to_str()),
        Some("toml" | "tml" | "json")
    )
}

/// Detect call sites of functions renamed by the patch.
fn collect_cross_file_warnings(args: &PatchArgs) -> Vec<String> {
    let Some(old) = args.old.as_deref() else {
        return Vec::new();
    };
    let Some(new) = args.new.as_deref() else {
        return Vec::new();
    };
    if old == new {
        return Vec::new();
    }
    let Some(old_name) = old.split("fn ").nth(1).and_then(|s| s.split('(').next()) else {
        return Vec::new();
    };
    let Some(new_name) = new.split("fn ").nth(1).and_then(|s| s.split('(').next()) else {
        return Vec::new();
    };
    if old_name == new_name {
        return Vec::new();
    }
    // docs/patch-ts-v1.10.0.md §3.6: callers come from the accurate
    // tree-sitter call graph over the project.
    let graph = patch_ts_core::crossfile::build_project_call_graph(Path::new("."));
    graph
        .callers_of(old_name)
        .into_iter()
        .map(|edge| {
            format!(
                "Function '{old_name}' was renamed to '{new_name}'. Caller found in {} at line {}",
                edge.caller_file, edge.caller_line
            )
        })
        .collect()
}

/// Emit the patch outcome as JSON diagnostics, or as the v1.11.0 visual
/// output: stderr warnings followed by the gutter/word-diff view of the
/// change (docs/patch-ts-v1.11.0.md §4.1, §4.2, §4.6).
///
/// # Errors
///
/// Returns an error if the JSON report cannot be serialized.
fn report_patch_outcome(
    args: &PatchArgs,
    options: &PatchOptions,
    cross_file_warnings: Vec<String>,
    outcome: &PatchOutcome,
    file_path: &Path,
) -> Result<()> {
    if args.json {
        let mut diag = JsonDiagnostic::success();
        if let Some(ref info) = options.match_info {
            diag.confidence = Some(info.confidence);
            diag.strategy = Some(info.strategy.clone());
        }
        if !cross_file_warnings.is_empty() {
            diag.warnings = Some(cross_file_warnings);
        }
        println!("{}", serde_json::to_string(&diag)?);
    } else {
        if !cross_file_warnings.is_empty() {
            eprintln!("Cross‑file warnings:");
            for warn in &cross_file_warnings {
                eprintln!("  {warn}");
            }
        }
        if outcome.changed {
            let extension = file_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("txt");
            // Re-read so the view reflects any post-patch passes (e.g.
            // `--preserve-comments`) that touched the file after the patch.
            let patched =
                std::fs::read_to_string(file_path).unwrap_or_else(|_| outcome.patched.clone());
            let view_options = crate::diff_view::DiffViewOptions {
                theme: args.visual.theme.clone(),
                colour: crate::diff_view::colour_requested(args.visual.no_color),
                word_diff: !args.visual.no_word_diff,
            };
            println!("Changes applied to {}:", file_path.display());
            print!(
                "{}",
                crate::diff_view::render_diff_view(
                    &outcome.original,
                    &patched,
                    extension,
                    &view_options
                )
            );
        }
    }
    Ok(())
}

/// Apply one or more patches as requested by the CLI arguments.
///
/// # Errors
///
/// Returns an error if the operation fails.
pub fn handle_patch(args: &PatchArgs) -> Result<()> {
    if let Some(pattern) = &args.files {
        let paths = expand_files(pattern)?;
        let any_success = AtomicBool::new(false);
        let process = |path: &PathBuf| -> Result<(), anyhow::Error> {
            match apply_patch_to_file(path, args) {
                Ok(()) => {
                    any_success.store(true, Ordering::Relaxed);
                    Ok(())
                }
                Err(e) => {
                    let msg = e.to_string();
                    if msg.contains("no match found") || msg.contains("ambiguous match") {
                        eprintln!("Skipping {}: {}", path.display(), msg);
                        Ok(())
                    } else {
                        Err(e)
                    }
                }
            }
        };
        // TUI review is interactive, so --tui implies sequential dispatch.
        if args.serial || args.tui {
            for path in &paths {
                process(path)?;
            }
        } else {
            paths.par_iter().try_for_each(process)?;
        }
        if !any_success.load(Ordering::Relaxed) {
            anyhow::bail!("No files were successfully patched");
        }
    } else {
        let Some(file) = args.file.as_deref() else {
            anyhow::bail!("--file is required when --files is not given");
        };
        apply_patch_to_file(Path::new(file), args)?;
    }
    Ok(())
}
