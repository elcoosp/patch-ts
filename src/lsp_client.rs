use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// A lightweight, synchronous LSP client for collecting diagnostics.
#[derive(Debug)]
pub struct LspClient {
    child: Child,
    reader: BufReader<std::process::ChildStdout>,
    writer: std::process::ChildStdin,
    next_id: u64,
}

#[derive(Debug, Serialize)]
struct LspRequest {
    jsonrpc: String,
    id: u64,
    method: String,
    params: Value,
}

#[derive(Debug, Deserialize)]
struct LspResponse {
    #[serde(default)]
    result: Option<Value>,
    #[serde(default)]
    error: Option<Value>,
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    params: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct PublishDiagnosticsParams {
    diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Diagnostic {
    pub range: Range,
    pub severity: Option<u32>,
    pub message: String,
    #[serde(default)]
    pub source: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Position {
    pub line: u32,
    pub character: u32,
}

impl LspClient {
    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails.
    ///
    /// # Panics
    ///
    /// Panics if an internal `unwrap` fails (invariant violation).
    pub fn new(cmd: &str, args: &[&str], root_uri: &str) -> Result<Self> {
        let mut child = Command::new(cmd)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("Failed to spawn language server: {cmd}"))?;

        let writer = child.stdin.take().unwrap();
        let reader = BufReader::new(child.stdout.take().unwrap());

        let mut client = Self {
            child,
            reader,
            writer,
            next_id: 1,
        };

        client.initialize(root_uri)?;
        Ok(client)
    }

    fn initialize(&mut self, root_uri: &str) -> Result<()> {
        let params = serde_json::json!({
            "processId": std::process::id(),
            "rootUri": root_uri,
            "capabilities": {
                "textDocument": {
                    "diagnostic": {
                        "dynamicRegistration": false
                    }
                }
            }
        });
        let _resp = self.request("initialize", params)?;
        self.send_notification("initialized", &serde_json::json!({}));
        Ok(())
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let req = LspRequest {
            jsonrpc: "2.0".to_string(),
            id,
            method: method.to_string(),
            params,
        };
        let req_json = serde_json::to_string(&req)?;
        writeln!(
            self.writer,
            "Content-Length: {}\r\n\r\n{}",
            req_json.len(),
            req_json
        )?;
        self.writer.flush()?;

        let mut content_length = 0usize;
        loop {
            let mut line = String::new();
            self.reader.read_line(&mut line)?;
            if line == "\r\n" {
                break;
            }
            if line.to_lowercase().starts_with("content-length:") {
                content_length = line.trim_start_matches("Content-Length:").trim().parse()?;
            }
        }

        let mut body = vec![0u8; content_length];
        self.reader.read_exact(&mut body)?;
        let resp: LspResponse = serde_json::from_slice(&body)?;
        if let Some(e) = resp.error {
            anyhow::bail!("LSP error: {e:?}");
        }
        Ok(resp.result.unwrap_or(Value::Null))
    }

    fn send_notification(&mut self, method: &str, params: &Value) {
        let notif = serde_json::json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });
        let json = notif.to_string();
        let _ = writeln!(
            self.writer,
            "Content-Length: {}\r\n\r\n{}",
            json.len(),
            json
        );
        let _ = self.writer.flush();
    }

    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails.
    pub fn get_diagnostics(
        &mut self,
        uri: &str,
        content: &str,
        language_id: &str,
        timeout: Duration,
    ) -> Result<Vec<Diagnostic>> {
        self.send_notification(
            "textDocument/didOpen",
            &serde_json::json!({
                "textDocument": {
                    "uri": uri,
                    "languageId": language_id,
                    "version": 1,
                    "text": content,
                }
            }),
        );
        self.collect_diagnostics(uri, timeout)
    }

    /// Push new content into an already-open document
    /// (`textDocument/didChange`, full sync) and collect the server's
    /// diagnostics for it — the Shadow Editor's post-patch snapshot
    /// (docs/patch-ts-v1.16.0.md §3.2).
    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails.
    pub fn change_document(
        &mut self,
        uri: &str,
        content: &str,
        version: i64,
        timeout: Duration,
    ) -> Result<Vec<Diagnostic>> {
        self.send_notification(
            "textDocument/didChange",
            &serde_json::json!({
                "textDocument": { "uri": uri, "version": version },
                "contentChanges": [ { "text": content } ],
            }),
        );
        self.collect_diagnostics(uri, timeout)
    }

    /// Pull diagnostics for the current document state (LSP 3.17
    /// `textDocument/diagnostic`), falling back to listening for
    /// `textDocument/publishDiagnostics` notifications until `timeout`.
    fn collect_diagnostics(&mut self, uri: &str, timeout: Duration) -> Result<Vec<Diagnostic>> {
        // Try pulling diagnostics (LSP 3.17)
        if let Ok(resp) = self.request(
            "textDocument/diagnostic",
            serde_json::json!({
                "textDocument": { "uri": uri }
            }),
        ) && let Some(items) = resp.get("items").and_then(|v| v.as_array())
        {
            return Ok(serde_json::from_value(Value::Array(items.clone()))?);
        }

        // Fallback: listen for publishDiagnostics notifications
        let start = std::time::Instant::now();
        let mut diagnostics = Vec::new();
        while start.elapsed() < timeout {
            if self.child.try_wait()?.is_some() {
                break;
            }
            let mut line = String::new();
            if let Ok(0) = self.reader.read_line(&mut line) {
                // EOF reached
                break;
            }
            if line.starts_with("Content-Length:") {
                let content_length: usize =
                    line.trim_start_matches("Content-Length:").trim().parse()?;
                // Read the empty line after header
                let mut empty = String::new();
                self.reader.read_line(&mut empty)?;
                let mut body = vec![0u8; content_length];
                self.reader.read_exact(&mut body)?;
                if let Ok(msg) = serde_json::from_slice::<LspResponse>(&body)
                    && msg.method.as_deref() == Some("textDocument/publishDiagnostics")
                    && let Some(params) = msg.params
                    && let Ok(p) = serde_json::from_value::<PublishDiagnosticsParams>(params)
                {
                    diagnostics.extend(p.diagnostics);
                }
            }
        }
        Ok(diagnostics)
    }

    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails.
    pub fn shutdown(mut self) -> Result<()> {
        let _ = self.child.kill();
        let _ = self.child.wait();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn fake_server_argv() -> (String, Vec<String>) {
        let script =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_lsp_server.py");
        (
            "python3".to_string(),
            vec![
                script.to_str().unwrap().to_string(),
                "BREAK_ME_CODEGEN".to_string(),
                "type mismatch".to_string(),
            ],
        )
    }

    fn workspace_root_uri() -> String {
        format!("file://{}", env!("CARGO_MANIFEST_DIR"))
    }

    fn document_uri(name: &str) -> String {
        format!("{}/tests/{}", workspace_root_uri(), name)
    }

    /// The client speaks the real protocol to a real external process:
    /// didOpen snapshot, then the Shadow Editor's didChange snapshot
    /// (docs/patch-ts-v1.16.0.md §3.2) in the same session.
    #[test]
    fn client_collects_diagnostics_and_re_snapshots_after_change() {
        let (program, args) = fake_server_argv();
        let mut client = LspClient::new(
            &program,
            &args.iter().map(String::as_str).collect::<Vec<_>>(),
            &workspace_root_uri(),
        )
        .expect("fake language server must spawn");

        let uri = document_uri("client_roundtrip.rs");
        let clean = "fn main() {}\n";
        let broken = "fn main() {\n    let x = 1; // BREAK_ME_CODEGEN\n}\n";

        let pre = client
            .get_diagnostics(&uri, clean, "rust", Duration::from_secs(10))
            .expect("pull for clean content");
        assert!(pre.is_empty(), "clean content has no diagnostics: {pre:?}");

        let post = client
            .change_document(&uri, broken, 2, Duration::from_secs(10))
            .expect("pull after didChange");
        assert_eq!(post.len(), 1, "the marker line must be flagged: {post:?}");
        assert_eq!(post[0].severity, Some(1));
        assert_eq!(post[0].message, "type mismatch");
        assert_eq!(post[0].range.start.line, 1);

        client.shutdown().expect("server killed");
    }

    /// docs/patch-ts-v1.16.0.md §6: an explicitly configured server that
    /// cannot be spawned surfaces a clear error instead of stalling.
    #[test]
    fn spawn_failure_names_the_missing_command() {
        let err = LspClient::new(
            "patch-ts-no-such-language-server",
            &[],
            &workspace_root_uri(),
        )
        .expect_err("missing server must fail to spawn");
        assert!(
            err.to_string().contains("patch-ts-no-such-language-server"),
            "error must name the command: {err}"
        );
    }
}
