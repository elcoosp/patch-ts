//! Predictive context engine: minimal, high-value agent context.
//!
//! README "Upcoming (post-v1.18)" row: *Predictive context engine —
//! `patch-ts context` for minimal, high-value agent context*. The engine
//! assembles a token-budgeted bundle for one target location: the enclosing
//! entity snippet (via the [`Language`](crate::ast::Language) trait),
//! callers of that entity from the persistent project index
//! ([`crate::knowledge`]), and surrounding source lines ranked by
//! character entropy weighted by proximity to the target.

use crate::ast::Language;
use crate::knowledge::KnowledgeGraph;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;

/// Default cap on emitted context lines when no token budget is given.
const DEFAULT_MAX_LINES: usize = 16;

/// Cap on reported callers so the bundle stays minimal.
const MAX_CALLERS: usize = 8;

/// One ranked source line of context.
#[derive(Debug, Clone, Serialize)]
pub struct ContextLine {
    /// 1-based line number in the source file.
    pub line: usize,
    /// Verbatim line text (without the trailing newline).
    pub text: String,
    /// Information score (entropy × proximity), higher is more valuable.
    pub score: f64,
}

/// One call site of the target entity, resolved from the project index.
#[derive(Debug, Clone, Serialize)]
pub struct CallerRef {
    /// File containing the call site.
    pub file: String,
    /// 1-based line of the call site.
    pub line: usize,
}

/// The complete context bundle emitted for one target location.
#[derive(Debug, Clone, Serialize)]
pub struct ContextBundle {
    /// File label as requested on the command line.
    pub file: String,
    /// 1-based anchor line, when a line or symbol anchored the request.
    pub target_line: Option<usize>,
    /// Name of the enclosing (or explicitly requested) entity, when known.
    pub enclosing_entity: Option<String>,
    /// Verbatim text of the entity, when known.
    pub entity_snippet: Option<String>,
    /// Entropy-ranked surrounding lines, in source order.
    pub context_lines: Vec<ContextLine>,
    /// Call sites of the entity from the persistent index, self-edges removed.
    pub callers: Vec<CallerRef>,
    /// Estimated token count of the emitted bundle (chars/4 heuristic).
    pub token_estimate: usize,
}

/// Estimate the token count of `text` with the same chars/4 heuristic the
/// recall engine uses for its token budget.
#[must_use]
pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(4)
}

/// Shannon entropy of the character distribution of `line`, normalised to a
/// rough [0, 1] range; blank lines score 0.
fn line_information(line: &str) -> f64 {
    let mut counts: HashMap<char, usize> = HashMap::new();
    let mut total = 0usize;
    for ch in line.chars() {
        if !ch.is_whitespace() {
            *counts.entry(ch).or_insert(0) += 1;
            total += 1;
        }
    }
    if total == 0 {
        return 0.0;
    }
    let total_f = f64::from(u32::try_from(total).unwrap_or(u32::MAX));
    let entropy: f64 = counts
        .values()
        .map(|count| {
            let p = f64::from(u32::try_from(*count).unwrap_or(u32::MAX)) / total_f;
            -p * p.log2()
        })
        .sum();
    entropy / 8.0
}

/// Byte offset of the start of `line` (1-based); clamped to the source end.
/// Splits on `\n` (not `lines()`) so CRLF offsets stay correct.
fn byte_offset_of_line(source: &str, line: usize) -> usize {
    let mut offset = 0;
    for (i, src_line) in source.split('\n').enumerate() {
        if i + 1 == line {
            return offset;
        }
        offset += src_line.len() + 1;
    }
    offset.min(source.len())
}

/// 1-based line number containing `byte_offset`.
fn line_of_byte_offset(source: &str, byte_offset: usize) -> usize {
    let offset = byte_offset.min(source.len());
    source[..offset].matches('\n').count() + 1
}

fn proximity_weight(distance: usize) -> f64 {
    1.0 / f64::from(u32::try_from(distance.saturating_add(1)).unwrap_or(u32::MAX))
}

/// Normalise a path label so self-edges between `--file lib.rs` and index
/// entries stored as `./lib.rs` can be detected.
fn normalize_label(label: &str) -> String {
    label.trim_start_matches("./").to_string()
}

/// The entity resolved for the anchor, when any.
struct ResolvedEntity {
    name: Option<String>,
    snippet: Option<String>,
    start_line: Option<usize>,
}

/// Resolve the anchor entity: by name when `symbol` is given (via
/// `find_symbol_node`), else the entity containing the anchor line (via
/// `find_all_entities`).
fn resolve_entity(
    source: &str,
    parsed: &crate::ast::ParseResult,
    lang: &dyn Language,
    symbol: Option<&str>,
    anchor_line: Option<usize>,
) -> ResolvedEntity {
    let mut resolved = ResolvedEntity {
        name: None,
        snippet: None,
        start_line: None,
    };
    if let Some(name) = symbol
        && let Some((start, end)) = lang.find_symbol_node(parsed, name)
    {
        let end = end.min(source.len());
        let start = start.min(end);
        resolved.snippet = Some(source[start..end].to_string());
        resolved.start_line = Some(line_of_byte_offset(source, start));
        resolved.name = Some(name.to_string());
        return resolved;
    }
    if let Some(anchor) = anchor_line {
        let offset = byte_offset_of_line(source, anchor);
        let entities = lang.find_all_entities(parsed);
        let containing = entities
            .iter()
            .find(|entity| entity.start_byte <= offset && offset <= entity.end_byte)
            .map(|entity| {
                (
                    entity.name.clone(),
                    source
                        .get(entity.start_byte..entity.end_byte)
                        .unwrap_or_default()
                        .to_string(),
                    line_of_byte_offset(source, entity.start_byte),
                )
            });
        if let Some((name, snippet, start_line)) = containing {
            resolved.name = Some(name);
            resolved.snippet = Some(snippet);
            resolved.start_line = Some(start_line);
        }
    }
    resolved
}

/// Apply the token budget to the entity snippet: kept whole when it fits,
/// truncated when it alone would exceed the budget.
fn budget_snippet(
    snippet: Option<String>,
    budget_used: &mut usize,
    max_chars: usize,
    budgeted: bool,
) -> Option<String> {
    let snippet = snippet?;
    let cost = estimate_tokens(&snippet) * 4;
    if cost <= max_chars {
        *budget_used += cost;
        return Some(snippet);
    }
    if !budgeted {
        return Some(snippet);
    }
    let cut = snippet
        .char_indices()
        .nth(max_chars.saturating_sub(*budget_used))
        .map_or(snippet.len(), |(idx, _)| idx);
    *budget_used = max_chars;
    Some(snippet[..cut].to_string())
}

/// Resolve callers of `name` from the knowledge graph, dropping self-edges,
/// capped by [`MAX_CALLERS`] and the token budget.
fn collect_callers(
    kg: &KnowledgeGraph,
    name: &str,
    file_label: &str,
    self_line: Option<usize>,
    budget_used: &mut usize,
    max_chars: usize,
) -> Vec<CallerRef> {
    let entity_file = normalize_label(file_label);
    let mut callers: Vec<CallerRef> = Vec::new();
    for edge in kg.callers_of(name) {
        if callers.len() >= MAX_CALLERS {
            break;
        }
        if normalize_label(&edge.caller_file) == entity_file && Some(edge.caller_line) == self_line
        {
            continue; // the definition line is not a caller
        }
        let cost = (edge.caller_file.len() + 24).div_ceil(4) * 4;
        if *budget_used + cost > max_chars {
            break;
        }
        *budget_used += cost;
        callers.push(CallerRef {
            file: edge.caller_file.clone(),
            line: edge.caller_line,
        });
    }
    callers
}

/// Rank all non-blank lines (except the anchor) by entropy × proximity,
/// highest score first.
fn rank_lines(source: &str, anchor: usize) -> Vec<ContextLine> {
    let mut ranked: Vec<ContextLine> = Vec::new();
    for (i, text) in source.lines().enumerate() {
        let line_no = i + 1;
        if line_no == anchor {
            continue; // the anchor is already covered by the snippet
        }
        let information = line_information(text);
        if information <= 0.0 {
            continue;
        }
        let distance = line_no.abs_diff(anchor);
        let score = information * proximity_weight(distance);
        ranked.push(ContextLine {
            line: line_no,
            text: text.to_string(),
            score,
        });
    }
    ranked.sort_by(|a, b| b.score.total_cmp(&a.score));
    ranked
}

/// Take ranked lines in score order while they fit the budget, then restore
/// source order.
fn take_lines(
    ranked: Vec<ContextLine>,
    budget_used: &mut usize,
    max_chars: usize,
) -> Vec<ContextLine> {
    let mut taken: Vec<ContextLine> = Vec::new();
    for candidate in ranked {
        if taken.len() >= DEFAULT_MAX_LINES {
            break;
        }
        let cost = (candidate.text.len() + 32).div_ceil(4) * 4;
        if *budget_used + cost > max_chars {
            break;
        }
        *budget_used += cost;
        taken.push(candidate);
    }
    taken.sort_by_key(|l| l.line);
    taken
}

/// Assemble the context bundle for one target location.
///
/// The anchor is `symbol` when given, else `line`. The enclosing entity is
/// resolved through the [`Language`] trait (`find_all_entities` /
/// `find_symbol_node`); callers come from the persistent
/// [`KnowledgeGraph`]. When `max_tokens` is set, items are added in
/// priority order (entity snippet → callers → ranked lines) while they fit
/// the budget.
#[must_use]
pub fn build_context(
    source: &str,
    file_label: &str,
    line: Option<usize>,
    symbol: Option<&str>,
    max_tokens: Option<usize>,
    lang: &mut dyn Language,
    kg: &KnowledgeGraph,
) -> ContextBundle {
    let parsed = lang.parse(source);
    let max_chars = max_tokens.map_or(usize::MAX, |tokens| tokens.saturating_mul(4));

    let resolved = resolve_entity(source, &parsed, lang, symbol, line);
    let anchor_line = line.or(resolved.start_line);

    let mut budget_used = 0usize;
    let entity_snippet = budget_snippet(
        resolved.snippet,
        &mut budget_used,
        max_chars,
        max_tokens.is_some(),
    );
    let callers = resolved.name.as_deref().map_or_else(Vec::new, |name| {
        collect_callers(
            kg,
            name,
            file_label,
            resolved.start_line,
            &mut budget_used,
            max_chars,
        )
    });
    let context_lines = take_lines(
        rank_lines(source, anchor_line.unwrap_or(1)),
        &mut budget_used,
        max_chars,
    );

    let token_estimate = budget_used.div_ceil(4);
    ContextBundle {
        file: file_label.to_string(),
        target_line: anchor_line,
        enclosing_entity: resolved.name,
        entity_snippet,
        context_lines,
        callers,
        token_estimate,
    }
}

/// Render a human-readable context report.
#[must_use]
pub fn render_human(bundle: &ContextBundle) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    match (&bundle.enclosing_entity, bundle.target_line) {
        (Some(name), Some(line)) => {
            let _ = writeln!(
                out,
                "Context for {} (entity: {name}, line {line})",
                bundle.file
            );
        }
        (Some(name), None) => {
            let _ = writeln!(out, "Context for {} (entity: {name})", bundle.file);
        }
        (None, Some(line)) => {
            let _ = writeln!(out, "Context for {} (line {line})", bundle.file);
        }
        (None, None) => {
            let _ = writeln!(out, "Context for {}", bundle.file);
        }
    }
    if let Some(snippet) = &bundle.entity_snippet {
        let _ = writeln!(out, "--- entity ---\n{snippet}");
    }
    if !bundle.context_lines.is_empty() {
        let _ = writeln!(out, "--- surrounding lines ---");
        for context_line in &bundle.context_lines {
            let _ = writeln!(out, "{:>4} | {}", context_line.line, context_line.text);
        }
    }
    if !bundle.callers.is_empty() {
        let _ = writeln!(out, "--- callers ---");
        for caller in &bundle.callers {
            let _ = writeln!(out, "  {}:{}", caller.file, caller.line);
        }
    }
    let _ = writeln!(out, "(~{} tokens)", bundle.token_estimate);
    out
}

/// Convenience wrapper used by the CLI: read the file, detect the language,
/// resolve the persistent index and build the bundle.
///
/// # Errors
///
/// Returns an error when the file cannot be read, the language is unknown,
/// or the persistent index cannot be resolved.
pub fn context_for_file(
    file: &Path,
    line: Option<usize>,
    symbol: Option<&str>,
    max_tokens: Option<usize>,
) -> anyhow::Result<ContextBundle> {
    let source = std::fs::read_to_string(file)
        .map_err(|e| anyhow::anyhow!("cannot read {}: {e}", file.display()))?;
    let mut lang = crate::ast::detect_language(file)?;
    let (kg, _meta) = crate::knowledge::load_or_build(Path::new("."), false)?;
    let label = file.to_string_lossy().to_string();
    Ok(build_context(
        &source,
        &label,
        line,
        symbol,
        max_tokens,
        lang.as_mut(),
        &kg,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::RustLanguage;

    const SRC: &str =
        "// lib root\nfn target_fn() -> u32 {\n    let value = 41;\n    value + 1\n}\n";

    fn kg_with_caller() -> KnowledgeGraph {
        let mut kg = KnowledgeGraph::new();
        kg.call_edges.push(crate::knowledge::CallEdge {
            caller_file: "./lib.rs".to_string(),
            caller_line: 7,
            callee: "target_fn".to_string(),
        });
        kg
    }

    #[test]
    fn test_build_context_resolves_entity_by_line() {
        let mut lang = RustLanguage::new();
        let kg = kg_with_caller();
        let bundle = build_context(SRC, "lib.rs", Some(3), None, None, &mut lang, &kg);
        assert_eq!(bundle.enclosing_entity.as_deref(), Some("target_fn"));
        assert!(
            bundle
                .entity_snippet
                .as_deref()
                .unwrap_or("")
                .contains("value + 1")
        );
        assert_eq!(bundle.target_line, Some(3));
        assert_eq!(bundle.callers.len(), 1);
        assert_eq!(bundle.callers[0].line, 7);
    }

    #[test]
    fn test_build_context_symbol_mode() {
        let mut lang = RustLanguage::new();
        let kg = KnowledgeGraph::new();
        let bundle = build_context(SRC, "lib.rs", None, Some("target_fn"), None, &mut lang, &kg);
        assert_eq!(bundle.enclosing_entity.as_deref(), Some("target_fn"));
        assert_eq!(bundle.target_line, Some(2));
        assert!(
            bundle
                .entity_snippet
                .as_deref()
                .unwrap_or("")
                .contains("let value")
        );
    }

    #[test]
    fn test_budget_trims_lines() {
        let mut lang = RustLanguage::new();
        let kg = KnowledgeGraph::new();
        let wide = SRC.repeat(30);
        let bundle = build_context(&wide, "lib.rs", Some(2), None, Some(50), &mut lang, &kg);
        assert!(
            bundle.token_estimate <= 50,
            "bundle respects the token budget: {}",
            bundle.token_estimate
        );
    }

    #[test]
    fn test_information_scores_code_over_blank() {
        assert!(line_information("let x = compute(a, b);") > 0.0);
        assert_eq!(line_information("   "), 0.0);
    }
}
