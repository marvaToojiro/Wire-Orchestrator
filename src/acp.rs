// SPDX-License-Identifier: GPL-2.0-or-later
//! An installed coding agent, on the Agent Client Protocol (ACP): Claude Code, Codex, OpenCode
//! or Gemini CLI, each through its ACP program. The app opens one session in which its own
//! tools are an MCP server (`wire-orchestrator-agent mcp`, which drives this window through its
//! port), gives it the orchestrator's instructions, and talks to it in JSON-RPC over the
//! program's standard input and output.

use crate::engine::{Event, PermOption, clip};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgentKind {
    pub id: &'static str,
    pub title: &'static str,
    /// The agent's own program: it must be on this computer, signed in.
    pub needs: &'static str,
    pub command: &'static str,
    pub args: &'static [&'static str],
    /// What to type in the Terminal to sign in.
    pub login: &'static str,
}

pub const AGENTS: [AgentKind; 4] = [
    AgentKind { id: "claude", title: "Claude Code", needs: "claude", command: "npx", args: &["-y", "@agentclientprotocol/claude-agent-acp"], login: "claude, then /login" },
    AgentKind { id: "codex", title: "Codex", needs: "codex", command: "npx", args: &["-y", "@agentclientprotocol/codex-acp"], login: "codex login" },
    AgentKind { id: "opencode", title: "OpenCode", needs: "opencode", command: "opencode", args: &["acp"], login: "opencode auth login" },
    AgentKind { id: "gemini", title: "Gemini CLI", needs: "gemini", command: "gemini", args: &["--experimental-acp"], login: "gemini" },
];

pub fn agent(id: &str) -> Option<AgentKind> {
    AGENTS.iter().copied().find(|a| a.id == id)
}

fn exe(program: &str) -> Vec<String> {
    if cfg!(windows) { vec![format!("{program}.cmd"), format!("{program}.exe"), program.to_owned()] } else { vec![program.to_owned()] }
}

/// A program on the PATH, or in the usual places for programs installed with npm, Homebrew or
/// their own installers.
pub fn find(program: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    for extra in [".local/bin", ".npm-global/bin", ".bun/bin", ".volta/bin", ".opencode/bin", ".cargo/bin", "AppData/Roaming/npm"] {
        dirs.push(home.join(extra));
    }
    dirs.extend([PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin")]);
    dirs.into_iter().flat_map(|d| exe(program).into_iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

pub fn installed(a: &AgentKind) -> bool {
    find(a.needs).is_some() && find(a.command).is_some()
}

pub fn first_installed() -> Option<AgentKind> {
    AGENTS.iter().copied().find(installed)
}

type Pending = Arc<Mutex<HashMap<u64, Sender<Result<Value, Value>>>>>;

pub struct Conn {
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    child: Arc<Mutex<Option<Child>>>,
    next: Arc<AtomicU64>,
    pending: Pending,
    session: Arc<Mutex<Option<String>>>,
    tx: Sender<Event>,
    pub events: Receiver<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

pub struct Setup {
    pub kind: AgentKind,
    pub cwd: PathBuf,
    pub mcp: Vec<Value>,
    pub instructions: String,
    pub model: Option<String>,
    pub meta: Option<Value>,
}

/// The stdio MCP server entry for a program, as `session/new` takes it.
pub fn mcp_stdio(name: &str, command: &Path, args: &[&str], env: &[(&str, String)]) -> Value {
    let env: Vec<Value> = env.iter().map(|(k, v)| json!({"name": k, "value": v})).collect();
    json!({"name": name, "command": command, "args": args, "env": env})
}

fn input_line(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Object(m) if m.is_empty() => String::new(),
        Value::Object(m) => clip(&m.iter().map(|(k, v)| format!("{k}: {}", v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()))).collect::<Vec<_>>().join(", "), 140),
        other => clip(&other.to_string(), 140),
    }
}

fn content_text(v: &Value) -> Option<String> {
    let list = v.as_array()?;
    let mut s = String::new();
    for c in list {
        if let Some(t) = c.pointer("/content/text").and_then(Value::as_str) {
            s.push_str(t);
            s.push('\n');
        } else if c.get("type").and_then(Value::as_str) == Some("diff") {
            s.push_str(&format!("modifica {}\n", c.get("path").and_then(Value::as_str).unwrap_or("")));
        }
    }
    let s = s.trim().trim_matches('`').trim().to_owned();
    (!s.is_empty()).then(|| clip(&s, 400))
}

fn tool_name(u: &Value) -> String {
    u.pointer("/_meta/claudeCode/toolName").and_then(Value::as_str).or_else(|| u.get("name").and_then(Value::as_str)).unwrap_or("").to_owned()
}

/// One `session/update` as an event (None for what the window doesn't show).
pub fn parse_update(u: &Value) -> Option<Event> {
    let s = |k: &str| u.get(k).and_then(Value::as_str).map(str::to_owned);
    match u.get("sessionUpdate").and_then(Value::as_str)? {
        "agent_message_chunk" => u.pointer("/content/text").and_then(Value::as_str).map(|t| Event::Text(t.to_owned())),
        "agent_thought_chunk" => u.pointer("/content/text").and_then(Value::as_str).map(|t| Event::Thought(t.to_owned())),
        "tool_call" => Some(Event::Tool {
            id: s("toolCallId")?,
            name: tool_name(u),
            title: s("title").unwrap_or_default(),
            kind: s("kind").unwrap_or_default(),
            status: s("status").unwrap_or_else(|| "pending".into()),
            detail: u.get("rawInput").map(input_line).unwrap_or_default(),
        }),
        "tool_call_update" => Some(Event::ToolUpdate {
            id: s("toolCallId")?,
            status: s("status"),
            title: s("title"),
            detail: u.get("content").and_then(content_text).or_else(|| u.get("rawInput").map(input_line).filter(|d| !d.is_empty())),
        }),
        "plan" => Some(Event::Plan(
            u.get("entries")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|e| {
                            let status = match e.get("status").and_then(Value::as_str).unwrap_or("pending") {
                                "completed" => "done",
                                "in_progress" => "doing",
                                _ => "todo",
                            };
                            (e.get("content").and_then(Value::as_str).unwrap_or("").to_owned(), status.to_owned())
                        })
                        .collect()
                })
                .unwrap_or_default(),
        )),
        "usage_update" => u.pointer("/cost/amount").and_then(Value::as_f64).map(Event::Cost),
        "config_option_update" => models(u.get("configOptions")?),
        _ => None,
    }
}

fn models(options: &Value) -> Option<Event> {
    let m = options.as_array()?.iter().find(|o| o.get("category").and_then(Value::as_str) == Some("model") || o.get("id").and_then(Value::as_str) == Some("model"))?;
    let choices = m.get("options").and_then(Value::as_array)?.iter().filter_map(|o| Some((o.get("value")?.as_str()?.to_owned(), o.get("name").and_then(Value::as_str).unwrap_or("").to_owned()))).collect();
    Some(Event::Models { config: m.get("id").and_then(Value::as_str).unwrap_or("model").to_owned(), choices, current: m.get("currentValue").and_then(Value::as_str).unwrap_or("").to_owned() })
}

pub fn parse_permission(id: Value, p: &Value) -> Event {
    let tc = p.get("toolCall").cloned().unwrap_or(Value::Null);
    let options = p
        .get("options")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|o| PermOption { id: o.get("optionId").and_then(Value::as_str).unwrap_or("").to_owned(), name: o.get("name").and_then(Value::as_str).unwrap_or("").to_owned(), kind: o.get("kind").and_then(Value::as_str).unwrap_or("").to_owned() }).collect())
        .unwrap_or_default();
    let title = tc.get("title").and_then(Value::as_str).unwrap_or("").to_owned();
    let name = tool_name(&tc);
    Event::Permission { id, name: if name.is_empty() { title.clone() } else { name }, title, detail: tc.get("rawInput").map(input_line).unwrap_or_default(), options }
}

impl Conn {
    pub fn start(setup: Setup, wake: Arc<dyn Fn() + Send + Sync>) -> Conn {
        let (tx, events) = channel();
        let conn = Conn { stdin: Arc::new(Mutex::new(None)), child: Arc::new(Mutex::new(None)), next: Arc::new(AtomicU64::new(1)), pending: Arc::new(Mutex::new(HashMap::new())), session: Arc::new(Mutex::new(None)), tx, events, wake };
        let me = conn.handle();
        std::thread::spawn(move || me.open(setup));
        conn
    }

    fn handle(&self) -> Conn {
        let (_, events) = channel();
        Conn { stdin: self.stdin.clone(), child: self.child.clone(), next: self.next.clone(), pending: self.pending.clone(), session: self.session.clone(), tx: self.tx.clone(), events, wake: self.wake.clone() }
    }

    fn emit(&self, e: Event) {
        let _ = self.tx.send(e);
        (self.wake)();
    }

    fn open(self, setup: Setup) {
        let kind = setup.kind;
        let Some(program) = find(kind.command) else {
            self.emit(Event::Failed(crate::tf!("Non trovo «{}» su questo computer: serve per avviare {}.", "I cannot find «{}» on this computer: it is needed to start {}.", kind.command, kind.title)));
            return;
        };
        if find(kind.needs).is_none() {
            self.emit(Event::Failed(crate::tf!("{} non è installato su questo computer.", "{} is not installed on this computer.", kind.title)));
            return;
        }
        self.emit(Event::Status(if kind.command == "npx" { crate::tf!("Avvio {} (la prima volta scarica il suo programma ACP, serve la rete)…", "Starting {} (the first time it downloads its ACP program, the network is needed)…", kind.title) } else { crate::tf!("Avvio {}…", "Starting {}…", kind.title) }));
        let mut cmd = Command::new(&program);
        cmd.args(kind.args).current_dir(&setup.cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(dir) = program.parent() {
            let path = std::env::var_os("PATH").unwrap_or_default();
            let mut all: Vec<PathBuf> = vec![dir.to_path_buf()];
            all.extend(std::env::split_paths(&path));
            if let Ok(joined) = std::env::join_paths(all) {
                cmd.env("PATH", joined);
            }
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.emit(Event::Failed(crate::tf!("Non riesco ad avviare {}: {e}", "Cannot start {}: {e}", kind.title)));
                return;
            }
        };
        let out = child.stdout.take();
        let err = child.stderr.take();
        *self.stdin.lock().unwrap_or_else(|e| e.into_inner()) = child.stdin.take();
        *self.child.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);
        let tail = Arc::new(Mutex::new(String::new()));
        if let Some(mut err) = err {
            let tail = tail.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                while let Ok(n) = err.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    let mut t = tail.lock().unwrap_or_else(|e| e.into_inner());
                    t.push_str(&String::from_utf8_lossy(&buf[..n]));
                    if t.len() > 6000 {
                        let cut = t.len() - 4000;
                        let cut = (cut..t.len()).find(|i| t.is_char_boundary(*i)).unwrap_or(0);
                        t.replace_range(..cut, "");
                    }
                }
            });
        }
        if let Some(out) = out {
            let me = self.handle();
            let tail = tail.clone();
            std::thread::spawn(move || me.read(out, tail));
        }
        let init = self.call("initialize", json!({"protocolVersion": 1, "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false}}), Duration::from_secs(240));
        let init = match init {
            Ok(v) => v,
            Err(e) => {
                self.emit(Event::Failed(crate::tf!("{} non ha risposto all'avvio: {}", "{} did not answer at start: {}", kind.title, error_text(&e, &tail))));
                self.kill();
                return;
            }
        };
        let version = init.pointer("/agentInfo/version").and_then(Value::as_str).unwrap_or("").to_owned();
        let system_prompt = init.pointer("/agentCapabilities/sessionCapabilities/systemPrompt").is_some();
        let takes = |t: &str| init.pointer(&format!("/agentCapabilities/mcpCapabilities/{t}")).and_then(Value::as_bool) == Some(true);
        let servers: Vec<Value> = setup.mcp.iter().filter(|m| m.get("type").and_then(Value::as_str).is_none_or(takes)).cloned().collect();
        let mut params = json!({"cwd": setup.cwd, "mcpServers": servers});
        if let Some(meta) = &setup.meta {
            params["_meta"] = meta.clone();
        }
        if system_prompt && !setup.instructions.is_empty() {
            params["systemPrompt"] = json!({"mode": "append", "content": [{"type": "text", "text": setup.instructions}]});
        }
        let new = match self.call("session/new", params, Duration::from_secs(120)) {
            Ok(v) => v,
            Err(e) => {
                let text = error_text(&e, &tail);
                let auth = e.get("code").and_then(Value::as_i64) == Some(-32000) || text.to_lowercase().contains("auth") || text.to_lowercase().contains("login");
                self.emit(Event::Failed(if auth { crate::tf!("{} chiede di accedere: apri il Terminale e scrivi {}; poi riprova. ({text})", "{} asks you to log in: open the Terminal and type {}; then try again. ({text})", kind.title, kind.login) } else { crate::tf!("{} non ha aperto la sessione: {text}", "{} did not open the session: {text}", kind.title) }));
                self.kill();
                return;
            }
        };
        let Some(sid) = new.get("sessionId").and_then(Value::as_str).map(str::to_owned) else {
            self.emit(Event::Failed(crate::tf!("{} non ha dato un numero di sessione.", "{} gave no session number.", kind.title)));
            self.kill();
            return;
        };
        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(sid.clone());
        let modes: Vec<String> = new.pointer("/modes/availableModes").and_then(Value::as_array).map(|a| a.iter().filter_map(|m| m.get("id").and_then(Value::as_str).map(str::to_owned)).collect()).unwrap_or_default();
        if modes.iter().any(|m| m == "default") && new.pointer("/modes/currentModeId").and_then(Value::as_str) != Some("default") {
            let _ = self.call("session/set_mode", json!({"sessionId": sid, "modeId": "default"}), Duration::from_secs(30));
        }
        let mut model_event = new.get("configOptions").and_then(models);
        if let (Some(want), Some(Event::Models { config, choices, current })) = (setup.model.as_deref(), model_event.as_ref()) {
            if want != current && choices.iter().any(|(v, _)| v == want) {
                if let Ok(r) = self.call("session/set_config_option", json!({"sessionId": sid, "configId": config, "value": want}), Duration::from_secs(30)) {
                    model_event = r.get("configOptions").and_then(models).or(model_event);
                }
            }
        }
        if let Some(m) = model_event {
            self.emit(m);
        }
        self.emit(Event::Ready { agent: kind.title.to_owned(), version, system_prompt });
    }

    fn read(self, out: std::process::ChildStdout, tail: Arc<Mutex<String>>) {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
            let method = msg.get("method").and_then(Value::as_str);
            let id = msg.get("id").cloned();
            match (method, id) {
                (None, Some(id)) => {
                    let Some(n) = id.as_u64() else { continue };
                    if let Some(tx) = self.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&n) {
                        let _ = tx.send(match msg.get("error") {
                            Some(e) => Err(e.clone()),
                            None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
                        });
                    }
                }
                (Some("session/request_permission"), Some(id)) => {
                    let p = msg.get("params").cloned().unwrap_or(Value::Null);
                    self.emit(parse_permission(id, &p));
                }
                (Some(_), Some(id)) => self.send(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Wire Orchestrator Agent does not offer this method"}})),
                (Some("session/update"), None) => {
                    if let Some(e) = msg.pointer("/params/update").and_then(parse_update) {
                        self.emit(e);
                    }
                }
                _ => {}
            }
        }
        for (_, tx) in self.pending.lock().unwrap_or_else(|e| e.into_inner()).drain() {
            let _ = tx.send(Err(json!({"message": crate::t!("il programma dell'agente si è chiuso", "the agent's program closed")})));
        }
        std::thread::sleep(Duration::from_millis(150));
        let t = tail.lock().unwrap_or_else(|e| e.into_inner()).clone();
        self.emit(Event::Closed(last_lines(&t, 4)));
    }

    fn send(&self, v: Value) {
        if let Some(s) = self.stdin.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            let _ = writeln!(s, "{v}");
            let _ = s.flush();
        }
    }

    fn request(&self, method: &str, params: Value) -> Receiver<Result<Value, Value>> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = channel();
        self.pending.lock().unwrap_or_else(|e| e.into_inner()).insert(id, tx);
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        rx
    }

    fn call(&self, method: &str, params: Value, wait: Duration) -> Result<Value, Value> {
        self.request(method, params).recv_timeout(wait).unwrap_or_else(|_| Err(json!({"message": crate::t!("nessuna risposta in tempo", "no answer in time")})))
    }

    pub fn session(&self) -> Option<String> {
        self.session.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn prompt(&self, blocks: Vec<String>) {
        let Some(sid) = self.session() else {
            self.emit(Event::TurnEnd { stop: "error".into(), error: Some(crate::t!("la sessione non è aperta", "the session is not open").into()) });
            return;
        };
        let prompt: Vec<Value> = blocks.into_iter().filter(|b| !b.is_empty()).map(|t| json!({"type": "text", "text": t})).collect();
        let rx = self.request("session/prompt", json!({"sessionId": sid, "prompt": prompt}));
        let me = self.handle();
        std::thread::spawn(move || {
            let e = match rx.recv() {
                Ok(Ok(v)) => Event::TurnEnd { stop: v.get("stopReason").and_then(Value::as_str).unwrap_or("end_turn").to_owned(), error: None },
                Ok(Err(e)) => Event::TurnEnd { stop: "error".into(), error: Some(e.get("message").and_then(Value::as_str).unwrap_or(crate::t!("errore", "error")).to_owned()) },
                Err(_) => Event::TurnEnd { stop: "error".into(), error: Some(crate::t!("il programma dell'agente si è chiuso", "the agent's program closed").into()) },
            };
            me.emit(e);
        });
    }

    pub fn cancel(&self) {
        if let Some(sid) = self.session() {
            self.send(json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": sid}}));
        }
    }

    pub fn answer_permission(&self, id: &Value, option: Option<&str>) {
        let outcome = match option {
            Some(o) => json!({"outcome": "selected", "optionId": o}),
            None => json!({"outcome": "cancelled"}),
        };
        self.send(json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": outcome}}));
    }

    pub fn set_option(&self, config: &str, value: &str) {
        let Some(sid) = self.session() else { return };
        let rx = self.request("session/set_config_option", json!({"sessionId": sid, "configId": config, "value": value}));
        let me = self.handle();
        std::thread::spawn(move || {
            if let Ok(Ok(v)) = rx.recv_timeout(Duration::from_secs(30)) {
                if let Some(e) = v.get("configOptions").and_then(models) {
                    me.emit(e);
                }
            }
        });
    }

    pub fn kill(&self) {
        *self.stdin.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if let Some(mut c) = self.child.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn error_text(e: &Value, tail: &Arc<Mutex<String>>) -> String {
    let mut s = e.get("message").and_then(Value::as_str).unwrap_or(crate::t!("errore", "error")).to_owned();
    if let Some(d) = e.get("data") {
        let d = d.as_str().map(str::to_owned).unwrap_or_else(|| d.to_string());
        if !d.is_empty() && d != "null" {
            s.push_str(&format!(" ({})", clip(&d, 200)));
        }
    }
    let t = last_lines(&tail.lock().unwrap_or_else(|e| e.into_inner()), 3);
    if !t.is_empty() {
        s.push_str(&format!(" — {t}"));
    }
    s
}

fn last_lines(s: &str, n: usize) -> String {
    let lines: Vec<&str> = s.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    clip(&lines[lines.len().saturating_sub(n)..].join(" · "), 500)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_become_events() {
        let t = parse_update(&json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Ciao"}}));
        assert!(matches!(t, Some(Event::Text(s)) if s == "Ciao"));
        let tc = parse_update(&json!({"_meta": {"claudeCode": {"toolName": "mcp__wire__wire_status"}}, "toolCallId": "t1", "sessionUpdate": "tool_call", "rawInput": {"filter": "dns"}, "status": "pending", "title": "wire: wire_status", "kind": "other"}));
        match tc {
            Some(Event::Tool { id, name, detail, .. }) => assert_eq!((id.as_str(), name.as_str(), detail.as_str()), ("t1", "mcp__wire__wire_status", "filter: dns")),
            other => panic!("{other:?}"),
        }
        let plan = parse_update(&json!({"sessionUpdate": "plan", "entries": [{"content": "Catturare", "priority": "high", "status": "completed"}, {"content": "Filtrare", "priority": "high", "status": "in_progress"}]}));
        assert!(matches!(plan, Some(Event::Plan(p)) if p == vec![("Catturare".to_owned(), "done".to_owned()), ("Filtrare".to_owned(), "doing".to_owned())]));
        let cost = parse_update(&json!({"sessionUpdate": "usage_update", "cost": {"amount": 0.0083, "currency": "USD"}}));
        assert!(matches!(cost, Some(Event::Cost(c)) if (c - 0.0083).abs() < 1e-9));
    }

    #[test]
    fn permissions_are_read() {
        let p = parse_permission(json!(7), &json!({"toolCall": {"toolCallId": "t", "name": "mcp__wire__wire_filter", "title": "wire: wire_filter", "rawInput": {"filter": "dns"}}, "options": [{"optionId": "allow-once", "name": "Yes", "kind": "allow_once"}]}));
        let Event::Permission { id, name, options, .. } = p else { panic!() };
        assert_eq!((id, name.as_str()), (json!(7), "mcp__wire__wire_filter"));
        assert_eq!(crate::engine::auto_option("wire", &name, &options).as_deref(), Some("allow-once"));
    }
}
