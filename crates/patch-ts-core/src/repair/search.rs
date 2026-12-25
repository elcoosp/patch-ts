// src/repair/search.rs
use crate::ast::{DelimiterError, Language, ParseResult};
use std::collections::{HashSet, VecDeque};
use std::hash::{Hash, Hasher};

/// An atomic edit action: insert a delimiter at a byte position, or delete a span.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum RepairAction {
    Insert { ch: char, pos: usize },
    Delete { start: usize, end: usize },
}

/// State in the BFS search: current source string, accumulated cost,
/// sequence of actions taken to reach this state, and the parse of `source`
/// (kept so children can re-parse incrementally from it).
#[derive(Debug, Clone)]
struct RepairState {
    source: String,
    cost: usize,
    actions: Vec<RepairAction>,
    parse: ParseResult,
}

impl RepairState {
    fn new(source: String, parse: ParseResult) -> Self {
        Self {
            source,
            cost: 0,
            actions: Vec::new(),
            parse,
        }
    }
}

fn generate_next_states(
    state: &RepairState,
    error: &DelimiterError,
    language: &mut dyn Language,
    incremental: bool,
) -> Vec<RepairState> {
    let mut next_states = Vec::new();
    let (new_source, action) = match error {
        DelimiterError::Extra { span, delimiter: _ } => {
            let mut new_source = state.source.clone();
            new_source.replace_range(span.start_byte..span.end_byte, "");
            let action = RepairAction::Delete {
                start: span.start_byte,
                end: span.end_byte,
            };
            (new_source, action)
        }
        DelimiterError::Missing {
            expected,
            insert_at,
            ..
        } => {
            let insert_pos = insert_at.end_byte;
            let mut new_source = state.source.clone();
            new_source.insert(insert_pos, *expected);
            let action = RepairAction::Insert {
                ch: *expected,
                pos: insert_pos,
            };
            (new_source, action)
        }
    };
    // Re-parse the candidate from the parent's tree so unchanged subtrees are
    // reused instead of re-parsed (docs/patch-ts-v1.10.0.md §3.3).
    let parse = if incremental {
        language.parse_incremental(&new_source, &state.parse)
    } else {
        language.parse(&new_source)
    };
    let mut new_actions = state.actions.clone();
    new_actions.push(action);
    next_states.push(RepairState {
        source: new_source,
        cost: state.cost + 1,
        actions: new_actions,
        parse,
    });
    next_states
}

/// Attempt to find a minimal-cost sequence of delimiter insertions/deletions
/// that makes the source syntactically valid according to the language's parser.
///
/// `initial_errors` are the delimiter errors already computed for `source` by
/// the caller; they seed the search frontier so the first expansion needs no
/// extra parse. If the caller's errors turn out to be false positives (the
/// source parses cleanly), the source is returned unchanged at cost 0.
///
/// With `incremental` set, every candidate re-parse reuses the parent
/// candidate's tree via [`Language::parse_incremental`] instead of re-parsing
/// the whole source; the returned tree is identical either way.
///
/// Returns `Some((patched_source, actions, cost))` if a repair is found within `max_cost`.
/// Returns `None` if no repair is found.
pub fn minimum_cost_repair(
    source: &str,
    initial_errors: &[DelimiterError],
    language: &mut dyn Language,
    max_cost: usize,
    incremental: bool,
) -> Option<(String, Vec<RepairAction>, usize)> {
    // Quick check: if already valid, return unchanged.
    let initial_parse = language.parse(source);
    if language.is_valid(&initial_parse) {
        return Some((source.to_string(), Vec::new(), 0));
    }

    let mut queue = VecDeque::new();
    let mut visited = HashSet::new();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut hasher);
    visited.insert(hasher.finish());

    let push_if_new =
        |state: RepairState, queue: &mut VecDeque<RepairState>, visited: &mut HashSet<u64>| {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            state.source.hash(&mut hasher);
            if visited.insert(hasher.finish()) {
                queue.push_back(state);
            }
        };

    // Seed the frontier directly from the caller's precomputed errors: the
    // initial state is known to be invalid, so there is nothing to re-parse.
    let initial_state = RepairState::new(source.to_string(), initial_parse);
    for error in initial_errors {
        for next_state in generate_next_states(&initial_state, error, language, incremental) {
            push_if_new(next_state, &mut queue, &mut visited);
        }
    }

    while let Some(state) = queue.pop_front() {
        // Solutions more expensive than the budget are never accepted, no
        // matter that they parse cleanly.
        if state.cost > max_cost {
            continue;
        }
        // Each state was parsed when it was generated (incrementally from its
        // parent's tree), so no re-parse is needed here.
        if language.is_valid(&state.parse) {
            return Some((state.source, state.actions, state.cost));
        }

        if state.cost >= max_cost {
            continue;
        }

        let errors = language.find_delimiter_errors(&state.parse);
        for error in errors {
            for next_state in generate_next_states(&state, &error, language, incremental) {
                push_if_new(next_state, &mut queue, &mut visited);
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{Language, RustLanguage};

    #[test]
    fn test_repair_single_missing_brace() {
        let mut lang = RustLanguage::new();
        let source = "fn main() {";
        let parse_result = lang.parse(source);
        let errors = lang.find_delimiter_errors(&parse_result);
        assert_ne!(errors, [] as [DelimiterError; 0]);

        let result = minimum_cost_repair(source, &errors, &mut lang, 2, true);
        assert!(result.is_some());
        let (patched, actions, cost) = result.unwrap();
        assert_eq!(patched, "fn main() {}");
        assert_eq!(cost, 1);
        assert_eq!(actions.len(), 1);
        match &actions[0] {
            RepairAction::Insert { ch, pos: _ } => assert_eq!(*ch, '}'),
            RepairAction::Delete { .. } => panic!("Expected Insert action"),
        }
    }
}
