//! WASM bindings for the patch-ts core (docs/patch-ts-v1.10.0.md §3.5).
//!
//! The browser/WASM sandbox has no filesystem, so the contract is
//! content-in/content-out: the caller sends the file text alongside the edit
//! parameters, and the response carries the patched text. The actual patching
//! runs through `patch_ts::api` — the same engines the CLI uses.

pub use patch_ts::{api, ast};

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
pub struct PatchRequest {
    /// Path of the file being patched; only the extension is used to select
    /// the tree-sitter grammar (e.g. `src/main.rs`, `package.json`).
    pub file_path: String,
    /// The full content of the file (WASM builds have no filesystem access).
    pub content: String,
    /// 1-based line the edit is anchored to.
    pub line: usize,
    /// Exact text the target line must currently contain.
    pub old: String,
    /// Replacement text.
    pub new: String,
    /// Kept for contract compatibility with the CLI's `--fuzz`; the WASM
    /// literal patch is exact-line and does not use it.
    #[serde(default)]
    pub fuzz: Option<usize>,
}

#[derive(Serialize, Deserialize)]
pub struct PatchResponse {
    pub success: bool,
    pub content: Option<String>,
    pub error: Option<String>,
}

fn error_response(error: String) -> String {
    serde_json::to_string(&PatchResponse {
        success: false,
        content: None,
        error: Some(error),
    })
    .unwrap_or_default()
}

/// Patch file content inside the WASM sandbox: select the language from
/// `file_path`'s extension, replace the line `line` (1-based, must equal
/// `old`) with `new`, and verify the result still parses before returning it.
///
/// # Panics
///
/// Panics if the response cannot be serialized (invariant violation).
#[wasm_bindgen]
#[must_use]
pub fn apply_patch_wasm(request_json: &str) -> String {
    let request: PatchRequest = match serde_json::from_str(request_json) {
        Ok(r) => r,
        Err(e) => return error_response(format!("Invalid JSON: {e}")),
    };
    let extension = request
        .file_path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_string();
    let mut language = match patch_ts::api::language_from_extension(&extension) {
        Ok(lang) => lang,
        Err(e) => return error_response(format!("Unsupported language: {e}")),
    };
    match patch_ts::api::apply_literal_patch_content(
        &request.content,
        request.line,
        &request.old,
        &request.new,
        language.as_mut(),
        false,
    ) {
        Ok(patched) => serde_json::to_string(&PatchResponse {
            success: true,
            content: Some(patched),
            error: None,
        })
        .unwrap_or_default(),
        Err(e) => error_response(format!("Patch rejected: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_real_patch_to_rust_content() {
        let request = serde_json::json!({
            "file_path": "src/main.rs",
            "content": "fn main() {\n    println!(\"v1\");\n}\n",
            "line": 2,
            "old": "    println!(\"v1\");",
            "new": "    println!(\"v2\");"
        });
        let response = apply_patch_wasm(&request.to_string());
        let parsed: PatchResponse = serde_json::from_str(&response).unwrap();
        assert!(parsed.success, "response: {response}");
        assert_eq!(
            parsed.content.unwrap(),
            "fn main() {\n    println!(\"v2\");\n}\n"
        );
    }

    #[test]
    fn rejects_patch_that_breaks_syntax() {
        let request = serde_json::json!({
            "file_path": "src/main.rs",
            "content": "fn main() {}\n",
            "line": 1,
            "old": "fn main() {}",
            "new": "fn main() {"
        });
        let response = apply_patch_wasm(&request.to_string());
        let parsed: PatchResponse = serde_json::from_str(&response).unwrap();
        assert!(!parsed.success);
        assert!(parsed.content.is_none());
        assert!(parsed.error.unwrap().contains("syntax error"));
    }

    #[test]
    fn json_content_patches_through_the_new_grammar() {
        let request = serde_json::json!({
            "file_path": "package.json",
            "content": "{\n  \"version\": \"1.0.0\",\n  \"debug\": true\n}\n",
            "line": 2,
            "old": "  \"version\": \"1.0.0\",",
            "new": "  \"version\": \"1.1.0\","
        });
        let response = apply_patch_wasm(&request.to_string());
        let parsed: PatchResponse = serde_json::from_str(&response).unwrap();
        assert!(parsed.success, "response: {response}");
        assert!(parsed.content.unwrap().contains("\"1.1.0\""));
    }

    #[test]
    fn unsupported_extension_is_reported() {
        let request = serde_json::json!({
            "file_path": "data.unknownext",
            "content": "x",
            "line": 1,
            "old": "x",
            "new": "y"
        });
        let response = apply_patch_wasm(&request.to_string());
        let parsed: PatchResponse = serde_json::from_str(&response).unwrap();
        assert!(!parsed.success);
        assert!(parsed.error.unwrap().contains("Unsupported language"));
    }
}
