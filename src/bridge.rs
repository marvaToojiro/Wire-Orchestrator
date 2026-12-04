// SPDX-License-Identifier: GPL-2.0-or-later
//! How an installed agent (and the Wireshark bridge) drive the window. The window listens on a
//! loopback TCP port (written to the settings folder) for one JSON request per line,
//! `{"tool": "wire_packets", "args": {...}}`, and answers `{"ok": true, "text": "..."}`.
//!
//! `wire-orchestrator-agent mcp` is the MCP server (stdio) an installed agent starts: it passes
//! each tool call to the window, opening the window first when it isn't running, and works on
//! its own (no window) only when the window can't be reached.

use crate::state::{self, Shared, UiRequest};
use crate::tools;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

fn connect() -> Option<TcpStream> {
    let port: u16 = std::fs::read_to_string(state::port_file()).ok()?.trim().parse().ok()?;
    let s = TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(500)).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(120)));
    Some(s)
}

fn ask(s: &mut TcpStream, req: &Value) -> Option<Value> {
    writeln!(s, "{req}").ok()?;
    let mut r = BufReader::new(s.try_clone().ok()?);
    let mut line = String::new();
    r.read_line(&mut line).ok()?;
    serde_json::from_str(&line).ok()
}

/// Listen for the agent (and for later starts of the app). Returns false when another window
/// already answers (it has been asked to come forward and to open `open` or take `context`).
pub fn serve(sh: Arc<Shared>, open: Option<&Path>, context: Option<&Path>) -> bool {
    let dir = state::support_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Some(mut s) = connect() {
        let req = match (context, open) {
            (Some(c), _) => json!({"tool": "_context", "args": {"path": c}}),
            (None, Some(p)) => json!({"tool": "wire_open_file", "args": {"path": p}}),
            _ => json!({"tool": "_raise", "args": {}}),
        };
        let _ = ask(&mut s, &req);
        if context.is_some() || open.is_some() {
            let _ = ask(&mut s, &json!({"tool": "_raise", "args": {}}));
        }
        return false;
    }
    let listener = match TcpListener::bind(("127.0.0.1", 0)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("{}: non riesco ad ascoltare l'agente: {e}", state::NAME);
            return true;
        }
    };
    if let Ok(addr) = listener.local_addr() {
        let _ = std::fs::write(state::port_file(), addr.port().to_string());
    }
    std::thread::Builder::new()
        .name("agente".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let sh = sh.clone();
                std::thread::spawn(move || handle(&sh, stream));
            }
        })
        .ok();
    true
}

/// Forget the port file (when the window closes).
pub fn stop_serving() {
    let _ = std::fs::remove_file(state::port_file());
}

fn handle(sh: &Shared, stream: TcpStream) {
    let Ok(mut w) = stream.try_clone() else { return };
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let req: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        let tool = req.get("tool").and_then(Value::as_str).unwrap_or("");
        let args = req.get("args").cloned().unwrap_or_else(|| json!({}));
        let reply = match tool {
            "_raise" => {
                sh.request(UiRequest::Raise);
                json!({"ok": true, "text": "ok"})
            }
            "_context" => {
                let path = args.get("path").and_then(Value::as_str).unwrap_or("");
                sh.request(UiRequest::Context(std::path::PathBuf::from(path)));
                json!({"ok": true, "text": "ok"})
            }
            "_ping" => json!({"ok": true, "text": state::VERSION}),
            _ => match tools::call(sh, tool, &args) {
                Ok(text) => json!({"ok": true, "text": text}),
                Err(text) => json!({"ok": false, "text": text}),
            },
        };
        if writeln!(w, "{reply}").is_err() {
            break;
        }
    }
}

// ---- `wire-orchestrator-agent mcp`: the agent's tool server ----

struct Remote {
    conn: Option<(TcpStream, BufReader<TcpStream>)>,
    launched: bool,
    local: Option<Arc<Shared>>,
}

impl Remote {
    fn connect(&mut self) -> bool {
        if self.conn.is_some() {
            return true;
        }
        if let Some(s) = connect() {
            if let Ok(r) = s.try_clone() {
                self.conn = Some((s, BufReader::new(r)));
                return true;
            }
        }
        false
    }

    /// Open the window (once) and wait for its port.
    fn launch(&mut self) -> bool {
        if self.launched {
            return false;
        }
        self.launched = true;
        let Ok(me) = std::env::current_exe() else { return false };
        let bundle = me.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(|p| p.to_path_buf());
        let started = match bundle {
            Some(b) if cfg!(target_os = "macos") => std::process::Command::new("open").arg(&b).spawn().is_ok(),
            _ => std::process::Command::new(&me).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().is_ok(),
        };
        if !started {
            return false;
        }
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(100));
            if self.connect() {
                return true;
            }
        }
        false
    }

    fn call(&mut self, tool: &str, args: &Value) -> Result<String, String> {
        if let Some(sh) = &self.local {
            return tools::call(sh, tool, args);
        }
        for _attempt in 0..2 {
            if !self.connect() && !self.launch() {
                break;
            }
            let Some((w, r)) = self.conn.as_mut() else { break };
            let req = json!({"tool": tool, "args": args});
            let mut line = String::new();
            let ok = writeln!(w, "{req}").is_ok() && r.read_line(&mut line).is_ok_and(|n| n > 0);
            if ok {
                let v: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
                let text = v.get("text").and_then(Value::as_str).unwrap_or("").to_owned();
                return if v.get("ok").and_then(Value::as_bool).unwrap_or(false) { Ok(text) } else { Err(text) };
            }
            self.conn = None;
        }
        let sh = Shared::new(true);
        self.local = Some(sh.clone());
        tools::call(&sh, tool, args).map(|t| format!("({} lavora senza finestra: non sono riuscito ad aprirla.)\n{t}", state::NAME))
    }
}

pub fn mcp_main() -> i32 {
    let mut remote = Remote { conn: None, launched: false, local: None };
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let result = match method {
            "initialize" => Some(json!({
                "protocolVersion": msg.pointer("/params/protocolVersion").and_then(Value::as_str).unwrap_or("2024-11-05"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "wire", "version": state::VERSION},
                "instructions": "Wire Orchestrator Agent lavora accanto a Wireshark. Questi strumenti guidano la sua finestra: catturare dal vivo, aprire file, filtrare, leggere pacchetti e flussi, statistiche, segnare pacchetti. La persona vede nella finestra quello che fai; filtro e segni si applicano in Wireshark dal suo menu Strumenti."
            })),
            "tools/list" => Some(json!({"tools": tools::tool_list()})),
            "tools/call" => {
                let name = msg.pointer("/params/name").and_then(Value::as_str).unwrap_or("");
                let args = msg.pointer("/params/arguments").cloned().unwrap_or_else(|| json!({}));
                Some(match remote.call(name, &args) {
                    Ok(text) => json!({"content": [{"type": "text", "text": text}]}),
                    Err(text) => json!({"content": [{"type": "text", "text": text}], "isError": true}),
                })
            }
            "ping" => Some(json!({})),
            _ => None,
        };
        let Some(id) = id else { continue };
        let reply = match result {
            Some(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            None => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("metodo sconosciuto: {method}")}}),
        };
        if writeln!(out, "{reply}").is_err() || out.flush().is_err() {
            break;
        }
    }
    0
}
