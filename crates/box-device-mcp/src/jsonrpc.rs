//! JSON-RPC 2.0 handling and stdio transport.

use std::io::{self, Write};

use serde_json::{Value, json};

use crate::operations;
use crate::session::REMOTE_POOL;
use crate::tool_definitions::tool_definitions;
use crate::tools::call_tool;

/// Print MCP usage and return `true` when the first argument asks for help.
pub fn print_help_if_requested(args: &[String]) -> bool {
    match args.first().map(String::as_str) {
        Some("--help" | "-h" | "help") => {
            println!("Usage: box-device-mcp\nRun the box-device MCP server over stdio (30 tools).");
            true
        }
        _ => false,
    }
}

pub fn handle_json_rpc(req: &Value) -> Option<Value> {
    let Some(obj) = req.as_object() else {
        return Some(json!({
            "jsonrpc": "2.0",
            "id": Value::Null,
            "error": { "code": -32600, "message": "invalid request" }
        }));
    };
    let id = match obj.get("id") {
        Some(v) if !v.is_null() => v.clone(),
        _ => return None,
    };
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32600, "message": "invalid request: missing string 'method'" }
        }));
    };

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "box-device-mcp", "version": env!("CARGO_PKG_VERSION") }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let params = obj.get("params").cloned().unwrap_or(Value::Null);
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match call_tool(name, &args) {
                Ok(val) => Ok(json!({
                    "content": [{ "type": "text", "text": serde_json::to_string_pretty(&val).unwrap_or_default() }]
                })),
                Err(err) => Ok(json!({
                    "isError": true,
                    "content": [{ "type": "text", "text": err }]
                })),
            }
        }
        _ => Err((-32601, format!("method not found: {method}"))),
    };

    match result {
        Ok(res) => Some(json!({ "jsonrpc": "2.0", "id": id, "result": res })),
        Err((code, msg)) => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": msg }
        })),
    }
}

fn dispatch_json_payload(raw: &str) -> Option<Value> {
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::Array(items)) => {
            let responses: Vec<Value> = items.iter().filter_map(handle_json_rpc).collect();
            (!responses.is_empty()).then_some(Value::Array(responses))
        }
        Ok(val) => handle_json_rpc(&val),
        Err(err) => Some(json!({
            "jsonrpc": "2.0",
            "id": Value::Null,
            "error": { "code": -32700, "message": format!("parse error: {err}") }
        })),
    }
}

pub fn run_stdio() {
    if let Err(error) = ctrlc::set_handler(|| {
        operations::restore_stay_awake();
        if let Ok(mut pool) = REMOTE_POOL.lock() {
            pool.take();
        }
        std::process::exit(0);
    }) {
        eprintln!("could not register MCP shutdown handler: {error}");
    }
    let stdin = io::stdin();
    let mut reader = io::BufReader::new(stdin.lock());
    let mut stdout = io::stdout();
    let mut line = String::new();
    loop {
        line.clear();
        let Ok(n) = io::BufRead::read_line(&mut reader, &mut line) else {
            break;
        };
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let payload = if let Some(len_str) = trimmed
            .strip_prefix("Content-Length:")
            .or_else(|| trimmed.strip_prefix("content-length:"))
        {
            let Ok(content_len) = len_str.trim().parse::<usize>() else {
                continue;
            };
            loop {
                line.clear();
                match io::BufRead::read_line(&mut reader, &mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) if line.trim().is_empty() => break,
                    Ok(_) => {}
                }
            }
            if content_len > 16 * 1024 * 1024 {
                continue;
            }
            let mut buf = vec![0u8; content_len];
            if io::Read::read_exact(&mut reader, &mut buf).is_err() {
                break;
            }
            String::from_utf8_lossy(&buf).into_owned()
        } else {
            trimmed.to_owned()
        };

        if let Some(resp) = dispatch_json_payload(&payload) {
            let _ = writeln!(stdout, "{resp}");
            let _ = stdout.flush();
        }
    }
    operations::restore_stay_awake();
    if let Ok(mut pool) = REMOTE_POOL.lock() {
        pool.take();
    }
}
