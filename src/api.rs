// SPDX-License-Identifier: GPL-2.0-or-later
//! The agent inside the app: the orchestrator's loop runs here and talks to a model provider
//! over HTTP (Anthropic's Messages API, or any OpenAI-compatible chat API: OpenAI, OpenRouter,
//! Mistral, Gemini, DeepSeek, LM Studio, Ollama).
//!
//! - The tools are called directly in the window (`tools::call`), so what the agent does shows
//!   at once.
//! - The team works inside the app too: the orchestrator hands a part of the analysis to a sub
//!   agent with the `team` tool; each sub agent runs its own loop with its role and the
//!   read-only tools, and gives back its findings. Several `team` calls in one answer run in
//!   parallel. The plan is the `piano` tool.
//! - Keys stay in the Keychain (or the private key file), never in the preferences; an
//!   environment variable (ANTHROPIC_API_KEY, OPENAI_API_KEY…) also works.
//!
//! The session speaks the same events as the installed agents (`engine::Event`).

use crate::engine::{Event, PermOption, clip};
use crate::keys;
use crate::state::Shared;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Steps a turn may take when the person set no limit.
pub const DEFAULT_STEPS: u32 = 40;
/// Steps a sub agent may take.
const SUB_STEPS: u32 = 16;
/// What one answer may write.
const MAX_TOKENS: u32 = 8192;

/// An agent reached over HTTP, as the person added it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiAgent {
    pub id: String,
    pub name: String,
    /// `anthropic` or `openai` (chat completions).
    pub protocol: String,
    /// Base address, e.g. `https://api.anthropic.com/v1`.
    pub url: String,
    pub model: String,
    pub needs_key: bool,
}

pub struct Preset {
    pub name: &'static str,
    pub protocol: &'static str,
    pub url: &'static str,
    pub model: &'static str,
    pub needs_key: bool,
    pub env: &'static str,
}

pub const PRESETS: &[Preset] = &[
    Preset { name: "Anthropic", protocol: "anthropic", url: "https://api.anthropic.com/v1", model: "claude-sonnet-5-5", needs_key: true, env: "ANTHROPIC_API_KEY" },
    Preset { name: "OpenAI", protocol: "openai", url: "https://api.openai.com/v1", model: "", needs_key: true, env: "OPENAI_API_KEY" },
    Preset { name: "OpenRouter", protocol: "openai", url: "https://openrouter.ai/api/v1", model: "", needs_key: true, env: "OPENROUTER_API_KEY" },
    Preset { name: "Mistral AI", protocol: "openai", url: "https://api.mistral.ai/v1", model: "", needs_key: true, env: "MISTRAL_API_KEY" },
    Preset { name: "Google Gemini", protocol: "openai", url: "https://generativelanguage.googleapis.com/v1beta/openai", model: "", needs_key: true, env: "GEMINI_API_KEY" },
    Preset { name: "DeepSeek", protocol: "openai", url: "https://api.deepseek.com", model: "deepseek-chat", needs_key: true, env: "DEEPSEEK_API_KEY" },
    Preset { name: "LM Studio (on this computer)", protocol: "openai", url: "http://localhost:1234/v1", model: "", needs_key: false, env: "" },
    Preset { name: "Ollama (on this computer)", protocol: "openai", url: "http://localhost:11434/v1", model: "", needs_key: false, env: "" },
    Preset { name: "Your own server or another service (OpenAI compatible)", protocol: "openai", url: "", model: "", needs_key: false, env: "" },
];

/// Inference servers people run themselves, at the address each one listens on when nobody
/// changed it: looked for on this computer when the settings open.
pub const LOCAL_SERVERS: &[(&str, &str)] = &[
    ("LM Studio", "http://localhost:1234/v1"),
    ("Ollama", "http://localhost:11434/v1"),
    ("llama.cpp or LocalAI", "http://localhost:8080/v1"),
    ("vLLM", "http://localhost:8000/v1"),
    ("Jan", "http://localhost:1337/v1"),
    ("text-generation-webui", "http://localhost:5000/v1"),
    ("KoboldCpp", "http://localhost:5001/v1"),
];

/// A service's address as the person may type it, made into the base address the requests
/// are built on: a scheme when there is none (http for an address of the local network, https
/// otherwise), no final slash, and none of the paths this program adds itself.
pub fn normalize_url(typed: &str) -> String {
    let mut u = typed.trim().trim_end_matches('/').to_owned();
    if u.is_empty() {
        return u;
    }
    if !u.contains("://") {
        let scheme = if host_is_private(&u) { "http" } else { "https" };
        u = format!("{scheme}://{u}");
    }
    for tail in ["/chat/completions", "/completions", "/messages", "/models"] {
        if let Some(cut) = u.strip_suffix(tail) {
            u = cut.trim_end_matches('/').to_owned();
            break;
        }
    }
    u
}

/// The host of an address (no scheme, port, path or user).
fn host_of(url: &str) -> String {
    let rest = url.split("://").last().unwrap_or(url);
    let rest = rest.split(['/', '?', '#']).next().unwrap_or("");
    let rest = rest.rsplit('@').next().unwrap_or(rest);
    if let Some(v6) = rest.strip_prefix('[') {
        return v6.split(']').next().unwrap_or("").to_ascii_lowercase();
    }
    rest.split(':').next().unwrap_or("").to_ascii_lowercase()
}

fn host_is_loopback(url: &str) -> bool {
    let h = host_of(url);
    h == "localhost" || h == "::1" || h.starts_with("127.") || h.ends_with(".localhost")
}

/// This computer, or an address of a private network (10/8, 172.16/12, 192.168/16, link-local,
/// a name without dots or under .local, .lan, .home.arpa, .internal).
fn host_is_private(url: &str) -> bool {
    let h = host_of(url);
    if host_is_loopback(url) || !h.contains('.') && !h.contains(':') {
        return true;
    }
    if [".local", ".lan", ".home.arpa", ".internal"].iter().any(|s| h.ends_with(s)) || h.starts_with("fe80:") || h.starts_with("fd") && h.contains(':') {
        return true;
    }
    let n: Vec<u8> = h.split('.').filter_map(|x| x.parse().ok()).collect();
    n.len() == 4 && h.split('.').count() == 4 && (n[0] == 10 || (n[0] == 172 && (16..32).contains(&n[1])) || (n[0] == 192 && n[1] == 168) || (n[0] == 169 && n[1] == 254))
}

/// What the person should know about where the packets' content goes with this address: said
/// when it leaves this computer without encryption.
pub fn exposure_note(url: &str) -> Option<String> {
    if url.starts_with("http://") && !host_is_loopback(url) {
        let where_ = if host_is_private(url) { crate::t!("della rete locale", "on the local network") } else { crate::t!("su Internet", "on the Internet") };
        return Some(crate::tf!("Attenzione: {} è un altro computer {where_} e l'indirizzo non è cifrato (http). Quello che l'agente legge dai pacchetti viaggia in chiaro fino a quel server.", "Warning: {} is another computer {where_} and the address is not encrypted (http). What the agent reads from the packets travels in clear to that server.", host_of(url)));
    }
    None
}

/// The models of a service whose address may lack its `/v1`: the address as given first, then
/// with `/v1`. Returns the address that answered.
pub fn find_models(agent: &ApiAgent, key: Option<&str>, transport: &Transport, timeout_s: u64) -> Result<(String, Vec<(String, String)>), String> {
    let base = normalize_url(&agent.url);
    let mut tries = vec![base.clone()];
    if agent.protocol != "anthropic" && !base.is_empty() && !base.ends_with("/v1") {
        tries.push(format!("{base}/v1"));
    }
    let mut first_error = None;
    for url in tries {
        let a = ApiAgent { url: url.clone(), ..agent.clone() };
        match list_models_within(&a, key, transport, timeout_s) {
            Ok(models) => return Ok((url, models)),
            Err(e) => {
                first_error.get_or_insert(e);
            }
        }
    }
    Err(first_error.unwrap_or_else(|| crate::t!("manca l'indirizzo del servizio", "the address of the service is missing").into()))
}

impl ApiAgent {
    fn env_var(&self) -> Option<&'static str> {
        let base = self.url.trim_end_matches('/');
        PRESETS.iter().find(|p| !p.env.is_empty() && p.url.trim_end_matches('/') == base).map(|p| p.env)
    }

    /// Where the key is, in words (for the settings).
    pub fn key_state(&self) -> String {
        if !self.needs_key {
            return crate::t!("non serve una chiave", "no key needed").into();
        }
        if keys::get(&self.id).is_some() {
            return crate::tf!("chiave nel {}", "key in the {}", keys::place());
        }
        match self.env_var().filter(|v| std::env::var(v).is_ok_and(|k| !k.trim().is_empty())) {
            Some(v) => crate::tf!("chiave da {v}", "key from {v}"),
            None => crate::t!("manca la chiave", "the key is missing").into(),
        }
    }

    /// The key to send: the stored one, else the environment's.
    pub fn key(&self) -> Option<String> {
        if !self.needs_key {
            return None;
        }
        keys::get(&self.id).or_else(|| self.env_var().and_then(|v| std::env::var(v).ok()).map(|k| k.trim().to_owned()).filter(|k| !k.is_empty()))
    }

    fn endpoint(&self, path: &str) -> String {
        format!("{}/{}", self.url.trim_end_matches('/'), path.trim_start_matches('/'))
    }

    fn headers(&self, key: Option<&str>) -> Vec<(String, String)> {
        let mut h = vec![("Content-Type".to_owned(), "application/json".to_owned())];
        if self.protocol == "anthropic" {
            h.push(("anthropic-version".into(), "2023-06-01".into()));
            if let Some(k) = key {
                h.push(("x-api-key".into(), k.to_owned()));
            }
        } else if let Some(k) = key {
            h.push(("Authorization".into(), format!("Bearer {k}")));
        }
        h
    }
}

/// A fresh id for a new agent.
pub fn new_id(name: &str, taken: &[ApiAgent]) -> String {
    let base: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>().split('-').filter(|s| !s.is_empty()).take(3).collect::<Vec<_>>().join("-");
    let base = if base.is_empty() { "agente".to_owned() } else { base };
    let mut id = base.clone();
    let mut n = 2;
    while taken.iter().any(|a| a.id == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

// ------------------------------------------------------------------------------------- HTTP

pub type Transport = Arc<dyn Fn(&HttpRequest) -> Result<Value, String> + Send + Sync>;

pub struct HttpRequest {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Value>,
    pub child: Arc<Mutex<Option<Child>>>,
    pub timeout_s: u64,
}

fn curl_program() -> PathBuf {
    for p in ["/usr/bin/curl", "/opt/homebrew/bin/curl", "/usr/local/bin/curl", r"C:\Windows\System32\curl.exe"] {
        if std::path::Path::new(p).is_file() {
            return PathBuf::from(p);
        }
    }
    PathBuf::from("curl")
}

/// The real transport: curl, with the headers (the key among them) in a private file that is
/// removed as soon as the request ends, never on the command line.
pub fn curl_transport() -> Transport {
    Arc::new(|r: &HttpRequest| {
        static N: AtomicU64 = AtomicU64::new(0);
        let hfile = std::env::temp_dir().join(format!("woa-h-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let mut text = String::new();
        for (k, v) in &r.headers {
            text.push_str(&format!("{k}: {v}\n"));
        }
        {
            let mut o = std::fs::OpenOptions::new();
            o.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                o.mode(0o600);
            }
            let mut f = o.open(&hfile).map_err(|e| crate::tf!("non riesco a preparare la richiesta: {e}", "cannot prepare the request: {e}"))?;
            f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        }
        let mut cmd = Command::new(curl_program());
        cmd.args(["-sS", "--max-time", &r.timeout_s.to_string(), "-X", r.method, &r.url, "-H"]).arg(format!("@{}", hfile.display()));
        if r.body.is_some() {
            cmd.args(["--data-binary", "@-"]);
        }
        cmd.args(["-w", "\n__WOA_HTTP__%{http_code}"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = std::fs::remove_file(&hfile);
                return Err(crate::tf!("non riesco ad avviare curl: {e}", "cannot start curl: {e}"));
            }
        };
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        *r.child.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);
        if let Some(mut i) = stdin {
            let body = r.body.as_ref().map(Value::to_string).unwrap_or_default();
            std::thread::spawn(move || {
                let _ = i.write_all(body.as_bytes());
            });
        }
        let err_reader = std::thread::spawn(move || {
            let mut err = String::new();
            if let Some(mut e) = stderr {
                let _ = e.read_to_string(&mut err);
            }
            err
        });
        let mut out = String::new();
        if let Some(mut o) = stdout {
            let _ = o.read_to_string(&mut out);
        }
        let err = err_reader.join().unwrap_or_default();
        let status = r.child.lock().unwrap_or_else(|e| e.into_inner()).take().and_then(|mut c| c.wait().ok());
        let _ = std::fs::remove_file(&hfile);
        let (body, code) = match out.rsplit_once("\n__WOA_HTTP__") {
            Some((b, c)) => (b.to_owned(), c.trim().parse::<u16>().unwrap_or(0)),
            None => (out.clone(), 0),
        };
        if code == 0 {
            let why = err.trim();
            return Err(if why.is_empty() && status.is_some_and(|s| !s.success()) {
                crate::t!("richiesta interrotta", "request interrupted").into()
            } else if why.is_empty() {
                crate::t!("nessuna risposta dal servizio", "no answer from the service").into()
            } else {
                crate::tf!("nessuna risposta dal servizio ({})", "no answer from the service ({})", clip(why, 200))
            });
        }
        let v: Value = serde_json::from_str(&body).unwrap_or_else(|_| json!({"_text": body.chars().take(400).collect::<String>()}));
        if code >= 400 {
            let msg = v.pointer("/error/message").and_then(Value::as_str).or_else(|| v.get("error").and_then(Value::as_str)).or_else(|| v.get("message").and_then(Value::as_str)).or_else(|| v.get("_text").and_then(Value::as_str)).unwrap_or("errore").to_owned();
            return Err(format!("{} ({code}): {}", http_meaning(code), clip(&msg, 300)));
        }
        Ok(v)
    })
}

fn http_meaning(code: u16) -> &'static str {
    match code {
        401 | 403 => crate::t!("chiave non valida o senza permesso", "key not valid or without permission"),
        404 => crate::t!("indirizzo o modello non trovato", "address or model not found"),
        408 | 504 => crate::t!("il servizio non ha risposto in tempo", "the service did not answer in time"),
        413 => crate::t!("richiesta troppo grande", "request too large"),
        429 => crate::t!("troppe richieste o credito finito", "too many requests or credit finished"),
        500..=599 => crate::t!("errore del servizio", "service error"),
        _ => crate::t!("richiesta rifiutata", "request refused"),
    }
}

/// The models an agent offers (id, name), for the settings and the panel.
pub fn list_models(agent: &ApiAgent, key: Option<&str>, transport: &Transport) -> Result<Vec<(String, String)>, String> {
    list_models_within(agent, key, transport, 20)
}

pub fn list_models_within(agent: &ApiAgent, key: Option<&str>, transport: &Transport, timeout_s: u64) -> Result<Vec<(String, String)>, String> {
    if agent.url.trim().is_empty() {
        return Err(crate::t!("manca l'indirizzo del servizio", "the address of the service is missing").into());
    }
    let key = key.map(str::to_owned).filter(|k| !k.trim().is_empty()).or_else(|| agent.key());
    if agent.needs_key && key.is_none() {
        return Err(crate::t!("manca la chiave: aggiungila nelle impostazioni dell'agente", "the key is missing: add it in the agent's settings").into());
    }
    let req = HttpRequest { method: "GET", url: agent.endpoint("models"), headers: agent.headers(key.as_deref()), body: None, child: Arc::new(Mutex::new(None)), timeout_s };
    let v = transport(&req)?;
    let list = v.get("data").or_else(|| v.get("models")).and_then(Value::as_array).ok_or(crate::t!("il servizio non ha restituito l'elenco dei modelli", "the service did not return the list of models"))?;
    let mut out: Vec<(String, String)> = list
        .iter()
        .filter_map(|m| {
            let id = m.get("id").or_else(|| m.get("name")).and_then(Value::as_str)?.trim_start_matches("models/").to_owned();
            let name = m.get("display_name").and_then(Value::as_str).unwrap_or(&id).to_owned();
            Some((id, name))
        })
        .filter(|(id, _)| !id.contains("embed"))
        .collect();
    out.dedup();
    Ok(out)
}

// ----------------------------------------------------------------------------- the session

pub struct Setup {
    pub agent: ApiAgent,
    pub sh: Arc<Shared>,
    pub instructions: String,
    pub turn_limit: u32,
    pub transport: Transport,
}

#[derive(Clone)]
struct ToolDef {
    name: String,
    description: String,
    schema: Value,
}

struct Inner {
    agent: Mutex<ApiAgent>,
    key: Option<String>,
    sh: Arc<Shared>,
    system: String,
    turn_limit: u32,
    transport: Transport,
    tx: Sender<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
    history: Mutex<Vec<Value>>,
    cancel: AtomicBool,
    children: Mutex<Vec<Arc<Mutex<Option<Child>>>>>,
    perms: Mutex<HashMap<u64, Sender<Option<String>>>>,
    next: AtomicU64,
    always: Mutex<HashSet<String>>,
}

pub struct Conn {
    inner: Arc<Inner>,
    pub events: Receiver<Event>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Reply {
    pub text: String,
    pub thought: String,
    pub calls: Vec<Call>,
    pub stop: String,
    pub message: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub args: Value,
}

impl Conn {
    pub fn start(setup: Setup, wake: Arc<dyn Fn() + Send + Sync>) -> Conn {
        let (tx, events) = channel();
        let key = setup.agent.key();
        let inner = Arc::new(Inner {
            agent: Mutex::new(setup.agent.clone()),
            key,
            sh: setup.sh,
            system: setup.instructions,
            turn_limit: if setup.turn_limit == 0 { DEFAULT_STEPS } else { setup.turn_limit },
            transport: setup.transport,
            tx,
            wake,
            history: Mutex::new(Vec::new()),
            cancel: AtomicBool::new(false),
            children: Mutex::new(Vec::new()),
            perms: Mutex::new(HashMap::new()),
            next: AtomicU64::new(1),
            always: Mutex::new(HashSet::new()),
        });
        let conn = Conn { inner: inner.clone(), events };
        let a = setup.agent;
        if a.url.trim().is_empty() || a.model.trim().is_empty() {
            inner.emit(Event::Failed(crate::tf!("L'agente «{}» non ha {}: completalo nelle impostazioni dell'agente.", "The agent «{}» has no {}: complete it in the agent's settings.", a.name, if a.url.trim().is_empty() { crate::t!("un indirizzo", "address") } else { crate::t!("un modello", "model") })));
            return conn;
        }
        if a.needs_key && inner.key.is_none() {
            inner.emit(Event::Failed(crate::tf!("Manca la chiave di «{}»: aggiungila nelle impostazioni dell'agente (resta nel {}).", "The key of «{}» is missing: add it in the agent's settings (it stays in the {}).", a.name, keys::place())));
            return conn;
        }
        log(&format!("session: {} ({}, {}) model {}", a.name, a.protocol, a.url, a.model));
        let me = inner.clone();
        std::thread::spawn(move || {
            let agent = me.agent.lock().unwrap_or_else(|e| e.into_inner()).clone();
            me.emit(Event::Ready { agent: agent.name.clone(), version: agent.model.clone(), system_prompt: true });
            if let Ok(list) = list_models(&agent, me.key.as_deref(), &me.transport) {
                if !list.is_empty() {
                    me.emit(Event::Models { config: "model".into(), choices: list, current: agent.model.clone() });
                }
            }
        });
        conn
    }

    /// Send a message (text blocks); `TurnEnd` says when the agent has finished with it.
    pub fn prompt(&self, blocks: Vec<String>) {
        let text = blocks.into_iter().filter(|b| !b.trim().is_empty()).collect::<Vec<_>>().join("\n\n");
        let me = self.inner.clone();
        me.cancel.store(false, Ordering::SeqCst);
        std::thread::spawn(move || {
            let protocol = me.agent.lock().unwrap_or_else(|e| e.into_inner()).protocol.clone();
            let mut history = std::mem::take(&mut *me.history.lock().unwrap_or_else(|e| e.into_inner()));
            history.push(user_message(&protocol, &text));
            let tools = me.orchestrator_tools();
            let end = me.run(&me.system, &tools, &mut history, me.turn_limit, None);
            if !matches!(&end, Ok(s) if s == "end_turn") {
                close_open_calls(&protocol, &mut history);
            }
            *me.history.lock().unwrap_or_else(|e| e.into_inner()) = history;
            match &end {
                Ok(stop) => log(&format!("turn finished: {stop}")),
                Err(e) => log(&format!("turn stopped by an error: {e}")),
            }
            me.emit(match end {
                Ok(stop) => Event::TurnEnd { stop, error: None },
                Err(e) => Event::TurnEnd { stop: "error".into(), error: Some(e) },
            });
        });
    }

    pub fn cancel(&self) {
        self.inner.cancel.store(true, Ordering::SeqCst);
        for c in self.inner.children.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            if let Some(ch) = c.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                let _ = ch.kill();
            }
        }
        for (_, tx) in self.inner.perms.lock().unwrap_or_else(|e| e.into_inner()).drain() {
            let _ = tx.send(None);
        }
    }

    pub fn answer_permission(&self, id: &Value, option: Option<&str>) {
        if let Some(n) = id.as_u64() {
            if let Some(tx) = self.inner.perms.lock().unwrap_or_else(|e| e.into_inner()).remove(&n) {
                let _ = tx.send(option.map(str::to_owned));
            }
        }
    }

    pub fn set_option(&self, config: &str, value: &str) {
        if config == "model" {
            self.inner.agent.lock().unwrap_or_else(|e| e.into_inner()).model = value.to_owned();
        }
    }

    pub fn kill(&self) {
        self.cancel();
    }
}

fn user_message(protocol: &str, text: &str) -> Value {
    if protocol == "anthropic" { json!({"role": "user", "content": [{"type": "text", "text": text}]}) } else { json!({"role": "user", "content": text}) }
}

/// After a stop, the calls the model asked for and got no result for are answered as stopped.
fn close_open_calls(protocol: &str, history: &mut Vec<Value>) {
    let Some(last) = history.last() else { return };
    if last.get("role").and_then(Value::as_str) != Some("assistant") {
        return;
    }
    let calls: Vec<Call> = if protocol == "anthropic" {
        last.get("content").and_then(Value::as_array).map(|c| c.iter().filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use")).map(|b| Call { id: b.get("id").and_then(Value::as_str).unwrap_or("").to_owned(), name: String::new(), args: json!({}) }).collect()).unwrap_or_default()
    } else {
        last.get("tool_calls").and_then(Value::as_array).map(|c| c.iter().map(|b| Call { id: b.get("id").and_then(Value::as_str).unwrap_or("").to_owned(), name: String::new(), args: json!({}) }).collect()).unwrap_or_default()
    };
    if calls.is_empty() {
        return;
    }
    let results = vec![(crate::t!("Fermato dalla persona.", "Stopped by the person.").to_owned(), false); calls.len()];
    history.extend(tool_results(protocol, &calls, &results));
}

fn read_only(name: &str) -> bool {
    crate::kit::READ_TOOLS.contains(&name)
}

impl Inner {
    fn emit(&self, e: Event) {
        let _ = self.tx.send(e);
        (self.wake)();
    }

    fn wire_tools() -> Vec<ToolDef> {
        crate::tools::tool_list()
            .as_array()
            .map(|a| a.iter().filter_map(|t| Some(ToolDef { name: t.get("name")?.as_str()?.to_owned(), description: t.get("description").and_then(Value::as_str).unwrap_or("").to_owned(), schema: t.get("inputSchema").cloned().unwrap_or_else(|| json!({"type": "object"})) })).collect())
            .unwrap_or_default()
    }

    fn orchestrator_tools(&self) -> Vec<ToolDef> {
        let mut tools = Self::wire_tools();
        let names: Vec<&str> = crate::kit::AGENTS.iter().map(|a| a.name).collect();
        let team: Vec<String> = crate::kit::AGENTS.iter().map(|a| format!("{}: {}", a.name, a.description)).collect();
        tools.push(ToolDef {
            name: "team".into(),
            description: format!("Hands a part of the analysis to a sub agent of the team. It works alone with the read-only tools and returns what it found, with the evidence. Several calls in the same answer run in parallel. The team: {}.", team.join("; ")),
            schema: json!({"type": "object", "properties": {
                "agent": {"type": "string", "enum": names, "description": "The sub agent."},
                "task": {"type": "string", "description": "What it must do: the scope (host, interval, protocol) and what it must return."}
            }, "required": ["agent", "task"]}),
        });
        tools.push(ToolDef {
            name: "plan".into(),
            description: "Writes or updates the plan of the work, shown to the person in the panel: all the steps every time, each with its status.".into(),
            schema: json!({"type": "object", "properties": {
                "steps": {"type": "array", "items": {"type": "object", "properties": {
                    "text": {"type": "string"},
                    "status": {"type": "string", "enum": ["todo", "doing", "done"]}
                }, "required": ["text", "status"]}}
            }, "required": ["steps"]}),
        });
        tools
    }

    fn sub_tools(&self) -> Vec<ToolDef> {
        Self::wire_tools().into_iter().filter(|t| read_only(&t.name)).collect()
    }

    fn request(&self, system: &str, tools: &[ToolDef], history: &[Value]) -> Result<Reply, String> {
        let agent = self.agent.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let body = request_body(&agent, system, tools, &compact(history));
        let path = if agent.protocol == "anthropic" { "messages" } else { "chat/completions" };
        let child = Arc::new(Mutex::new(None));
        self.children.lock().unwrap_or_else(|e| e.into_inner()).push(child.clone());
        let req = HttpRequest { method: "POST", url: agent.endpoint(path), headers: agent.headers(self.key.as_deref()), body: Some(body), child: child.clone(), timeout_s: 600 };
        let out = (self.transport)(&req);
        self.children.lock().unwrap_or_else(|e| e.into_inner()).retain(|c| !Arc::ptr_eq(c, &child));
        if self.cancel.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        parse_reply(&agent.protocol, &out?)
    }

    /// One agent's loop: ask, run the tools it calls, give back the results, until it answers.
    fn run(self: &Arc<Self>, system: &str, tools: &[ToolDef], history: &mut Vec<Value>, steps: u32, sub: Option<&str>) -> Result<String, String> {
        let protocol = self.agent.lock().unwrap_or_else(|e| e.into_inner()).protocol.clone();
        let mut last_text = String::new();
        let mut reminded = false;
        let stopped = |last: &str| if sub.is_some() { last.to_owned() } else { "cancelled".to_owned() };
        for _ in 0..steps {
            if self.cancel.load(Ordering::SeqCst) {
                return Ok(stopped(&last_text));
            }
            let reply = match self.request(system, tools, history) {
                Ok(r) => r,
                Err(e) if e == "cancelled" => return Ok(stopped(&last_text)),
                Err(e) => return Err(e),
            };
            history.push(reply.message.clone());
            if sub.is_none() && !reply.thought.trim().is_empty() {
                self.emit(Event::Thought(reply.thought.clone()));
            }
            if !reply.text.trim().is_empty() {
                last_text = reply.text.clone();
                if sub.is_none() {
                    self.emit(Event::Text(reply.text.clone()));
                }
            }
            if reply.calls.is_empty() {
                if reply.text.trim().is_empty() && !reminded && reply.stop != "refusal" {
                    reminded = true;
                    let ask = if sub.is_some() { "You are done with the tools: now write your result for the orchestrator (what you found, the evidence with filter and packet numbers, what stays uncertain)." } else { "You are done with the tools: now write the answer for the person." };
                    history.push(user_message(&protocol, ask));
                    continue;
                }
                return Ok(if sub.is_some() { last_text } else if reply.stop.is_empty() { "end_turn".into() } else { reply.stop });
            }
            let mut results: Vec<Option<(String, bool)>> = vec![None; reply.calls.len()];
            let mut team = Vec::new();
            for (i, call) in reply.calls.iter().enumerate() {
                if call.name == "team" && sub.is_none() {
                    team.push(i);
                } else {
                    results[i] = Some(self.tool(call, sub));
                }
            }
            if !team.is_empty() {
                let handles: Vec<(usize, std::thread::JoinHandle<(String, bool)>)> = team
                    .into_iter()
                    .map(|i| {
                        let me = self.clone();
                        let call = reply.calls[i].clone();
                        (i, std::thread::spawn(move || me.delegate(&call)))
                    })
                    .collect();
                for (i, h) in handles {
                    results[i] = Some(h.join().unwrap_or_else(|_| ("the sub agent stopped because of an error".into(), false)));
                }
            }
            let results: Vec<(String, bool)> = results.into_iter().map(Option::unwrap_or_default).collect();
            history.extend(tool_results(&protocol, &reply.calls, &results));
        }
        if sub.is_some() { Ok(format!("{last_text}\n(the sub agent used up its steps)")) } else { Ok("max_turn_requests".into()) }
    }

    /// Ask the person when the tool needs it (the panel answers by itself what the policy allows).
    fn allowed(&self, name: &str, title: &str, detail: &str) -> bool {
        if self.always.lock().unwrap_or_else(|e| e.into_inner()).contains(name) {
            return true;
        }
        let n = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = channel();
        self.perms.lock().unwrap_or_else(|e| e.into_inner()).insert(n, tx);
        let options = vec![
            PermOption { id: "allow".into(), name: crate::t!("Consenti", "Allow").into(), kind: "allow_once".into() },
            PermOption { id: "always".into(), name: crate::t!("Consenti sempre", "Always allow").into(), kind: "allow_always".into() },
            PermOption { id: "reject".into(), name: crate::t!("Rifiuta", "Reject").into(), kind: "reject_once".into() },
        ];
        self.emit(Event::Permission { id: json!(n), name: name.to_owned(), title: title.to_owned(), detail: detail.to_owned(), options });
        let answer = loop {
            if self.cancel.load(Ordering::SeqCst) {
                break None;
            }
            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok(a) => break a,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break None,
            }
        };
        self.perms.lock().unwrap_or_else(|e| e.into_inner()).remove(&n);
        match answer.as_deref() {
            Some("always") => {
                self.always.lock().unwrap_or_else(|e| e.into_inner()).insert(name.to_owned());
                true
            }
            Some("allow") => true,
            _ => false,
        }
    }

    /// Run one tool call (not `team`): the window's tools, or the plan.
    fn tool(&self, call: &Call, sub: Option<&str>) -> (String, bool) {
        let detail = args_line(&call.args);
        let (perm_name, title) = match call.name.as_str() {
            "plan" => ("TodoWrite".to_owned(), "plan".to_owned()),
            n => (n.to_owned(), match sub {
                Some(s) => format!("{s}: {n}"),
                None => n.to_owned(),
            }),
        };
        self.emit(Event::Tool { id: call.id.clone(), name: perm_name.clone(), title: title.clone(), kind: "other".into(), status: "pending".into(), detail: detail.clone() });
        if !self.allowed(&perm_name, &title, &detail) {
            self.emit(Event::ToolUpdate { id: call.id.clone(), status: Some("failed".into()), title: None, detail: Some(crate::t!("rifiutato", "refused").into()) });
            return ("The person did not give permission for this tool. Find another way or ask.".into(), false);
        }
        let out: Result<String, String> = match call.name.as_str() {
            "plan" => {
                let steps: Vec<(String, String)> = call
                    .args
                    .get("steps")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|p| {
                                let t = p.get("text").and_then(Value::as_str)?.to_owned();
                                let s = match p.get("status").and_then(Value::as_str).unwrap_or("") {
                                    "done" => "done",
                                    "doing" => "doing",
                                    _ => "todo",
                                };
                                Some((t, s.to_owned()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.emit(Event::Plan(steps));
                Ok("Plan updated.".into())
            }
            n if n.starts_with("wire_") => {
                if sub.is_some() && !read_only(n) {
                    Err("Sub agents only read: ask the orchestrator to do it.".into())
                } else {
                    crate::tools::call(&self.sh, n, &call.args)
                }
            }
            n => Err(format!("The tool «{n}» does not exist.")),
        };
        let ok = out.is_ok();
        let shown_out = match &out {
            Ok(t) | Err(t) => clip(t, 8000),
        };
        self.emit(Event::ToolUpdate { id: call.id.clone(), status: Some(if ok { "completed" } else { "failed" }.into()), title: None, detail: Some(shown_out) });
        match out {
            Ok(t) => (t, true),
            Err(e) => (e, false),
        }
    }

    /// The `team` tool: a sub agent's own loop, with its role and the read-only tools.
    fn delegate(self: &Arc<Self>, call: &Call) -> (String, bool) {
        let who = call.args.get("agent").and_then(Value::as_str).unwrap_or("").to_owned();
        let task = call.args.get("task").and_then(Value::as_str).unwrap_or("").to_owned();
        let Some(member) = crate::kit::AGENTS.iter().find(|a| a.name == who) else {
            return (format!("There is no «{who}» in the team. They are: {}.", crate::kit::AGENTS.iter().map(|a| a.name).collect::<Vec<_>>().join(", ")), false);
        };
        self.emit(Event::Tool { id: call.id.clone(), name: "Agent".into(), title: member.name.into(), kind: "other".into(), status: "pending".into(), detail: format!("{}: {}", member.name, clip(&task, 160)) });
        if !self.allowed("Agent", member.name, &task) {
            self.emit(Event::ToolUpdate { id: call.id.clone(), status: Some("failed".into()), title: None, detail: Some(crate::t!("rifiutato", "refused").into()) });
            return ("The person did not give permission to hand out this task.".into(), false);
        }
        let protocol = self.agent.lock().unwrap_or_else(|e| e.into_inner()).protocol.clone();
        let system = format!("{}\n\nYou work inside Wire Orchestrator Agent, beside Wireshark: the wire_* tools read the capture open in the window.", crate::kit::agent_prompt(member));
        let mut history = vec![user_message(&protocol, &task)];
        let tools = self.sub_tools();
        let (text, ok) = match self.run(&system, &tools, &mut history, SUB_STEPS, Some(member.name)) {
            Ok(t) if !t.trim().is_empty() => (t, true),
            Ok(_) => ("The sub agent returned nothing.".into(), false),
            Err(e) => (format!("The sub agent stopped: {e}"), false),
        };
        self.emit(Event::ToolUpdate { id: call.id.clone(), status: Some(if ok { "completed" } else { "failed" }.into()), title: None, detail: Some(clip(&text, 8000)) });
        (format!("Result of {}:\n{text}", member.name), ok)
    }
}

fn args_line(a: &Value) -> String {
    match a.as_object() {
        Some(m) if !m.is_empty() => clip(&m.iter().map(|(k, v)| format!("{k}: {}", v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()))).collect::<Vec<_>>().join(", "), 200),
        _ => String::new(),
    }
}

/// Older tool results shortened, so a long conversation keeps fitting.
fn compact(history: &[Value]) -> Vec<Value> {
    const KEEP: usize = 8;
    const MAX: usize = 1500;
    let cut = history.len().saturating_sub(KEEP);
    let shorten = |s: &str| if s.chars().count() > MAX { format!("{}\n… (result shortened: call it again if needed)", s.chars().take(MAX).collect::<String>()) } else { s.to_owned() };
    history
        .iter()
        .enumerate()
        .map(|(i, m)| {
            if i >= cut {
                return m.clone();
            }
            let mut m = m.clone();
            if m.get("role").and_then(Value::as_str) == Some("tool") {
                if let Some(c) = m.get("content").and_then(Value::as_str).map(shorten) {
                    m["content"] = json!(c);
                }
            }
            if let Some(blocks) = m.get_mut("content").and_then(Value::as_array_mut) {
                for b in blocks {
                    if b.get("type").and_then(Value::as_str) == Some("tool_result") {
                        if let Some(c) = b.get("content").and_then(Value::as_str).map(shorten) {
                            b["content"] = json!(c);
                        }
                    }
                }
            }
            m
        })
        .collect()
}

fn request_body(agent: &ApiAgent, system: &str, tools: &[ToolDef], history: &[Value]) -> Value {
    if agent.protocol == "anthropic" {
        let tools: Vec<Value> = tools.iter().map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.schema})).collect();
        json!({
            "model": agent.model,
            "max_tokens": MAX_TOKENS,
            "system": [{"type": "text", "text": system, "cache_control": {"type": "ephemeral"}}],
            "tools": tools,
            "messages": history,
        })
    } else {
        let tools: Vec<Value> = tools.iter().map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.schema}})).collect();
        let mut messages = vec![json!({"role": "system", "content": system})];
        messages.extend(history.iter().cloned());
        json!({"model": agent.model, "messages": messages, "tools": tools, "max_tokens": MAX_TOKENS})
    }
}

/// One step's answer.
pub fn parse_reply(protocol: &str, v: &Value) -> Result<Reply, String> {
    if protocol == "anthropic" {
        let content = v.get("content").and_then(Value::as_array).ok_or_else(|| crate::tf!("risposta senza contenuto: {}", "answer without content: {}", clip(&v.to_string(), 200)))?;
        let mut r = Reply { stop: v.get("stop_reason").and_then(Value::as_str).unwrap_or("end_turn").to_owned(), message: json!({"role": "assistant", "content": content}), ..Default::default() };
        for b in content {
            match b.get("type").and_then(Value::as_str) {
                Some("text") => r.text.push_str(b.get("text").and_then(Value::as_str).unwrap_or("")),
                Some("thinking") => r.thought.push_str(b.get("thinking").and_then(Value::as_str).unwrap_or("")),
                Some("tool_use") => r.calls.push(Call { id: b.get("id").and_then(Value::as_str).unwrap_or("").to_owned(), name: b.get("name").and_then(Value::as_str).unwrap_or("").to_owned(), args: b.get("input").cloned().unwrap_or_else(|| json!({})) }),
                _ => {}
            }
        }
        if r.stop == "tool_use" || r.stop == "stop_sequence" {
            r.stop = "end_turn".into();
        }
        Ok(r)
    } else {
        let choice = v.pointer("/choices/0").ok_or_else(|| crate::tf!("risposta senza scelte: {}", "answer without choices: {}", clip(&v.to_string(), 200)))?;
        let msg = choice.get("message").cloned().unwrap_or_else(|| json!({}));
        let mut r = Reply { text: msg.get("content").and_then(Value::as_str).unwrap_or("").to_owned(), ..Default::default() };
        r.thought = msg.get("reasoning_content").or_else(|| msg.get("reasoning")).and_then(Value::as_str).unwrap_or("").to_owned();
        if let Some((before, after)) = r.text.clone().rsplit_once("</think>") {
            if r.thought.is_empty() {
                r.thought = before.replace("<think>", "").trim().to_owned();
            }
            r.text = after.trim().to_owned();
        }
        for (i, c) in msg.get("tool_calls").and_then(Value::as_array).cloned().unwrap_or_default().iter().enumerate() {
            let f = c.get("function").cloned().unwrap_or_else(|| json!({}));
            let args = match f.get("arguments") {
                Some(Value::String(s)) if !s.trim().is_empty() => serde_json::from_str(s).unwrap_or_else(|_| json!({})),
                Some(Value::Object(o)) => Value::Object(o.clone()),
                _ => json!({}),
            };
            let id = c.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned).unwrap_or_else(|| format!("call_{i}"));
            r.calls.push(Call { id, name: f.get("name").and_then(Value::as_str).unwrap_or("").to_owned(), args });
        }
        r.stop = match choice.get("finish_reason").and_then(Value::as_str).unwrap_or("stop") {
            "length" => "max_tokens".into(),
            "content_filter" => "refusal".into(),
            _ => "end_turn".into(),
        };
        let content = if !r.text.is_empty() {
            json!(r.text)
        } else if r.calls.is_empty() {
            json!("")
        } else {
            Value::Null
        };
        let mut kept = json!({"role": "assistant", "content": content});
        if !r.calls.is_empty() {
            kept["tool_calls"] = json!(r.calls.iter().map(|c| json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": c.args.to_string()}})).collect::<Vec<_>>());
        }
        r.message = kept;
        Ok(r)
    }
}

fn tool_results(protocol: &str, calls: &[Call], results: &[(String, bool)]) -> Vec<Value> {
    if protocol == "anthropic" {
        let blocks: Vec<Value> = calls.iter().zip(results).map(|(c, (t, ok))| json!({"type": "tool_result", "tool_use_id": c.id, "content": t, "is_error": !ok})).collect();
        vec![json!({"role": "user", "content": blocks})]
    } else {
        calls.iter().zip(results).map(|(c, (t, _))| json!({"role": "tool", "tool_call_id": c.id, "content": t})).collect()
    }
}

/// Where the agent's log goes.
pub fn log_path() -> PathBuf {
    crate::state::support_dir().join("logs").join("agent.log")
}

/// One line in the agent's log (never keys or the conversation's text: what happened, briefly).
pub fn log(line: &str) {
    if cfg!(test) {
        return;
    }
    let path = log_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1_000_000) {
        let _ = std::fs::rename(&path, path.with_file_name("agent.previous.log"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{secs} {}", line.replace('\n', " "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_address_becomes_a_base_address() {
        assert_eq!(normalize_url(" http://localhost:8080/v1/ "), "http://localhost:8080/v1");
        assert_eq!(normalize_url("192.168.1.20:8000"), "http://192.168.1.20:8000");
        assert_eq!(normalize_url("nas.local:11434/v1/chat/completions"), "http://nas.local:11434/v1");
        assert_eq!(normalize_url("server:8000/v1/models"), "http://server:8000/v1");
        assert_eq!(normalize_url("api.esempio.com/v1"), "https://api.esempio.com/v1");
        assert_eq!(normalize_url("https://api.anthropic.com/v1/messages"), "https://api.anthropic.com/v1");
        assert_eq!(normalize_url(""), "");
        // Said only when the content leaves this computer in the clear.
        assert!(exposure_note("http://localhost:1234/v1").is_none() && exposure_note("http://127.0.0.1:8080").is_none() && exposure_note("http://[::1]:8080/v1").is_none());
        assert!(exposure_note("https://server.esempio.com/v1").is_none());
        assert!(exposure_note("http://192.168.1.20:8000/v1").unwrap().contains("192.168.1.20 è un altro computer della rete locale"));
        assert!(exposure_note("http://llm.esempio.com/v1").unwrap().contains("su Internet"));
        assert!(PRESETS.iter().any(|p| p.url.is_empty() && !p.needs_key && p.name.starts_with("Your own server")));
    }

    /// A personal server given without its `/v1` is found there, and the address that answered
    /// is the one kept.
    #[test]
    fn models_are_found_with_or_without_v1() {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        let transport: Transport = Arc::new(move |r: &HttpRequest| {
            seen.lock().unwrap().push(r.url.clone());
            if r.url == "http://192.168.1.20:8000/v1/models" { Ok(json!({"data": [{"id": "mio-modello"}, {"id": "text-embedding-x"}]})) } else { Err("404".to_owned()) }
        });
        let a = ApiAgent { id: "x".into(), name: "Mio".into(), protocol: "openai".into(), url: "192.168.1.20:8000".into(), model: String::new(), needs_key: false };
        let (url, models) = find_models(&a, None, &transport, 3).unwrap();
        assert_eq!(url, "http://192.168.1.20:8000/v1");
        assert_eq!(models, vec![("mio-modello".to_owned(), "mio-modello".to_owned())]);
        assert_eq!(*asked.lock().unwrap(), vec!["http://192.168.1.20:8000/models".to_owned(), "http://192.168.1.20:8000/v1/models".to_owned()]);
        let down = ApiAgent { url: "http://localhost:9/v1".into(), ..a };
        assert_eq!(find_models(&down, None, &transport, 3).unwrap_err(), "404");
    }

    fn agent(protocol: &str) -> ApiAgent {
        ApiAgent { id: "prova".into(), name: "Prova".into(), protocol: protocol.into(), url: "http://localhost:1/v1".into(), model: "m".into(), needs_key: false }
    }

    #[test]
    fn replies_are_read_in_both_formats() {
        let a = parse_reply("anthropic", &json!({"content": [{"type": "text", "text": "Guardo."}, {"type": "tool_use", "id": "tu1", "name": "wire_status", "input": {}}], "stop_reason": "tool_use"})).unwrap();
        assert_eq!(a.text, "Guardo.");
        assert_eq!(a.calls, vec![Call { id: "tu1".into(), name: "wire_status".into(), args: json!({}) }]);
        let o = parse_reply(
            "openai",
            &json!({"choices": [{"message": {"role": "assistant", "content": "<think>uhm</think>Ecco", "reasoning_content": "x", "tool_calls": [{"id": "c1", "type": "function", "function": {"name": "wire_filter", "arguments": "{\"filter\":\"dns\"}"}}]}, "finish_reason": "tool_calls"}]}),
        )
        .unwrap();
        assert_eq!(o.text, "Ecco");
        assert_eq!(o.thought, "x");
        assert_eq!(o.calls[0].args, json!({"filter": "dns"}));
        let r = tool_results("openai", &o.calls, &[("12 pacchetti".into(), true)]);
        assert_eq!(r[0], json!({"role": "tool", "tool_call_id": "c1", "content": "12 pacchetti"}));
        let body = request_body(&agent("openai"), "SYS", &[ToolDef { name: "t".into(), description: "d".into(), schema: json!({"type": "object"}) }], &[user_message("openai", "ciao")]);
        assert_eq!(body["messages"][0], json!({"role": "system", "content": "SYS"}));
        let body = request_body(&agent("anthropic"), "SYS", &[], &[user_message("anthropic", "ciao")]);
        assert_eq!(body["system"][0]["text"], "SYS");
    }

    #[test]
    fn old_tool_results_are_shortened_and_open_calls_closed() {
        let long = "x".repeat(5000);
        let mut h = vec![json!({"role": "tool", "tool_call_id": "a", "content": long})];
        for _ in 0..10 {
            h.push(json!({"role": "user", "content": "ok"}));
        }
        let c = compact(&h);
        assert!(c[0]["content"].as_str().unwrap().len() < 2000);
        let mut h = vec![json!({"role": "assistant", "content": null, "tool_calls": [{"id": "z", "type": "function", "function": {"name": "wire_status", "arguments": "{}"}}]})];
        close_open_calls("openai", &mut h);
        assert_eq!(h[1]["tool_call_id"], "z");
    }

    #[test]
    fn ids_are_unique() {
        let taken = vec![ApiAgent { id: "lm-studio".into(), ..Default::default() }];
        assert_eq!(new_id("LM Studio (su questo computer)", &taken), "lm-studio-su");
        assert_eq!(new_id("LM Studio", &taken), "lm-studio-2");
    }

    /// The whole loop with a scripted model: the orchestrator reads the window, writes a plan,
    /// hands a part to two sub agents at once, and answers with their findings.
    #[test]
    fn the_orchestrator_works_with_its_team_inside_the_app() {
        let steps = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen = steps.clone();
        let transport: Transport = Arc::new(move |r: &HttpRequest| {
            if r.method == "GET" {
                return Ok(json!({"data": [{"id": "m"}]}));
            }
            let body = r.body.clone().unwrap_or_default();
            let system = body["messages"][0]["content"].as_str().unwrap_or("").to_owned();
            let last = body["messages"].as_array().and_then(|m| m.last()).cloned().unwrap_or_default();
            let who = if system.contains("inventory taker") {
                "inventario"
            } else if system.contains("DNS specialist") {
                "dns"
            } else {
                "orchestratore"
            };
            seen.lock().unwrap().push(who.to_owned());
            let msg = match (who, last["role"].as_str()) {
                ("orchestratore", Some("user")) => json!({"role": "assistant", "content": null, "tool_calls": [
                    {"id": "p", "type": "function", "function": {"name": "plan", "arguments": "{\"steps\":[{\"text\":\"Quadro\",\"status\":\"doing\"}]}"}},
                    {"id": "s", "type": "function", "function": {"name": "wire_status", "arguments": "{}"}},
                    {"id": "a", "type": "function", "function": {"name": "team", "arguments": "{\"agent\":\"wire-inventory\",\"task\":\"quadro\"}"}},
                    {"id": "b", "type": "function", "function": {"name": "team", "arguments": "{\"agent\":\"wire-dns\",\"task\":\"dns\"}"}}
                ]}),
                ("orchestratore", _) => {
                    let results: Vec<String> = body["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "tool").map(|m| m["content"].as_str().unwrap_or("").to_owned()).collect();
                    assert!(results.iter().any(|t| t.contains("Result of wire-inventory") && t.contains("niente da inventariare")));
                    assert!(results.iter().any(|t| t.contains("Result of wire-dns")));
                    json!({"role": "assistant", "content": "Fatto: la squadra ha lavorato."})
                }
                ("inventario", Some("user")) => json!({"role": "assistant", "content": null, "tool_calls": [{"id": "i1", "type": "function", "function": {"name": "wire_status", "arguments": "{}"}}]}),
                ("inventario", _) => json!({"role": "assistant", "content": "Cattura vuota: niente da inventariare."}),
                _ => json!({"role": "assistant", "content": "Nessuna domanda DNS."}),
            };
            Ok(json!({"choices": [{"message": msg, "finish_reason": "stop"}]}))
        });
        let conn = Conn::start(Setup { agent: agent("openai"), sh: Shared::new(true), instructions: "SEI L'ORCHESTRATORE".into(), turn_limit: 0, transport }, Arc::new(|| {}));
        conn.prompt(vec!["Analizza".into()]);
        let mut text = String::new();
        let mut team = 0;
        let mut plan = false;
        loop {
            match conn.events.recv_timeout(Duration::from_secs(10)).expect("the turn ends") {
                Event::Permission { id, name, options, .. } => {
                    let opt = crate::engine::auto_option("wire", &name, &options);
                    assert!(opt.is_some(), "{name} goes ahead with the default policy");
                    conn.answer_permission(&id, opt.as_deref());
                }
                Event::Tool { name, .. } if name == "Agent" => team += 1,
                Event::Plan(p) => plan = p == vec![("Quadro".to_owned(), "doing".to_owned())],
                Event::Text(t) => text.push_str(&t),
                Event::TurnEnd { stop, error } => {
                    assert_eq!((stop.as_str(), error), ("end_turn", None));
                    break;
                }
                _ => {}
            }
        }
        assert_eq!(text, "Fatto: la squadra ha lavorato.");
        assert_eq!(team, 2);
        assert!(plan);
        let s = steps.lock().unwrap().clone();
        assert_eq!(s.iter().filter(|w| *w == "orchestratore").count(), 2);
        assert_eq!(s.iter().filter(|w| *w == "inventario").count(), 2);
        assert_eq!(s.iter().filter(|w| *w == "dns").count(), 1);
    }

    #[test]
    fn a_refused_tool_is_told_to_the_model() {
        let transport: Transport = Arc::new(|r: &HttpRequest| {
            if r.method == "GET" {
                return Ok(json!({"data": []}));
            }
            let body = r.body.clone().unwrap_or_default();
            let last = body["messages"].as_array().and_then(|m| m.last()).cloned().unwrap_or_default();
            let msg = if last["role"] == "user" {
                json!({"role": "assistant", "content": null, "tool_calls": [{"id": "x", "type": "function", "function": {"name": "wire_capture_start", "arguments": "{}"}}]})
            } else {
                assert!(last["content"].as_str().unwrap().contains("did not give permission"));
                json!({"role": "assistant", "content": "Va bene, non catturo."})
            };
            Ok(json!({"choices": [{"message": msg, "finish_reason": "stop"}]}))
        });
        let conn = Conn::start(Setup { agent: agent("openai"), sh: Shared::new(true), instructions: String::new(), turn_limit: 0, transport }, Arc::new(|| {}));
        conn.prompt(vec!["Cattura".into()]);
        let mut asked = false;
        loop {
            match conn.events.recv_timeout(Duration::from_secs(10)).expect("the turn ends") {
                Event::Permission { id, name, options, .. } => {
                    asked = true;
                    assert_eq!(crate::engine::auto_option("ask", &name, &options), None);
                    let reject = options.iter().find(|o| o.kind.starts_with("reject")).map(|o| o.id.clone());
                    conn.answer_permission(&id, reject.as_deref());
                }
                Event::TurnEnd { error, .. } => {
                    assert_eq!(error, None);
                    break;
                }
                _ => {}
            }
        }
        assert!(asked);
    }
}
