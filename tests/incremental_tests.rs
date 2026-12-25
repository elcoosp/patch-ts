//! Incremental parsing (`parse_incremental`) tests.
//!
//! Pins docs/patch-ts-v1.10.0.md §3.3: "patch-ts will keep the previous `Tree`
//! after a successful patch and reuse it for subsequent re-parsing … if no old
//! tree is provided, full parse is used." Every re-parse through the
//! incremental path must produce a tree structurally identical to a full
//! re-parse, and the repair engine must keep finding the same fixes.

use patch_ts::ast::{Language, ParseResult, RustLanguage};

fn assert_same_structure(a: &ParseResult, b: &ParseResult) {
    assert_eq!(
        a.structural_signature(),
        b.structural_signature(),
        "incremental parse diverged from full parse"
    );
}

#[test]
fn incremental_reparse_matches_full_parse_after_append() {
    let mut lang = RustLanguage::new();
    let base = "fn main() {\n    let a = 1;\n}\n";
    let old = lang.parse(base);
    let grown = format!("{base}\nfn extra() {{}}\n");
    let incremental = lang.parse_incremental(&grown, &old);
    let full = lang.parse(&grown);
    assert_same_structure(&incremental, &full);
    assert!(lang.is_valid(&incremental));
    assert_eq!(incremental.text(), grown);
}

#[test]
fn incremental_reparse_matches_full_parse_after_midfile_edit() {
    let mut lang = RustLanguage::new();
    let base = "fn first() {\n    let a = 1;\n}\n\nfn second() {\n    let b = 2;\n}\n";
    let old = lang.parse(base);
    let edited = base.replace("let a = 1;", "let a = 42;");
    let incremental = lang.parse_incremental(&edited, &old);
    let full = lang.parse(&edited);
    assert_same_structure(&incremental, &full);
}

#[test]
fn incremental_reparse_with_identical_source_is_stable() {
    let mut lang = RustLanguage::new();
    let source = "fn main() {}\n";
    let old = lang.parse(source);
    let incremental = lang.parse_incremental(source, &old);
    assert_same_structure(&incremental, &old);
}

#[test]
fn incremental_reparse_after_leading_insert_matches_full_parse() {
    // An edit at the very start forces the widest revalidation window; the
    // incremental result must still equal a fresh full parse.
    let mut lang = RustLanguage::new();
    let base = "fn middle() {}\nfn tail() {}\n";
    let old = lang.parse(base);
    let edited = format!("fn head() {{}}\n{base}");
    let incremental = lang.parse_incremental(&edited, &old);
    let full = lang.parse(&edited);
    assert_same_structure(&incremental, &full);
}

#[test]
fn repair_engine_finds_nested_brace_fix_incrementally() {
    // Two missing closing braces: the BFS repair expands candidate states and
    // re-parses each one; with tree reuse every candidate parse goes through
    // `parse_incremental` and must stay correct.
    use patch_ts::repair::search::minimum_cost_repair;
    let mut lang = RustLanguage::new();
    let source = "fn outer() {\n    fn inner() {\n";
    let parse_result = lang.parse(source);
    let errors = lang.find_delimiter_errors(&parse_result);
    assert_ne!(errors, [] as [patch_ts::ast::DelimiterError; 0]);
    let Some((patched, actions, cost)) = minimum_cost_repair(source, &errors, &mut lang, 2, true)
    else {
        panic!("repair should close both braces");
    };
    assert_eq!(cost, 2);
    assert_eq!(actions.len(), 2);
    let check = lang.parse(&patched);
    assert!(
        lang.is_valid(&check),
        "patched source must parse: {patched}"
    );
    assert!(patched.contains("fn inner() {"));
}

#[test]
fn heal_honors_incremental_flag_and_repairs_file() {
    use patch_ts::heal::{HealOptions, Heuristic, heal_file};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("broken.rs");
    std::fs::write(&path, "fn main() {\n    if ready {\n").unwrap();
    let mut lang = RustLanguage::new();
    let options = HealOptions {
        max_cost: 3,
        heuristic: Heuristic::Balanced,
        apply: true,
        incremental: true,
    };
    let result = heal_file(&path, &options, &mut lang).unwrap();
    assert!(result.success, "heal should repair the nested braces");
    let healed = std::fs::read_to_string(&path).unwrap();
    assert!(healed.contains("fn main() {"));
    let verify = lang.parse(&healed);
    assert!(lang.is_valid(&verify), "healed file must parse");
}

#[test]
fn heal_with_incremental_disabled_still_repairs() {
    use patch_ts::heal::{HealOptions, Heuristic, heal_file};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("broken.rs");
    std::fs::write(&path, "fn main() {\n").unwrap();
    let mut lang = RustLanguage::new();
    let options = HealOptions {
        max_cost: 3,
        heuristic: Heuristic::Balanced,
        apply: true,
        incremental: false,
    };
    let result = heal_file(&path, &options, &mut lang).unwrap();
    assert!(result.success);
    let healed = std::fs::read_to_string(&path).unwrap();
    let verify = lang.parse(&healed);
    assert!(lang.is_valid(&verify));
}
