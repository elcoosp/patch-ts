use anyhow::{Context as _, Result};
use glob::glob;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolInfo {
    pub kind: String,
    pub file: String,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallEdge {
    pub caller_file: String,
    pub caller_line: usize,
    pub callee: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeGraph {
    pub symbols: HashMap<String, SymbolInfo>,
    pub call_edges: Vec<CallEdge>,
}

impl KnowledgeGraph {
    #[must_use]
    pub fn new() -> Self {
        Self {
            symbols: HashMap::new(),
            call_edges: Vec::new(),
        }
    }

    #[must_use]
    pub fn callers_of(&self, symbol: &str) -> Vec<&CallEdge> {
        self.call_edges
            .iter()
            .filter(|e| e.callee == symbol)
            .collect()
    }
}

impl Default for KnowledgeGraph {
    fn default() -> Self {
        Self::new()
    }
}

/// Relative path (from the project root) where the persistent index lives.
pub const INDEX_RELATIVE_PATH: &str = ".patch-ts/index.json";

/// Bump when the on-disk index shape changes so stale caches rebuild.
const INDEX_VERSION: u32 = 1;

/// Directories excluded from the scan: their contents are build artifacts
/// that change on every build and would keep invalidating a persistent cache.
const SKIP_DIRS: [&str; 2] = ["target", ".git"];

/// Snapshot of one scanned file: path plus the cheap metadata used to
/// decide whether the persisted index still describes the current sources.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileFingerprint {
    pub path: String,
    pub len: u64,
    pub mtime_secs: i64,
    pub mtime_nanos: u32,
}

/// The durable form of the project index written to `INDEX_RELATIVE_PATH`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedIndex {
    pub version: u32,
    pub fingerprints: Vec<FileFingerprint>,
    pub graph: KnowledgeGraph,
}

/// How the current run obtained the knowledge graph.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexMeta {
    /// True when the graph came from `INDEX_RELATIVE_PATH` untouched.
    pub cached: bool,
    /// True when a persisted cache existed but no longer matched the sources.
    pub stale: bool,
    /// Where the index is persisted, relative to the scanned root.
    pub index_path: String,
}

/// Build a project‑wide knowledge graph by indexing all source files.
#[must_use]
///
/// # Panics
///
/// Panics if an internal `unwrap` fails (invariant violation).
pub fn build_project_index(root: &Path) -> KnowledgeGraph {
    let mut kg = KnowledgeGraph::new();
    for entry in scan_targets(root) {
        if let Ok(content) = std::fs::read_to_string(&entry)
            && let Ok(entities) = crate::semdiff::extract_entities(&content, "rs")
        {
            let file_path = entry.to_string_lossy().to_string();
            for entity in entities {
                let name = entity.name.clone();
                let (line, column) = line_column_at(&content, entity.start_byte);
                kg.symbols.insert(
                    name.clone(),
                    SymbolInfo {
                        kind: entity.kind,
                        file: file_path.clone(),
                        line,
                        column,
                    },
                );
                // Build call edges: for each function call in the file, add an edge
                // Simplified: use regex to find calls to this entity
                let call_re =
                    regex::Regex::new(&format!(r"\b{}\s*\(", regex::escape(&name))).unwrap();
                for (i, line) in content.lines().enumerate() {
                    if call_re.is_match(line) {
                        kg.call_edges.push(CallEdge {
                            caller_file: file_path.clone(),
                            caller_line: i + 1,
                            callee: name.clone(),
                        });
                    }
                }
            }
        }
    }
    kg
}

/// True when the path descends into a build-artifact directory.
fn is_skipped(entry: &Path) -> bool {
    entry
        .components()
        .any(|c| SKIP_DIRS.iter().any(|skip| c.as_os_str() == *skip))
}

/// Convert a byte offset into a 1-based line and 0-based column.
fn line_column_at(content: &str, byte_offset: usize) -> (usize, usize) {
    let offset = byte_offset.min(content.len());
    let before = &content[..offset];
    let line = before.matches('\n').count() + 1;
    let column = match before.rfind('\n') {
        Some(pos) => offset - pos - 1,
        None => offset,
    };
    (line, column)
}

/// Collect the `.rs` files the scan considers: everything below `root`
/// (excluding build-artifact directories) plus root-level files themselves,
/// sorted and deduplicated so output is deterministic.
fn scan_targets(root: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for pattern in [root.join("**").join("*.rs"), root.join("*.rs")] {
        if let Some(pattern_str) = pattern.to_str() {
            for entry in glob(pattern_str).unwrap().flatten() {
                if !is_skipped(&entry) {
                    out.push(entry);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Fingerprint every `.rs` file the scan considers, sorted by path so the
/// persisted form is deterministic across runs.
#[must_use]
pub fn fingerprint_files(root: &Path) -> Vec<FileFingerprint> {
    let mut out = Vec::new();
    for entry in scan_targets(root) {
        let Ok(meta) = std::fs::metadata(&entry) else {
            continue;
        };
        let Ok(mtime) = meta.modified() else {
            continue;
        };
        let Ok(elapsed) = mtime.duration_since(UNIX_EPOCH) else {
            continue;
        };
        out.push(FileFingerprint {
            path: entry.to_string_lossy().to_string(),
            len: meta.len(),
            mtime_secs: i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX),
            mtime_nanos: elapsed.subsec_nanos(),
        });
    }
    out
}

/// Path of the persistent index relative to `root`.
#[must_use]
pub fn index_path_for(root: &Path) -> PathBuf {
    root.join(INDEX_RELATIVE_PATH)
}

/// Load the persisted index, rejecting unreadable, unparsable or
/// older-version snapshots so callers fall back to a rebuild.
#[must_use]
pub fn load_index(root: &Path) -> Option<PersistedIndex> {
    let raw = std::fs::read_to_string(index_path_for(root)).ok()?;
    let index: PersistedIndex = serde_json::from_str(&raw).ok()?;
    (index.version == INDEX_VERSION).then_some(index)
}

/// Persist an index snapshot below `.patch-ts/`.
///
/// # Errors
///
/// Returns an error when the cache directory cannot be created or the
/// snapshot cannot be written.
pub fn save_index(root: &Path, index: &PersistedIndex) -> Result<()> {
    let path = index_path_for(root);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let raw = serde_json::to_string_pretty(index)?;
    std::fs::write(&path, raw).with_context(|| format!("failed to write {}", path.display()))?;
    Ok(())
}

/// Build a fresh snapshot of the project index together with its fingerprints.
#[must_use]
pub fn build_persisted_index(root: &Path) -> PersistedIndex {
    PersistedIndex {
        version: INDEX_VERSION,
        fingerprints: fingerprint_files(root),
        graph: build_project_index(root),
    }
}

fn build_and_save(root: &Path, fingerprints: Vec<FileFingerprint>) -> Result<PersistedIndex> {
    let fresh = PersistedIndex {
        version: INDEX_VERSION,
        fingerprints,
        graph: build_project_index(root),
    };
    save_index(root, &fresh)?;
    Ok(fresh)
}

/// Load the persisted index when it is still fresh; rebuild and re-persist
/// otherwise. This is the "instant symbol queries" seam: a warm run never
/// touches the tree-sitter scan.
///
/// # Errors
///
/// Returns an error when a rebuild is needed but the fresh snapshot cannot
/// be persisted.
pub fn load_or_build(root: &Path, rebuild: bool) -> Result<(KnowledgeGraph, IndexMeta)> {
    let index_path = INDEX_RELATIVE_PATH.to_string();
    let current = fingerprint_files(root);
    if !rebuild && let Some(persisted) = load_index(root) {
        if persisted.fingerprints == current {
            let meta = IndexMeta {
                cached: true,
                stale: false,
                index_path,
            };
            return Ok((persisted.graph, meta));
        }
        let fresh = build_and_save(root, current)?;
        let meta = IndexMeta {
            cached: false,
            stale: true,
            index_path,
        };
        return Ok((fresh.graph, meta));
    }
    let fresh = build_and_save(root, current)?;
    let meta = IndexMeta {
        cached: false,
        stale: false,
        index_path,
    };
    Ok((fresh.graph, meta))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_build_project_index() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src").join("lib.rs"),
            "fn foo() {}\nfn bar() { foo(); }",
        )
        .unwrap();

        let kg = build_project_index(dir.path());
        assert!(kg.symbols.contains_key("foo"));
        assert!(kg.symbols.contains_key("bar"));
        assert!(kg.call_edges.iter().any(|e| e.callee == "foo"));
    }

    #[test]
    fn test_symbol_line_is_real() {
        let dir = tempdir().unwrap();
        fs::write(
            dir.path().join("lib.rs"),
            "// leading comment\n    fn foo() {}\n",
        )
        .unwrap();

        let kg = build_project_index(dir.path());
        let info = kg.symbols.get("foo").unwrap();
        assert_eq!(info.line, 2, "symbol line points at the entity");
        assert_eq!(info.column, 4, "symbol column skips the indent");
    }

    #[test]
    fn test_persist_and_load_roundtrip() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("lib.rs"), "fn foo() {}\n").unwrap();

        let (kg, meta) = load_or_build(dir.path(), false).unwrap();
        assert!(!meta.cached);
        assert!(dir.path().join(INDEX_RELATIVE_PATH).exists());

        let (kg2, meta2) = load_or_build(dir.path(), false).unwrap();
        assert!(meta2.cached);
        assert_eq!(kg.symbols.len(), kg2.symbols.len());
        assert_eq!(kg.call_edges.len(), kg2.call_edges.len());
    }

    #[test]
    fn test_corrupt_cache_is_rebuilt() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("lib.rs"), "fn foo() {}\n").unwrap();
        load_or_build(dir.path(), false).unwrap();
        std::fs::write(dir.path().join(INDEX_RELATIVE_PATH), "not json{").unwrap();

        let (kg, meta) = load_or_build(dir.path(), false).unwrap();
        assert!(!meta.cached);
        assert!(kg.symbols.contains_key("foo"));
    }
}
