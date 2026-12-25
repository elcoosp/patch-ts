use serde::Serialize;
use std::collections::{HashMap, HashSet};
use tree_sitter::Parser;

#[derive(Debug, Clone, Serialize)]
pub struct Entity {
    pub name: String,
    pub kind: String,
    pub start_byte: usize,
    pub end_byte: usize,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize)]
pub enum ChangeType {
    Added,
    Removed,
    Modified,
    Moved,
}

#[derive(Debug, Clone, Serialize)]
pub struct EntityChange {
    pub change_type: ChangeType,
    pub entity: Entity,
    pub old_entity: Option<Entity>,
    pub diff: Option<String>,
}

/// Extract entities (functions, structs, classes, etc.) from source code.
///
/// # Errors
///
/// Returns an error if the input cannot be parsed.
pub fn extract_entities(source: &str, lang: &str) -> Result<Vec<Entity>, String> {
    let mut parser = Parser::new();
    let language = match lang {
        "rs" => tree_sitter_rust::LANGUAGE.into(),
        "ts" | "tsx" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        "js" | "jsx" => tree_sitter_javascript::LANGUAGE.into(),
        "py" | "pyi" => tree_sitter_python::LANGUAGE.into(),
        "go" => tree_sitter_go::LANGUAGE.into(),
        "rb" => tree_sitter_ruby::LANGUAGE.into(),
        "php" => tree_sitter_php::LANGUAGE_PHP.into(),
        "html" => tree_sitter_html::LANGUAGE.into(),
        "xml" => tree_sitter_xml::LANGUAGE_XML.into(),
        "c" => tree_sitter_c::LANGUAGE.into(),
        "cpp" => tree_sitter_cpp::LANGUAGE.into(),
        "java" => tree_sitter_java::LANGUAGE.into(),
        "csharp" => tree_sitter_c_sharp::LANGUAGE.into(),
        "swift" => tree_sitter_swift::LANGUAGE.into(),
        "scala" => tree_sitter_scala::LANGUAGE.into(),
        "zig" => tree_sitter_zig::LANGUAGE.into(),
        _ => return Err(format!("Unsupported language: {lang}")),
    };
    parser.set_language(&language).map_err(|e| e.to_string())?;
    let tree = parser.parse(source, None).ok_or("Failed to parse")?;
    let root = tree.root_node();

    let entity_kinds: Vec<&str> = vec![
        "function_item",
        "struct_item",
        "enum_item",
        "impl_item",
        "trait_item",
        "function_declaration",
        "class_declaration",
        "method_definition",
        "function_definition",
        "class_definition",
    ];

    let mut entities = Vec::new();
    collect_entities(&root, source, &entity_kinds, &mut entities);
    Ok(entities)
}

fn collect_entities(
    node: &tree_sitter::Node,
    source: &str,
    entity_kinds: &[&str],
    entities: &mut Vec<Entity>,
) {
    let kind = node.kind();
    if entity_kinds.contains(&kind)
        && let Some(name_node) = node.child_by_field_name("name")
        && let Ok(name) = name_node.utf8_text(source.as_bytes())
    {
        // Build a simple signature from the node's text up to the body
        let sig = node.utf8_text(source.as_bytes()).unwrap_or("");
        let sig_trimmed = sig.lines().next().unwrap_or(sig).to_string();
        entities.push(Entity {
            name: name.to_string(),
            kind: kind.to_string(),
            start_byte: node.start_byte(),
            end_byte: node.end_byte(),
            signature: sig_trimmed,
        });
    }
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            collect_entities(&child, source, entity_kinds, entities);
        }
    }
}

/// Diff two lists of entities and return a list of changes.
#[must_use]
pub fn diff_entities(old: &[Entity], new: &[Entity]) -> Vec<EntityChange> {
    let mut changes = Vec::new();
    let old_map: HashMap<&str, &Entity> = old.iter().map(|e| (e.name.as_str(), e)).collect();
    let new_map: HashMap<&str, &Entity> = new.iter().map(|e| (e.name.as_str(), e)).collect();

    // Added
    for (name, entity) in &new_map {
        if !old_map.contains_key(name) {
            changes.push(EntityChange {
                change_type: ChangeType::Added,
                entity: (*entity).clone(),
                old_entity: None,
                diff: None,
            });
        }
    }
    // Removed
    for (name, entity) in &old_map {
        if !new_map.contains_key(name) {
            changes.push(EntityChange {
                change_type: ChangeType::Removed,
                entity: (*entity).clone(),
                old_entity: None,
                diff: None,
            });
        }
    }
    // Modified (signature differs)
    for (name, new_entity) in &new_map {
        if let Some(old_entity) = old_map.get(name)
            && (new_entity.signature != old_entity.signature
                || new_entity.start_byte != old_entity.start_byte)
        {
            changes.push(EntityChange {
                change_type: ChangeType::Modified,
                entity: (*new_entity).clone(),
                old_entity: Some((*old_entity).clone()),
                diff: None,
            });
        }
    }
    // Moved (same name, same sig, different location) – already covered by Modified for now
    changes
}

/// Slice the full node text of an entity from its source.
fn entity_text<'a>(source: &'a str, entity: &Entity) -> &'a str {
    source.get(entity.start_byte..entity.end_byte).unwrap_or("")
}

/// Extract the changed lines of one entity body as a compact diff preview.
#[must_use]
fn body_diff_summary(old_text: &str, new_text: &str) -> String {
    use similar::TextDiff;
    use std::fmt::Write as _;
    let diff = TextDiff::from_lines(old_text, new_text);
    let mut summary = String::new();
    for change in diff.iter_all_changes() {
        match change.tag() {
            similar::ChangeTag::Delete => {
                let _ = write!(summary, "- {change}");
            }
            similar::ChangeTag::Insert => {
                let _ = write!(summary, "+ {change}");
            }
            similar::ChangeTag::Equal => {}
        }
        if summary.chars().count() > 200 {
            break;
        }
    }
    summary.chars().take(240).collect()
}

/// Compute a semantic diff between two versions of a file (or two strings).
/// Returns a list of `EntityChange` covering entities that were added,
/// removed or whose text actually changed.
///
/// A pure byte-offset shift with identical entity text is formatting noise
/// and is not reported, and an entity whose signature and offset are
/// unchanged but whose body changed *is* reported
/// (docs/patch-ts-v1.10.0.md §2: "Show only AST‑meaningful changes; ignore
/// formatting noise").
#[must_use]
pub fn compute_semantic_diff(
    old_content: &str,
    new_content: &str,
    lang: &str,
) -> Vec<EntityChange> {
    let old_entities = extract_entities(old_content, lang).unwrap_or_default();
    let new_entities = extract_entities(new_content, lang).unwrap_or_default();
    let old_map: HashMap<&str, &Entity> =
        old_entities.iter().map(|e| (e.name.as_str(), e)).collect();

    let mut changes = Vec::new();
    let mut modified_seen: HashSet<String> = HashSet::new();
    // Added / Removed come straight from the name diff; Modified only when
    // the entity text really changed (not a formatting shift).
    for change in diff_entities(&old_entities, &new_entities) {
        match change.change_type {
            ChangeType::Modified => {
                if let Some(old_entity) = &change.old_entity {
                    let old_text = entity_text(old_content, old_entity);
                    let new_text = entity_text(new_content, &change.entity);
                    if old_text != new_text {
                        modified_seen.insert(change.entity.name.clone());
                        changes.push(EntityChange {
                            diff: Some(body_diff_summary(old_text, new_text)),
                            ..change
                        });
                    }
                }
            }
            _ => changes.push(change),
        }
    }
    // Same name, same signature, same offset, different body: the raw
    // entity diff misses this, so compare the texts directly.
    for new_entity in &new_entities {
        if let Some(old_entity) = old_map.get(new_entity.name.as_str())
            && !modified_seen.contains(new_entity.name.as_str())
        {
            let old_text = entity_text(old_content, old_entity);
            let new_text = entity_text(new_content, new_entity);
            if old_text != new_text {
                changes.push(EntityChange {
                    change_type: ChangeType::Modified,
                    entity: (*new_entity).clone(),
                    old_entity: Some((*old_entity).clone()),
                    diff: Some(body_diff_summary(old_text, new_text)),
                });
            }
        }
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_rust_entities() {
        let source = "fn foo() {}\nfn bar() {}\nstruct Baz {}";
        let entities = extract_entities(source, "rs").unwrap();
        let names: Vec<&str> = entities.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"foo"));
        assert!(names.contains(&"bar"));
        assert!(names.contains(&"Baz"));
    }

    #[test]
    fn test_diff_added_removed() {
        let old = vec![Entity {
            name: "foo".into(),
            kind: "function_item".into(),
            start_byte: 0,
            end_byte: 10,
            signature: "fn foo()".into(),
        }];
        let new = vec![Entity {
            name: "bar".into(),
            kind: "function_item".into(),
            start_byte: 0,
            end_byte: 10,
            signature: "fn bar()".into(),
        }];
        let changes = diff_entities(&old, &new);
        assert_eq!(changes.len(), 2);
        assert!(
            changes
                .iter()
                .any(|c| matches!(c.change_type, ChangeType::Added))
        );
        assert!(
            changes
                .iter()
                .any(|c| matches!(c.change_type, ChangeType::Removed))
        );
    }

    #[test]
    fn test_formatting_noise_is_not_semantic() {
        // docs/patch-ts-v1.10.0.md §2: "Show only AST‑meaningful changes;
        // ignore formatting noise." A blank line inserted above an entity
        // shifts its byte offset without changing anything meaningful.
        let original = "fn keep() {}\nfn alpha() {}\n";
        let shifted = "fn keep() {}\n\nfn alpha() {}\n";
        assert!(compute_semantic_diff(original, shifted, "rs").is_empty());
    }

    #[test]
    fn test_body_change_is_semantic() {
        // Same signature, same offset, different body: the raw entity diff
        // misses it, but it is a real semantic change.
        let original = "fn alpha() {\n    let x = 1;\n}\n";
        let patched = "fn alpha() {\n    let x = 2;\n}\n";
        let changes = compute_semantic_diff(original, patched, "rs");
        assert_eq!(changes.len(), 1, "body edit must be reported");
        assert!(matches!(changes[0].change_type, ChangeType::Modified));
        assert!(
            changes[0].diff.is_some(),
            "body change carries a diff preview"
        );
    }

    #[test]
    fn test_signature_change_is_semantic() {
        let original = "fn alpha(x: u32) {}\n";
        let patched = "fn alpha(x: u64) {}\n";
        let changes = compute_semantic_diff(original, patched, "rs");
        assert_eq!(changes.len(), 1);
        assert!(matches!(changes[0].change_type, ChangeType::Modified));
    }
}
