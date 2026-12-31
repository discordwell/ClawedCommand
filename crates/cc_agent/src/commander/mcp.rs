//! MCP over JSON-RPC: one dispatcher, two transports (stdio lines, and
//! Streamable HTTP on 127.0.0.1 with a bearer token).
//!
//! The HTTP side answers every POST with a single `application/json`
//! response, which the Streamable HTTP spec allows; it opens no SSE streams.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;

use base64::Engine;
use serde_json::{Value, json};

use super::{Commander, Content};

const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn rpc_ok(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

/// Answer one JSON-RPC message, or a batch. `None` for notifications.
pub fn handle(commander: &Commander, msg: &Value) -> Option<Value> {
    if let Value::Array(batch) = msg {
        let out: Vec<Value> = batch.iter().filter_map(|m| handle(commander, m)).collect();
        return (!out.is_empty()).then_some(Value::Array(out));
    }
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let id = msg.get("id").cloned()?; // no id: a notification (or a response); nothing to say
    let params = msg.get("params").cloned().unwrap_or(json!({}));
    Some(match method {
        "initialize" => {
            let asked = params["protocolVersion"].as_str().unwrap_or("");
            let version = PROTOCOL_VERSIONS
                .iter()
                .find(|v| **v == asked)
                .unwrap_or(&PROTOCOL_VERSIONS[0]);
            rpc_ok(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}, "resources": {"listChanged": false}},
                    "serverInfo": {"name": "clawed-command", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": commander.instructions(),
                }),
            )
        }
        "ping" => rpc_ok(id, json!({})),
        "tools/list" => rpc_ok(
            id,
            json!({"tools": commander.tools().into_iter().map(|t| json!({
                "name": t.name, "description": t.description, "inputSchema": t.input_schema,
            })).collect::<Vec<_>>()}),
        ),
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Some(rpc_error(id, -32602, "tools/call needs params.name"));
            };
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let out = commander.call(name, &args);
            let content: Vec<Value> = out
                .content
                .into_iter()
                .map(|c| match c {
                    Content::Text(text) => json!({"type": "text", "text": text}),
                    Content::Png(bytes) => json!({
                        "type": "image",
                        "mimeType": "image/png",
                        "data": base64::engine::general_purpose::STANDARD.encode(bytes),
                    }),
                })
                .collect();
            rpc_ok(id, json!({"content": content, "isError": out.is_error}))
        }
        "resources/list" => rpc_ok(
            id,
            json!({"resources": commander.resources().into_iter().map(|r| json!({
                "uri": r.uri, "name": r.name, "description": r.description, "mimeType": r.mime_type,
            })).collect::<Vec<_>>()}),
        ),
        "resources/read" => {
            let uri = params["uri"].as_str().unwrap_or("");
            match commander.read_resource(uri) {
                Ok(text) => rpc_ok(
                    id,
                    json!({"contents": [{"uri": uri, "mimeType": "text/markdown", "text": text}]}),
                ),
                Err(e) => rpc_error(id, -32002, &e),
            }
        }
        "prompts/list" => rpc_ok(id, json!({"prompts": []})),
        "resources/templates/list" => rpc_ok(id, json!({"resourceTemplates": []})),
        other => rpc_error(id, -32601, &format!("method not found: {other}")),
    })
}

fn answer_text(commander: &Commander, body: &str) -> Option<String> {
    match serde_json::from_str::<Value>(body) {
        Ok(msg) => handle(commander, &msg).map(|v| v.to_string()),
        Err(e) => Some(rpc_error(Value::Null, -32700, &format!("parse error: {e}")).to_string()),
    }
}

/// Serve MCP on stdin/stdout, one JSON message per line, until stdin closes.
pub fn serve_stdio(commander: &Commander) -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = answer_text(commander, &line) {
            writeln!(stdout, "{reply}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

/// Where a running game tells clients how to reach it.
#[derive(Debug, Clone)]
pub struct HttpEndpoint {
    pub url: String,
    pub token: String,
    pub port: u16,
}

/// A fresh random bearer token.
pub fn new_token() -> String {
    let mut bytes = [0u8; 16];
    let filled = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .is_ok();
    if !filled {
        use std::hash::{BuildHasher, Hasher};
        let state = std::collections::hash_map::RandomState::new();
        for (i, chunk) in bytes.chunks_mut(8).enumerate() {
            let mut h = state.build_hasher();
            h.write_usize(i);
            chunk.copy_from_slice(&h.finish().to_le_bytes()[..chunk.len()]);
        }
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Bind `127.0.0.1:port` (0 picks a free port) and serve MCP on `/mcp` from
/// background threads. Returns once listening.
pub fn serve_http(commander: Commander, port: u16, token: String) -> std::io::Result<HttpEndpoint> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let port = listener.local_addr()?.port();
    let endpoint = HttpEndpoint {
        url: format!("http://127.0.0.1:{port}/mcp"),
        token: token.clone(),
        port,
    };
    std::thread::Builder::new()
        .name("mcp-http".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let commander = commander.clone();
                let token = token.clone();
                let _ = std::thread::Builder::new()
                    .name("mcp-conn".into())
                    .spawn(move || {
                        let _ = serve_connection(stream, &commander, &token);
                    });
            }
        })?;
    Ok(endpoint)
}

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

fn read_request(reader: &mut BufReader<TcpStream>) -> std::io::Result<Option<Request>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h)? == 0 {
            return Ok(None);
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let len = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = vec![0; len.min(16 * 1024 * 1024)];
    reader.read_exact(&mut body)?;
    Ok(Some(Request {
        method,
        path,
        headers,
        body,
    }))
}

fn respond(stream: &mut TcpStream, status: &str, content_type: Option<&str>, body: &str) -> std::io::Result<()> {
    let mut head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n", body.len());
    if let Some(ct) = content_type {
        head.push_str(&format!("Content-Type: {ct}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()
}

fn serve_connection(stream: TcpStream, commander: &Commander, token: &str) -> std::io::Result<()> {
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    while let Some(req) = read_request(&mut reader)? {
        // DNS rebinding: a browser page may not talk to the game.
        if let Some(origin) = req.header("origin")
            && !(origin.starts_with("http://127.0.0.1") || origin.starts_with("http://localhost"))
        {
            respond(&mut writer, "403 Forbidden", None, "")?;
            break;
        }
        if req.path.split('?').next() != Some("/mcp") {
            respond(&mut writer, "404 Not Found", None, "")?;
            break;
        }
        let authorized = req
            .header("authorization")
            .and_then(|v| v.strip_prefix("Bearer "))
            .is_some_and(|t| t.trim() == token);
        if !authorized {
            respond(
                &mut writer,
                "401 Unauthorized",
                Some("application/json"),
                &rpc_error(Value::Null, -32001, "missing or wrong bearer token (see the game's startup line or ~/.clawed_command/mcp.json)").to_string(),
            )?;
            break;
        }
        match req.method.as_str() {
            "POST" => {
                let body = String::from_utf8_lossy(&req.body);
                match answer_text(commander, &body) {
                    Some(reply) => respond(&mut writer, "200 OK", Some("application/json"), &reply)?,
                    None => respond(&mut writer, "202 Accepted", None, "")?,
                }
            }
            "DELETE" => respond(&mut writer, "200 OK", None, "")?,
            _ => respond(&mut writer, "405 Method Not Allowed", None, "")?,
        }
        if req
            .header("connection")
            .is_some_and(|c| c.eq_ignore_ascii_case("close"))
        {
            break;
        }
    }
    Ok(())
}

/// `~/.clawed_command/mcp.json` (or `$CC_SAVE_DIR/mcp.json`).
pub fn endpoint_file() -> Option<PathBuf> {
    let dir = match std::env::var_os("CC_SAVE_DIR").filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => PathBuf::from(std::env::var_os("HOME")?).join(".clawed_command"),
    };
    Some(dir.join("mcp.json"))
}

/// Write the endpoint file a client (or `scripts/`) reads to connect, in the
/// shape `claude --mcp-config` takes.
pub fn write_endpoint_file(endpoint: &HttpEndpoint, profile: &str) -> std::io::Result<PathBuf> {
    let path = endpoint_file().ok_or_else(|| std::io::Error::other("no HOME"))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let body = json!({
        "mcpServers": {"clawed-command": {
            "type": "http",
            "url": endpoint.url,
            "headers": {"Authorization": format!("Bearer {}", endpoint.token)},
        }},
        "profile": profile,
    });
    // Created afresh with mode 600, so the token is never readable by others,
    // not even for a moment, and an older file's wider mode is not kept.
    match std::fs::remove_file(&path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    use std::io::Write;
    options
        .open(&path)?
        .write_all(serde_json::to_string_pretty(&body).unwrap_or_default().as_bytes())?;
    Ok(path)
}
