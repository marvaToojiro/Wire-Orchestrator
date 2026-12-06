// SPDX-License-Identifier: GPL-2.0-or-later
//! What the window, the agent and Wireshark share: the capture under study (the file open in
//! Wireshark, a file opened here, or a live capture), the display filter, the selection, the
//! marks, the log of what the agent did, requests the agent makes of the window, and the
//! person's preferences.
//!
//! Inside Wireshark (the plugin) the window is Wireshark's own: a `host` callback answers for
//! it — which file is open, how many packets, the selected frame, the display filter — and
//! carries out what changes it (apply a filter, go to a packet, mark, open a file, capture).
//! Without a host (the helper's preview window), the store is the window.

use crate::capture::{self, Capture, Options};
use crate::tshark::{self, Row, Tools};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

pub const NAME: &str = "Wire Orchestrator Agent";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The settings folder: ~/Library/Application Support/Wire Orchestrator Agent (macOS),
/// %APPDATA%\Wire Orchestrator Agent (Windows), ~/.config/wire-orchestrator-agent (Linux).
pub fn support_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("WIRE_AGENT_HOME").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support").join(NAME)
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or(home).join(NAME)
    } else {
        home.join(".config/wire-orchestrator-agent")
    }
}

static PORT_FILE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Where the window writes the loopback port it listens on (the tool server and later starts
/// find it there). `WIRE_AGENT_PORT_FILE` or `use_port_file` moves it, so a check never touches
/// the person's window.
pub fn port_file() -> PathBuf {
    if let Some(p) = PORT_FILE.get() {
        return p.clone();
    }
    if let Some(p) = std::env::var_os("WIRE_AGENT_PORT_FILE").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    support_dir().join("window.port")
}

pub fn use_port_file(p: PathBuf) {
    let _ = PORT_FILE.set(p);
}

static PLUGIN_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Where the Wireshark plugin lives (the panel tells the core when it starts).
pub fn set_plugin_dir(p: PathBuf) {
    let _ = PLUGIN_DIR.set(p);
}

/// The helper program (`wire-orchestrator-agent`): the tool server an installed agent starts.
/// Inside Wireshark the running program is Wireshark itself, so it is looked for in
/// `WIRE_AGENT_HELPER`, beside the plugin's panel, then on the PATH; in the helper it is itself.
pub fn helper_exe() -> Option<PathBuf> {
    let name = if cfg!(windows) { "wire-orchestrator-agent.exe" } else { "wire-orchestrator-agent" };
    if let Some(p) = std::env::var_os("WIRE_AGENT_HELPER").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    if let Ok(me) = std::env::current_exe() {
        if me.file_stem().is_some_and(|s| s.to_string_lossy().starts_with("wire-orchestrator-agent")) {
            return Some(me);
        }
    }
    if let Some(d) = PLUGIN_DIR.get() {
        for p in [d.join("wire_orchestrator_ui").join(name), d.join(name)] {
            if p.is_file() {
                return Some(p);
            }
        }
    }
    std::env::var_os("PATH").and_then(|path| std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file()))
}

/// A random word nobody can guess (128 bits from the system's hasher seeds), for the port's
/// secret and the session's mark.
pub fn random_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut s = String::new();
    for i in 0..2u64 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(i);
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        s.push_str(&format!("{:016x}", h.finish()));
    }
    s
}

/// Where the Lua bridge and the window exchange files (the system's temporary folder).
pub fn exchange_dir() -> PathBuf {
    std::env::temp_dir()
}

pub fn actions_path() -> PathBuf {
    exchange_dir().join("wire-orchestrator-actions.json")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub recent: Vec<PathBuf>,
    pub filters: Vec<String>,
    pub capture_filter: String,
    pub iface: String,
    pub promisc: bool,
    pub agent_open: bool,
    pub agent_width: f32,
    /// What it may do without asking: ask, wire, all.
    pub agent_perms: String,
    pub agent_model: String,
    /// Which agent works: `api:<id>` or `acp:<id>`. Empty: the first agent in the app.
    pub agent_choice: String,
    pub api_agents: Vec<crate::api::ApiAgent>,
    pub agent_instructions: String,
    pub agent_turn_limit: u32,
    pub agent_always: Vec<String>,
    pub agent_thinking_folded: bool,
    pub zoom: f32,
    /// Where tshark is, when the person set it by hand.
    pub tshark_path: String,
    /// The language of the texts: "it", "en", or empty for the system's.
    pub language: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            recent: Vec::new(),
            filters: Vec::new(),
            capture_filter: String::new(),
            iface: String::new(),
            promisc: true,
            agent_open: true,
            agent_width: 360.0,
            agent_perms: "wire".into(),
            agent_model: String::new(),
            agent_choice: String::new(),
            api_agents: Vec::new(),
            agent_instructions: String::new(),
            agent_turn_limit: 0,
            agent_always: Vec::new(),
            agent_thinking_folded: true,
            zoom: 1.0,
            tshark_path: String::new(),
            language: String::new(),
        }
    }
}

impl Prefs {
    pub fn load() -> Prefs {
        std::fs::read(support_dir().join("prefs.json")).ok().and_then(|b| serde_json::from_slice::<Prefs>(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        let dir = support_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(text) = serde_json::to_vec_pretty(self) {
            let tmp = dir.join("prefs.json.part");
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(tmp, dir.join("prefs.json"));
            }
        }
    }
    pub fn remember_file(&mut self, p: &Path) {
        self.recent.retain(|x| x != p);
        self.recent.insert(0, p.to_path_buf());
        self.recent.truncate(10);
    }
    pub fn remember_filter(&mut self, f: &str) {
        let f = f.trim();
        if f.is_empty() {
            return;
        }
        self.filters.retain(|x| x != f);
        self.filters.insert(0, f.to_owned());
        self.filters.truncate(20);
    }
}

/// A mark on a packet, with its comment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mark {
    pub marked: bool,
    pub comment: Option<String>,
}

/// What Wireshark said when it handed the capture over (the Lua bridge's context file).
#[derive(Clone, Debug, Default)]
pub struct WsContext {
    pub name: String,
    pub filter: String,
    pub selected: Option<u32>,
    pub count: u64,
    pub truncated: bool,
}

/// The capture under study.
#[derive(Default)]
pub struct Store {
    pub file: Option<PathBuf>,
    /// What to call it (the file's name, the interface of a live capture, Wireshark's label).
    pub source: String,
    pub rows: Vec<Row>,
    /// The packets the display filter shows (frame numbers).
    pub displayed: Vec<u32>,
    pub filter: Option<String>,
    /// The selected packet (frame number).
    pub selected: Option<u32>,
    pub reveal: Option<u32>,
    pub marks: BTreeMap<u32, Mark>,
    pub dirty: bool,
    pub capture_note: String,
    pub generation: u64,
    pub wireshark: Option<WsContext>,
    pub capturing: bool,
    pub loading: bool,
    /// Wireshark's own state, when a host answers for the window (count the host last said).
    pub host_count: u64,
    /// How many packets Wireshark itself counts as marked (the host's number, not ours).
    pub host_marked: Option<u64>,
}

impl Store {
    pub fn clear(&mut self) {
        *self = Store { generation: self.generation + 1, ..Default::default() };
    }
    pub fn row(&self, n: u32) -> Option<&Row> {
        if n == 0 {
            return None;
        }
        match self.rows.get(n as usize - 1) {
            Some(r) if r.n == n => Some(r),
            _ => self.rows.iter().find(|r| r.n == n),
        }
    }
    pub fn tcp_streams(&self) -> usize {
        self.rows.iter().filter_map(|r| r.tcp_stream).max().map(|m| m as usize + 1).unwrap_or(0)
    }
    pub fn udp_streams(&self) -> usize {
        self.rows.iter().filter_map(|r| r.udp_stream).max().map(|m| m as usize + 1).unwrap_or(0)
    }
    pub fn marked(&self) -> Vec<u32> {
        self.marks.iter().filter(|(_, m)| m.marked).map(|(n, _)| *n).collect()
    }
    pub fn is_marked(&self, n: u32) -> bool {
        self.marks.get(&n).is_some_and(|m| m.marked)
    }
    pub fn duration(&self) -> f64 {
        match (self.rows.first(), self.rows.last()) {
            (Some(a), Some(b)) => (b.epoch - a.epoch).max(0.0),
            _ => 0.0,
        }
    }
    fn set_displayed(&mut self, list: Vec<u32>) {
        self.displayed = list;
        self.generation += 1;
    }
}

/// One thing the agent did, for its panel.
#[derive(Clone, Debug)]
pub struct LogLine {
    pub when: Instant,
    pub tool: String,
    pub text: String,
    pub ok: bool,
    pub args: String,
    pub result: String,
}

/// A call that came through the port from outside the panel's own session and changes the
/// window: it waits here for the person (or the permissions) to allow it.
pub struct Approval {
    pub id: u64,
    pub tool: String,
    pub detail: String,
    pub answer: std::sync::mpsc::Sender<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum UiRequest {
    Follow { tcp: bool, stream: u32 },
    Stats(&'static str),
    Raise,
    /// Wireshark handed a capture over (the Lua bridge's context file).
    Context(PathBuf),
    Open(PathBuf),
}

/// The window's host (Wireshark, through the plugin): answers a JSON request with a JSON reply.
/// Requests: {"action":"ws_info"} → {"file","count","frame","filter","capturing","live"};
/// {"action":"apply_filter","filter"} → {"ok"}; {"action":"goto","frame"}; {"action":"mark",
/// "frames":[…],"on"}; {"action":"open_file","path"}; {"action":"capture_start"} /
/// {"action":"capture_stop"}; {"action":"follow","tcp","stream"}; {"action":"stats","what"};
/// {"action":"toast","text"}.
pub type HostFn = Arc<dyn Fn(&Value) -> Value + Send + Sync>;

/// What the host last said about Wireshark's window.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WsInfo {
    pub file: String,
    pub count: u64,
    pub frame: u32,
    pub filter: String,
    pub capturing: bool,
}

pub struct Shared {
    pub store: Arc<Mutex<Store>>,
    capture: Mutex<Option<Capture>>,
    pub log: Mutex<Vec<LogLine>>,
    pub requests: Mutex<Vec<UiRequest>>,
    pub prefs: Mutex<Prefs>,
    wake: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    tools: Mutex<Option<Result<Tools, String>>>,
    host: Mutex<Option<HostFn>>,
    /// The last display filter the host was given (so the rows' subset is only recomputed when
    /// something changed).
    host_seen: Mutex<WsInfo>,
    /// No window: the agent's tool server is working on its own.
    pub headless: bool,
    /// What a caller of the port must show (written beside the port, readable by the owner only).
    pub secret: String,
    /// The mark of the calls of the panel's own session with an installed agent: those were
    /// already allowed through the agent's own permission request.
    pub session: String,
    approvals: Mutex<Vec<Approval>>,
    next_approval: std::sync::atomic::AtomicU64,
    /// Wireshark's window actions the plugin did not find (None until the host was asked).
    host_missing: Mutex<Option<Vec<String>>>,
}

impl Shared {
    pub fn new(headless: bool) -> Arc<Shared> {
        let prefs = if headless { Prefs::default() } else { Prefs::load() };
        if !headless {
            crate::lang::set(&prefs.language);
        }
        Arc::new(Shared {
            store: Arc::new(Mutex::new(Store::default())),
            capture: Mutex::new(None),
            log: Mutex::new(Vec::new()),
            requests: Mutex::new(Vec::new()),
            prefs: Mutex::new(prefs),
            wake: Mutex::new(None),
            tools: Mutex::new(None),
            host: Mutex::new(None),
            host_seen: Mutex::new(WsInfo::default()),
            headless,
            secret: random_token(),
            session: random_token(),
            approvals: Mutex::new(Vec::new()),
            next_approval: std::sync::atomic::AtomicU64::new(1),
            host_missing: Mutex::new(None),
        })
    }

    pub fn set_wake(&self, f: Arc<dyn Fn() + Send + Sync>) {
        *self.wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }
    pub fn waker(&self) -> Arc<dyn Fn() + Send + Sync> {
        self.wake.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| Arc::new(|| {}))
    }
    pub fn wake(&self) {
        (self.waker())();
    }
    pub fn st(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn prefs(&self) -> MutexGuard<'_, Prefs> {
        self.prefs.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Wireshark answers for the window from now on.
    pub fn set_host(&self, f: HostFn) {
        *self.host.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    /// What the host last said about the window (file, count, frame, filter).
    pub fn host_seen(&self) -> WsInfo {
        self.host_seen.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn has_host(&self) -> bool {
        self.host.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    /// Ask the host (None without one, or when it didn't answer).
    pub fn host(&self, request: Value) -> Option<Value> {
        let f = self.host.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
        let v = f(&request);
        if v.is_null() { None } else { Some(v) }
    }

    /// Take Wireshark's state into the store: the open file (its rows read with tshark when it
    /// changed or grew), the display filter, the selected packet. Returns what the host said.
    pub fn sync_from_host(&self) -> Option<WsInfo> {
        let v = self.host(json!({"action": "ws_info"}))?;
        let info = WsInfo {
            file: v.get("file").and_then(Value::as_str).unwrap_or("").to_owned(),
            count: v.get("count").and_then(Value::as_u64).unwrap_or(0),
            frame: v.get("frame").and_then(Value::as_u64).unwrap_or(0) as u32,
            filter: v.get("filter").and_then(Value::as_str).unwrap_or("").trim().to_owned(),
            capturing: v.get("capturing").and_then(Value::as_bool).unwrap_or(false),
        };
        self.st().host_marked = v.get("marked_count").and_then(Value::as_u64);
        let seen = self.host_seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let file_changed = seen.file != info.file;
        let grew = seen.count != info.count;
        if info.file.is_empty() {
            if file_changed {
                let mut st = self.st();
                st.clear();
                st.wireshark = None;
            }
            *self.host_seen.lock().unwrap_or_else(|e| e.into_inner()) = info.clone();
            return Some(info);
        }
        let path = PathBuf::from(&info.file);
        if file_changed || grew {
            if let Ok(tools) = self.tools() {
                if let Ok(rows) = tools.load_rows(&path) {
                    let mut st = self.st();
                    if file_changed {
                        let keep_marks = st.file.as_deref() == Some(path.as_path());
                        if !keep_marks {
                            st.marks.clear();
                        }
                        st.file = Some(path.clone());
                        st.source = Path::new(&info.file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| info.file.clone());
                        st.filter = None;
                        st.dirty = false;
                    }
                    for r in &rows {
                        if let Some(c) = &r.comment {
                            let m = st.marks.entry(r.n).or_default();
                            if m.comment.is_none() {
                                m.comment = Some(c.clone());
                            }
                        }
                    }
                    st.displayed = rows.iter().map(|r| r.n).collect();
                    st.rows = rows;
                    st.host_count = info.count;
                    st.capturing = info.capturing;
                    st.generation += 1;
                }
            }
        }
        let filter_changed = seen.filter != info.filter || file_changed || grew;
        if filter_changed {
            let list: Option<Vec<u32>> = if info.filter.is_empty() {
                Some(self.st().rows.iter().map(|r| r.n).collect())
            } else {
                self.tools().ok().and_then(|t| t.filter_numbers(&path, &info.filter).ok())
            };
            let mut st = self.st();
            st.filter = if info.filter.is_empty() { None } else { Some(info.filter.clone()) };
            if let Some(l) = list {
                st.set_displayed(l);
            }
        }
        {
            let mut st = self.st();
            st.capturing = info.capturing;
            if info.frame > 0 && st.row(info.frame).is_some() {
                st.selected = Some(info.frame);
            }
        }
        *self.host_seen.lock().unwrap_or_else(|e| e.into_inner()) = info.clone();
        Some(info)
    }

    /// Wireshark's command-line tools, looked for once (the preference first).
    pub fn tools(&self) -> Result<Tools, String> {
        let mut t = self.tools.lock().unwrap_or_else(|e| e.into_inner());
        if t.is_none() {
            let hint = self.prefs().tshark_path.clone();
            *t = Some(tshark::locate(if hint.trim().is_empty() { None } else { Some(Path::new(hint.trim())) }));
        }
        t.clone().unwrap_or_else(|| Err(crate::t!("tshark non trovato", "tshark not found").into()))
    }

    /// Forget the tools found (after the person changed the path).
    pub fn relocate_tools(&self) {
        *self.tools.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    pub fn note(&self, tool: &str, text: impl Into<String>, ok: bool) {
        self.note_call(tool, text, ok, String::new(), String::new());
    }

    pub fn note_call(&self, tool: &str, text: impl Into<String>, ok: bool, args: String, result: String) {
        let mut log = self.log.lock().unwrap_or_else(|e| e.into_inner());
        log.push(LogLine { when: Instant::now(), tool: tool.to_owned(), text: text.into(), ok, args, result });
        if log.len() > 400 {
            log.drain(..100);
        }
        drop(log);
        self.wake();
    }

    /// Ask the panel whether a call from outside may change the window; waits for the answer
    /// (at most 100 s, then it is a no). Without a window there is nobody to ask and nothing of
    /// the person's to change: yes.
    pub fn ask_approval(&self, tool: &str, detail: &str) -> bool {
        if self.headless {
            return true;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let id = self.next_approval.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.approvals.lock().unwrap_or_else(|e| e.into_inner()).push(Approval { id, tool: tool.to_owned(), detail: detail.to_owned(), answer: tx });
        self.wake();
        let yes = rx.recv_timeout(std::time::Duration::from_secs(100)).unwrap_or(false);
        self.approvals.lock().unwrap_or_else(|e| e.into_inner()).retain(|a| a.id != id);
        yes
    }

    #[cfg(test)]
    pub fn push_approval_for_test(&self, tool: &str, detail: &str, answer: std::sync::mpsc::Sender<bool>) {
        let id = self.next_approval.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.approvals.lock().unwrap_or_else(|e| e.into_inner()).push(Approval { id, tool: tool.to_owned(), detail: detail.to_owned(), answer });
    }

    /// The approvals waiting (the panel takes them and answers each).
    pub fn take_approvals(&self) -> Vec<Approval> {
        std::mem::take(&mut *self.approvals.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Wireshark's window actions that this Wireshark doesn't have (asked of the host once):
    /// their object names, as the plugin looks for them.
    pub fn host_missing(&self) -> Vec<String> {
        if !self.has_host() {
            return Vec::new();
        }
        if let Some(m) = self.host_missing.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            return m;
        }
        let Some(v) = self.host(json!({"action": "caps"})) else { return Vec::new() };
        let Some(list) = v.get("missing").and_then(Value::as_array) else { return Vec::new() };
        let m: Vec<String> = list.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect();
        *self.host_missing.lock().unwrap_or_else(|e| e.into_inner()) = Some(m.clone());
        m
    }

    /// Whether Wireshark has the window action `name` (true without a host, or when unknown).
    pub fn host_has(&self, name: &str) -> bool {
        !self.host_missing().iter().any(|m| m == name)
    }

    pub fn request(&self, r: UiRequest) {
        self.requests.lock().unwrap_or_else(|e| e.into_inner()).push(r);
        self.wake();
    }
    pub fn take_requests(&self) -> Vec<UiRequest> {
        std::mem::take(&mut *self.requests.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Open a capture file in place of what is shown. Returns the number of packets. With a
    /// host, Wireshark opens it and the store follows.
    pub fn open(&self, path: &Path) -> Result<usize, String> {
        if !path.is_file() {
            return Err(crate::tf!("Il file {} non esiste.", "The file {} does not exist.", path.display()));
        }
        if self.has_host() {
            if !self.host_has("openCaptureFile") {
                return Err(crate::t!("Questa versione di Wireshark non lascia aprire un file al plugin: chiedi alla persona di aprirlo da File › Apri.", "This version of Wireshark does not let the plugin open a file: ask the person to open it from File › Open.").into());
            }
            let r = self.host(json!({"action": "open_file", "path": path})).ok_or(crate::t!("Wireshark non ha risposto.", "Wireshark did not answer."))?;
            if !r.get("ok").and_then(Value::as_bool).unwrap_or(false) {
                return Err(r.get("error").and_then(Value::as_str).unwrap_or(crate::t!("Wireshark non ha aperto il file.", "Wireshark did not open the file.")).to_owned());
            }
            for _ in 0..40 {
                std::thread::sleep(std::time::Duration::from_millis(250));
                if let Some(info) = self.sync_from_host() {
                    if Path::new(&info.file) == path || info.file.ends_with(&path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()) {
                        return Ok(self.st().rows.len());
                    }
                }
            }
            return Ok(self.st().rows.len());
        }
        self.stop_capture();
        let tools = self.tools()?;
        {
            let mut st = self.st();
            st.loading = true;
            st.generation += 1;
        }
        self.wake();
        let rows = tools.load_rows(path);
        let mut st = self.st();
        st.loading = false;
        let rows = match rows {
            Ok(r) => r,
            Err(e) => {
                st.generation += 1;
                drop(st);
                self.wake();
                return Err(e);
            }
        };
        let n = rows.len();
        st.clear();
        st.file = Some(path.to_path_buf());
        st.source = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        for r in &rows {
            if let Some(c) = &r.comment {
                st.marks.insert(r.n, Mark { marked: false, comment: Some(c.clone()) });
            }
        }
        st.displayed = rows.iter().map(|r| r.n).collect();
        st.rows = rows;
        drop(st);
        if !self.headless {
            let mut p = self.prefs();
            p.remember_file(path);
            p.save();
        }
        self.write_actions();
        self.wake();
        Ok(n)
    }

    /// Read the live capture's file again (new packets), keeping filter, marks and selection.
    pub fn reload(&self) -> Result<usize, String> {
        let (file, filter) = {
            let st = self.st();
            (st.file.clone(), st.filter.clone())
        };
        let Some(file) = file else { return Ok(0) };
        let tools = self.tools()?;
        let rows = tools.load_rows(&file)?;
        let displayed = match &filter {
            Some(f) if !f.trim().is_empty() => tools.filter_numbers(&file, f).unwrap_or_else(|_| rows.iter().map(|r| r.n).collect()),
            _ => rows.iter().map(|r| r.n).collect(),
        };
        let mut st = self.st();
        let n = rows.len();
        st.rows = rows;
        st.set_displayed(displayed);
        drop(st);
        self.wake();
        Ok(n)
    }

    /// Save every packet (or only those shown) to `path` (.pcapng, or .pcap for the classic
    /// format). The marks' comments go with them.
    pub fn save(&self, path: &Path, only_displayed: bool) -> Result<usize, String> {
        let tools = self.tools()?;
        let (file, filter, comments, n_all, n_disp) = {
            let st = self.st();
            let comments: Vec<(u32, String)> = st.marks.iter().filter_map(|(n, m)| m.comment.clone().map(|c| (*n, c))).collect();
            (st.file.clone(), st.filter.clone(), comments, st.rows.len(), st.displayed.len())
        };
        let Some(file) = file else { return Err(crate::t!("Non ci sono pacchetti da salvare.", "There are no packets to save.").into()) };
        if n_all == 0 {
            return Err(crate::t!("Non ci sono pacchetti da salvare.", "There are no packets to save.").into());
        }
        let n = if only_displayed {
            let f = filter.clone().unwrap_or_default();
            tools.write_filtered(&file, &f, path)?;
            n_disp
        } else {
            tools.write_with_comments(&file, path, &comments)?;
            n_all
        };
        if !only_displayed && !self.has_host() {
            let mut st = self.st();
            st.file = Some(path.to_path_buf());
            st.source = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            st.dirty = false;
            st.generation += 1;
        }
        if !self.headless {
            let mut p = self.prefs();
            p.remember_file(path);
            p.save();
        }
        self.wake();
        Ok(n)
    }

    pub fn start_capture(&self, opts: Options) -> Result<(), String> {
        if self.has_host() {
            if !self.host_has("actionCaptureStart") {
                return Err(crate::t!("Questa versione di Wireshark non lascia avviare la cattura al plugin: chiedi alla persona di avviarla dal menu Cattura.", "This version of Wireshark does not let the plugin start a capture: ask the person to start it from the Capture menu.").into());
            }
            // Wireshark accepts the request and may still not capture (no interface selected,
            // no permission to capture): say so instead of reporting a capture that isn't there.
            // A Wireshark started on a file hasn't listed its interfaces yet, so the first try
            // finds none: it is asked to list them, then tried once more.
            let mut capturing = false;
            for attempt in 0..2 {
                if attempt == 1 {
                    let listed = self.host(json!({"action": "refresh_interfaces"})).and_then(|r| r.get("ok").and_then(Value::as_bool)).unwrap_or(false);
                    if !listed {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(if cfg!(test) { 10 } else { 3000 }));
                }
                let r = self.host(json!({"action": "capture_start", "interface": opts.iface, "filter": opts.filter})).ok_or(crate::t!("Wireshark non ha risposto.", "Wireshark did not answer."))?;
                if !r.get("ok").and_then(Value::as_bool).unwrap_or(false) {
                    return Err(r.get("error").and_then(Value::as_str).unwrap_or(crate::t!("Wireshark non ha avviato la cattura.", "Wireshark did not start the capture.")).to_owned());
                }
                for _ in 0..6 {
                    std::thread::sleep(std::time::Duration::from_millis(if cfg!(test) { 10 } else { 500 }));
                    if self.sync_from_host().is_some_and(|i| i.capturing) {
                        capturing = true;
                        break;
                    }
                }
                if capturing {
                    break;
                }
            }
            if !capturing {
                return Err(crate::t!("Wireshark non ha avviato la cattura: l'interfaccia indicata non esiste, nessuna interfaccia è scelta in Wireshark, oppure mancano i permessi per catturare. Chiedi alla persona di avviarla dal menu Cattura.", "Wireshark did not start the capture: the interface given does not exist, no interface is chosen in Wireshark, or the permissions to capture are missing. Ask the person to start it from the Capture menu.").into());
            }
            return Ok(());
        }
        self.stop_capture();
        let tools = self.tools()?;
        let cap = capture::start(&tools, opts.clone(), self.store.clone(), self.waker())?;
        {
            let mut st = self.st();
            st.clear();
            st.file = Some(cap.file.clone());
            st.source = format!("cattura su {}", opts.iface);
            st.capturing = true;
            st.capture_note = crate::t!("Cattura dal vivo in corso.", "Live capture running.").into();
        }
        *self.capture.lock().unwrap_or_else(|e| e.into_inner()) = Some(cap);
        if !self.headless {
            let mut p = self.prefs();
            p.iface = opts.iface.clone();
            p.capture_filter = opts.filter.clone();
            p.promisc = opts.promisc;
            p.save();
        }
        self.write_actions();
        self.wake();
        Ok(())
    }

    /// Stop the live capture, if one runs. Returns whether one was running.
    pub fn stop_capture(&self) -> bool {
        if self.has_host() {
            let was = self.sync_from_host().is_some_and(|i| i.capturing);
            let _ = self.host(json!({"action": "capture_stop"}));
            std::thread::sleep(std::time::Duration::from_millis(800));
            self.sync_from_host();
            return was;
        }
        let cap = self.capture.lock().unwrap_or_else(|e| e.into_inner()).take();
        match cap {
            Some(mut c) => {
                let was = c.running();
                c.stop();
                let _ = self.reload();
                let mut st = self.st();
                st.capturing = false;
                st.capture_note = String::new();
                st.dirty = !st.rows.is_empty();
                st.generation += 1;
                drop(st);
                self.wake();
                was
            }
            None => false,
        }
    }

    pub fn capture_running(&self) -> bool {
        if self.has_host() {
            return self.st().capturing;
        }
        self.capture.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|c| c.running())
    }

    /// The running (or last) capture's options, seconds since it started and whether it runs.
    pub fn capture_info(&self) -> Option<(Options, f64, bool)> {
        self.capture.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|c| (c.opts.clone(), c.started.elapsed().as_secs_f64(), c.running()))
    }

    /// Apply a display filter (empty shows everything). Returns how many packets are shown.
    pub fn apply_filter(&self, text: &str) -> Result<usize, String> {
        let text = text.trim();
        let file = self.st().file.clone();
        let list: Vec<u32> = if text.is_empty() {
            self.st().rows.iter().map(|r| r.n).collect()
        } else {
            let tools = self.tools()?;
            match &file {
                Some(f) => tools.filter_numbers(f, text)?,
                None => {
                    tools.validate_filter(text)?;
                    Vec::new()
                }
            }
        };
        let n = list.len();
        {
            let mut st = self.st();
            st.filter = if text.is_empty() { None } else { Some(text.to_owned()) };
            st.set_displayed(list);
        }
        if self.has_host() {
            let _ = self.host(json!({"action": "apply_filter", "filter": text}));
            if let Ok(mut seen) = self.host_seen.lock() {
                seen.filter = text.to_owned();
            }
        }
        if !self.headless && !text.is_empty() {
            let mut p = self.prefs();
            p.remember_filter(text);
            p.save();
        }
        self.write_actions();
        self.wake();
        Ok(n)
    }

    /// Select packet `number` and scroll the list to it.
    pub fn select(&self, number: u32) -> bool {
        let mut st = self.st();
        if st.row(number).is_none() {
            return false;
        }
        st.selected = Some(number);
        st.reveal = Some(number);
        st.generation += 1;
        drop(st);
        if self.has_host() {
            let _ = self.host(json!({"action": "goto", "frame": number}));
            if let Ok(mut seen) = self.host_seen.lock() {
                seen.frame = number;
            }
        }
        self.write_actions();
        self.wake();
        true
    }

    /// Mark packets and give them a comment.
    pub fn mark(&self, numbers: &[u32], comment: Option<&str>, on: bool) -> usize {
        self.mark_told(numbers, comment, on).0
    }

    /// Like `mark`, and whether Wireshark's own window marked them all too (None without a host:
    /// the marks live here). A packet the display filter hides can't be marked there.
    pub fn mark_told(&self, numbers: &[u32], comment: Option<&str>, on: bool) -> (usize, Option<bool>) {
        let mut st = self.st();
        let mut n = 0;
        let mut done = Vec::new();
        for &num in numbers {
            if st.row(num).is_none() {
                continue;
            }
            let m = st.marks.entry(num).or_default();
            m.marked = on;
            if let Some(c) = comment.filter(|c| !c.trim().is_empty()) {
                m.comment = Some(c.trim().to_owned());
            }
            done.push(num);
            n += 1;
        }
        if n > 0 {
            st.dirty = true;
            st.generation += 1;
        }
        drop(st);
        let mut shown = None;
        if n > 0 && self.has_host() {
            shown = Some(self.host_has("actionEditMarkSelected") && self.host(json!({"action": "mark", "frames": done, "on": on, "comment": comment.unwrap_or("")})).is_some_and(|r| r.get("ok").and_then(Value::as_bool).unwrap_or(false)));
        }
        self.write_actions();
        self.wake();
        (n, shown)
    }

    /// Close what is shown (after stopping a live capture).
    pub fn close(&self) {
        self.stop_capture();
        self.st().clear();
        self.write_actions();
        self.wake();
    }

    /// Take over the capture the Lua bridge exported (its context file): the file, its label,
    /// the filter applied there and the selected packet.
    pub fn load_context(&self, path: &Path) -> Result<String, String> {
        let text = std::fs::read_to_string(path).map_err(|e| crate::tf!("non riesco a leggere il contesto di Wireshark: {e}", "cannot read Wireshark's context: {e}"))?;
        let v: Value = serde_json::from_str(&text).map_err(|e| crate::tf!("contesto di Wireshark non valido: {e}", "Wireshark's context is not valid: {e}"))?;
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let capture = s("capture");
        let ctx = WsContext {
            name: if s("name").is_empty() { crate::t!("Cattura Wireshark", "Wireshark capture").into() } else { s("name") },
            filter: s("filter"),
            selected: v.get("selected").and_then(Value::as_u64).map(|n| n as u32),
            count: v.get("count").and_then(Value::as_u64).unwrap_or(0),
            truncated: v.get("truncated").and_then(Value::as_bool).unwrap_or(false),
        };
        let mut summary;
        if !capture.is_empty() && Path::new(&capture).is_file() {
            let n = self.open(Path::new(&capture))?;
            summary = crate::tf!("Da Wireshark: {} ({n} pacchetti)", "From Wireshark: {} ({n} packets)", ctx.name);
            {
                let mut st = self.st();
                st.source = ctx.name.clone();
                st.wireshark = Some(ctx.clone());
            }
            if !ctx.filter.trim().is_empty() {
                if let Ok(k) = self.apply_filter(&ctx.filter) {
                    summary.push_str(&crate::tf!(", filtro «{}»: {k} mostrati", ", filter «{}»: {k} shown", ctx.filter));
                }
            }
            if let Some(sel) = ctx.selected {
                self.select(sel);
                summary.push_str(&format!(", pacchetto {sel} selezionato"));
            }
        } else {
            summary = crate::tf!("Wireshark non ha esportato i pacchetti ({}).", "Wireshark did not export the packets ({}).", if capture.is_empty() { crate::t!("nessun file", "no file") } else { crate::t!("file mancante", "file missing") });
            let mut st = self.st();
            st.wireshark = Some(ctx);
            st.generation += 1;
        }
        self.wake();
        Ok(summary)
    }

    /// What the Lua bridge applies on «Applica le azioni dell'agente»: the filter, the marks
    /// with their comments, the selected packet, the file open here. Not written with a host
    /// (the plugin applies everything itself).
    pub fn write_actions(&self) {
        if self.has_host() {
            return;
        }
        let st = self.st();
        let marks: Vec<Value> = st.marks.iter().filter(|(_, m)| m.marked).map(|(n, m)| json!([n, m.comment.clone().unwrap_or_default()])).collect();
        let v = json!({
            "source": "wire-orchestrator-agent",
            "version": 1,
            "filter": st.filter.clone().unwrap_or_default(),
            "marks": marks,
            "goto": st.selected,
            "open": st.file.as_ref().map(|p| p.display().to_string()),
            "written": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        });
        drop(st);
        let path = actions_path();
        let tmp = path.with_extension("json.part");
        if std::fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}
