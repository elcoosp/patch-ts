//! MCP JSON-RPC server (docs/patch-ts-v1.17.0.md §3.1 "server.rs — stdio +
//! HTTP server"): the line-delimited stdio loop every MCP client speaks and
//! the streamable HTTP transport (v1.9.0 roadmap). Tool calls dispatch
//! through [`crate::handlers`], resources through [`crate::resources`]; the
//! HTTP transport needs a network stack and stays gated out of wasm32
//! builds (docs/patch-ts-v1.10.0.md §3.5).

use anyhow::Result;
use serde_json::{Value, json};
use std::io::{BufRead, Write};

use crate::handlers::{dispatch_tool, tool_definitions};
use crate::resources::{read_resource, resource_list};

/// Serve the MCP (Model Context Protocol) JSON-RPC loop over stdio.
///
/// # Errors
///
/// Returns an error if stdio cannot be read or written.
pub fn run_mcp() -> Result<()> {
    let stdin = std::io::stdin().lock();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                let err = json!({"jsonrpc":"2.0","error":{"code":-32700,"message":format!("Parse error: {}",e)},"id":null});
                writeln!(stdout, "{}", serde_json::to_string(&err)?)?;
                stdout.flush()?;
                continue;
            }
        };
        let method = request.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let response = match method {
            "tools/list" => json!({"jsonrpc":"2.0","id":id,"result":{"tools": tool_definitions()}}),

            "tools/call" => {
                let params = request.get("params").cloned().unwrap_or(Value::Null);
                let tool_name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
                let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
                dispatch_tool(tool_name, &arguments, &id)
            }

            "resources/list" => {
                json!({"jsonrpc":"2.0","id":id,"result":{"resources": resource_list()}})
            }
            "resources/read" => {
                let params = request.get("params").cloned().unwrap_or(Value::Null);
                let uri = params.get("uri").and_then(|u| u.as_str()).unwrap_or("");
                let content = read_resource(uri, &id);
                json!({"jsonrpc":"2.0","id":id,"result":{"contents":[{"uri":uri,"text":content.to_string()}]}})
            }
            "initialize" => {
                json!({"jsonrpc":"2.0","id":id,"result":{"protocolVersion":"2024-11-05","capabilities":{"tools":{},"resources":{},"sampling":{}},"serverInfo":{"name":"patch-ts","version":env!("CARGO_PKG_VERSION")}}})
            }
            _ => {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":format!("Unknown method: {}",method)}})
            }
        };
        writeln!(stdout, "{}", serde_json::to_string(&response)?)?;
        stdout.flush()?;
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
mod http {
    use anyhow::Result;
    use http_body_util::BodyExt; // provides .collect()
    use hyper::body::Incoming;
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper::{Request, Response, StatusCode};
    use hyper_util::rt::TokioIo;
    use serde_json::Value;
    use std::net::SocketAddr;
    use tokio::net::TcpListener;

    ///
    /// # Errors
    ///
    /// Returns an error if the remote resource cannot be fetched.
    pub async fn run_http_mcp(addr: SocketAddr, auth_token: Option<String>) -> Result<()> {
        let listener = TcpListener::bind(addr).await?;
        eprintln!("HTTP MCP server listening on http://{addr}");

        loop {
            let (stream, _) = listener.accept().await?;
            let token = auth_token.clone();
            tokio::spawn(async move {
                let io = TokioIo::new(stream);
                let service = service_fn(move |req| handle_request(req, token.clone()));
                if let Err(e) = http1::Builder::new().serve_connection(io, service).await {
                    eprintln!("Connection error: {e}");
                }
            });
        }
    }

    async fn handle_request(
        req: Request<Incoming>,
        auth_token: Option<String>,
    ) -> Result<Response<String>, hyper::Error> {
        // Check authentication
        if let Some(token) = &auth_token {
            let auth_header = req
                .headers()
                .get("Authorization")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if auth_header != format!("Bearer {token}") {
                let resp = Response::builder()
                    .status(StatusCode::UNAUTHORIZED)
                    .body("Unauthorized".to_string())
                    .unwrap();
                return Ok(resp);
            }
        }

        // Read body using http_body_util::BodyExt::collect
        let body_bytes = if let Ok(collected) = req.collect().await {
            collected.to_bytes()
        } else {
            let resp = Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body("Failed to read body".to_string())
                .unwrap();
            return Ok(resp);
        };

        let body_str = String::from_utf8_lossy(&body_bytes).to_string();
        let request_json: Value = match serde_json::from_str(&body_str) {
            Ok(v) => v,
            Err(e) => {
                let err = serde_json::json!({"jsonrpc":"2.0","error":{"code":-32700,"message":format!("Parse error: {}",e)},"id":null});
                let resp = Response::new(err.to_string());
                return Ok(resp);
            }
        };

        let method = request_json
            .get("method")
            .and_then(|m| m.as_str())
            .unwrap_or("");
        let id = request_json.get("id").cloned().unwrap_or(Value::Null);

        let response = match method {
            "tools/list" => serde_json::json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "tools": [
                        {"name":"patch","description":"Apply a patch to a file with tree‑sitter validation","inputSchema":{}},
                        {"name":"balance","description":"Detect and fix unbalanced delimiters","inputSchema":{}}
                    ]
                }
            }),
            "initialize" => serde_json::json!({
                "jsonrpc":"2.0","id":id,
                "result":{
                    "protocolVersion":"2024-11-05",
                    "capabilities":{"tools":{}},
                    "serverInfo":{"name":"patch-ts","version":env!("CARGO_PKG_VERSION")}
                }
            }),
            _ => {
                serde_json::json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":format!("Unknown method: {}",method)}})
            }
        };

        let resp = Response::new(serde_json::to_string(&response).unwrap());
        Ok(resp)
    }
}

/// Serve the MCP JSON-RPC loop over streamable HTTP
/// (docs/patch-ts-v1.19.0.md roadmap: streamable HTTP MCP transport).
///
/// # Errors
///
/// Returns an error if the listener cannot bind or a request fails.
#[cfg(not(target_arch = "wasm32"))]
pub async fn run_http_mcp(addr: std::net::SocketAddr, auth_token: Option<String>) -> Result<()> {
    http::run_http_mcp(addr, auth_token).await
}
