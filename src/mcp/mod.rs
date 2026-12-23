//! The MCP server: lets Claude (or any MCP client) read and edit Order Studio data.
//!
//! JSON-RPC 2.0, one message per line, over stdin and stdout. It opens the same database as the app through the
//! same [`crate::store`], so the app does not have to be running; an open window notices the changes by itself.
mod schema;
mod tools;

use std::io::{BufRead, Write};

use serde_json::{Value, json};

use crate::fail::Res;
use crate::paths::Paths;
use crate::session::Session;

const TOOLS: &str = include_str!("tools.json");
const INSTRUCTIONS: &str = include_str!("instructions.txt");
const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub fn serve(paths: Paths) -> Res<()> {
    let mut server = Server::new(paths);
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().split(b'\n') {
        let line = line?;
        if line.trim_ascii().is_empty() {
            continue;
        }
        if let Some(answer) = server.handle_line(&line) {
            writeln!(out, "{answer}")?;
            out.flush()?;
        }
    }
    Ok(())
}

pub struct Server {
    paths: Paths,
    session: Option<Session>,
    tools: Value,
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

impl Server {
    pub fn new(paths: Paths) -> Self {
        Self { paths, session: None, tools: serde_json::from_str(TOOLS).expect("tools.json is valid") }
    }

    pub fn handle_line(&mut self, line: &[u8]) -> Option<Value> {
        match serde_json::from_slice::<Value>(line) {
            Ok(Value::Array(batch)) => {
                let answers: Vec<Value> = batch.iter().filter_map(|m| self.handle(m)).collect();
                (!answers.is_empty()).then(|| answers.into())
            }
            Ok(message) => self.handle(&message),
            Err(e) => Some(error(&Value::Null, -32700, &format!("Parse error: {e}"))),
        }
    }

    fn handle(&mut self, m: &Value) -> Option<Value> {
        let id = m.get("id")?; // notifications get no answer
        let Some(method) = m["method"].as_str() else {
            // an answer to a request: this server never asks anything
            return (m.get("result").is_none() && m.get("error").is_none()).then(|| error(id, -32600, "Invalid request"));
        };
        let result = match method {
            "initialize" => {
                let asked = m["params"]["protocolVersion"].as_str().unwrap_or("");
                json!({
                    "protocolVersion": if VERSIONS.contains(&asked) { asked } else { VERSIONS[0] },
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "order-studio", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": INSTRUCTIONS,
                })
            }
            "ping" => json!({}),
            "tools/list" => json!({ "tools": self.tools }),
            "tools/call" => {
                let name = m["params"]["name"].as_str().unwrap_or("");
                let Some(tool) = self.tools.as_array().and_then(|t| t.iter().find(|t| t["name"] == name)) else {
                    return Some(error(id, -32602, &format!("Tool {name} not found")));
                };
                let args = schema::check(&tool["inputSchema"], &m["params"]["arguments"]);
                let result = args.map_err(|e| format!("Invalid arguments for tool {name}: {e}").into()).and_then(|args| self.call(name, args));
                match result {
                    Ok(Value::String(text)) => json!({ "content": [{ "type": "text", "text": text }] }),
                    Ok(data) => json!({ "content": [{ "type": "text", "text": data.to_string() }] }),
                    Err(e) => json!({ "content": [{ "type": "text", "text": format!("Error: {e}") }], "isError": true }),
                }
            }
            _ => return Some(error(id, -32601, "Method not found")),
        };
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    }

    fn call(&mut self, name: &str, args: crate::value::Row) -> Res<Value> {
        if let Some(s) = &mut self.session {
            s.refresh()?;
        } else {
            self.session = Some(Session::open(self.paths.clone())?);
        }
        tools::call(self.session.as_mut().expect("opened above"), name, args)
    }
}
