#!/usr/bin/env python3
"""A minimal stdio LSP server used by tests/lsp_gate_tests.rs.

Speaks enough of the real Language Server Protocol to exercise
`LspClient` end to end: `initialize`, `initialized`,
`textDocument/didOpen`, `textDocument/didChange` and the LSP 3.17 pull
diagnostics request `textDocument/diagnostic`.

Behaviour: whenever the tracked document text contains the marker string
(argv[1]), the pull request returns one error diagnostic anchored to that
line with the message argv[2]; otherwise it returns no items. This is a
real external process speaking the real protocol over stdin/stdout
framing, so the gate stage under test spawns, talks to and kills an
actual language server.
"""

import json
import sys


def read_message(stream):
    """Read one Content-Length framed LDP message, or None on EOF.

    Tolerates stray blank lines between framed messages: the host client
    (`LspClient`) emits its JSON body with `writeln!`, which leaves a
    trailing newline after each frame.
    """
    content_length = None
    while True:
        line = stream.readline()
        if not line:
            return None
        if line in (b"\r\n", b"\n"):
            if content_length is not None:
                break
            continue
        text = line.decode("ascii", "replace").strip()
        if text.lower().startswith("content-length:"):
            content_length = int(text.split(":", 1)[1].strip())
    body = stream.read(content_length)
    if content_length is None or len(body) != content_length:
        return None
    return json.loads(body.decode("utf-8"))


def write_message(stream, payload):
    data = json.dumps(payload).encode("utf-8")
    stream.write(b"Content-Length: %d\r\n\r\n" % len(data))
    stream.write(data)
    stream.flush()


def diagnostics_for(text, marker, message):
    """One error diagnostic per line containing the marker."""
    items = []
    for index, line in enumerate(text.splitlines()):
        if marker in line:
            items.append(
                {
                    "range": {
                        "start": {"line": index, "character": 0},
                        "end": {"line": index, "character": max(len(line), 1)},
                    },
                    "severity": 1,
                    "message": message,
                    "source": "fake-lsp",
                }
            )
    return items


def main():
    marker = sys.argv[1] if len(sys.argv) > 1 else "BREAK_ME_CODEGEN"
    message = sys.argv[2] if len(sys.argv) > 2 else "type mismatch"
    text = ""
    stdin = sys.stdin.buffer
    stdout = sys.stdout.buffer
    while True:
        msg = read_message(stdin)
        if msg is None:
            break
        method = msg.get("method")
        if method == "initialize":
            write_message(
                stdout,
                {"jsonrpc": "2.0", "id": msg["id"], "result": {"capabilities": {}}},
            )
        elif method == "textDocument/didOpen":
            text = msg["params"].get("textDocument", {}).get("text", text)
        elif method == "textDocument/didChange":
            for change in msg["params"].get("contentChanges", []):
                text = change.get("text", text)
        elif method == "textDocument/diagnostic":
            write_message(
                stdout,
                {
                    "jsonrpc": "2.0",
                    "id": msg["id"],
                    "result": {"kind": "full", "items": diagnostics_for(text, marker, message)},
                },
            )
        elif "id" in msg:
            # Unknown request: answer with an empty result so the client
            # never stalls waiting for a response.
            write_message(stdout, {"jsonrpc": "2.0", "id": msg["id"], "result": {}})


if __name__ == "__main__":
    main()
