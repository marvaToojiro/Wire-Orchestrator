// SPDX-License-Identifier: GPL-2.0-or-later
//! The C interface the Wireshark plugin uses. The plugin's panel (C++/Qt, inside Wireshark's
//! window) owns no logic: it polls the core for everything it draws (`woa_core_poll`, JSON),
//! sends what the person did (`woa_core_command`, JSON), and answers for Wireshark's window
//! through the host callback (which file is open, apply a filter, go to a packet, mark…).
//!
//! Call `woa_core_new/poll/command/free` from one thread (the GUI's). The host callback is
//! called from the core's worker threads too: the plugin marshals it to the GUI thread.

use crate::commands::{self, LineHost};
use crate::dock::{Decision, Dock, Item, Perms, Phase, Pick};
use crate::state::{self, Shared, UiRequest};
use crate::{api, bridge, keys, tshark};
use serde_json::{Value, json};
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The host callback: a JSON request in, a JSON reply out (allocated with `malloc`; the core
/// frees it with `free`). A null reply means "no answer".
pub type HostCallback = Option<unsafe extern "C" fn(user: *mut c_void, request: *const c_char) -> *mut c_char>;

extern "C" {
    fn free(p: *mut c_void);
}

struct HostHandle {
    cb: unsafe extern "C" fn(user: *mut c_void, request: *const c_char) -> *mut c_char,
    user: *mut c_void,
}
unsafe impl Send for HostHandle {}
unsafe impl Sync for HostHandle {}

impl HostHandle {
    fn call(&self, request: &Value) -> Value {
        let Ok(text) = CString::new(request.to_string()) else { return Value::Null };
        let reply = unsafe { (self.cb)(self.user, text.as_ptr()) };
        if reply.is_null() {
            return Value::Null;
        }
        let s = unsafe { CStr::from_ptr(reply) }.to_string_lossy().into_owned();
        unsafe { free(reply as *mut c_void) };
        serde_json::from_str(&s).unwrap_or(Value::Null)
    }
}

/// The core as the plugin holds it.
pub struct Core {
    sh: Arc<Shared>,
    dock: Dock,
    host: Option<Arc<HostHandle>>,
    syncing: Arc<AtomicBool>,
    toasts: Vec<String>,
    /// The items' count and the last change seen, so the panel redraws the transcript only when
    /// something changed.
    revision: u64,
    last_fingerprint: String,
}

fn c_string(s: String) -> *mut c_char {
    CString::new(s.replace('\0', "")).map(CString::into_raw).unwrap_or(std::ptr::null_mut())
}

fn parse(json: *const c_char) -> Value {
    if json.is_null() {
        return Value::Null;
    }
    let s = unsafe { CStr::from_ptr(json) }.to_string_lossy();
    serde_json::from_str(&s).unwrap_or(Value::Null)
}

/// Create the core. `host` answers for Wireshark's window (may be null for a window of its own).
///
/// # Safety
/// `user` is handed back to `host` as given.
#[no_mangle]
pub unsafe extern "C" fn woa_core_new(host: HostCallback, user: *mut c_void) -> *mut Core {
    let sh = Shared::new(false);
    let handle = host.map(|cb| Arc::new(HostHandle { cb, user }));
    if let Some(h) = &handle {
        let h2 = h.clone();
        sh.set_host(Arc::new(move |req: &Value| h2.call(req)));
    }
    let prefs = sh.prefs().clone();
    let mut dock = Dock::new();
    dock.open = prefs.agent_open;
    dock.width = prefs.agent_width;
    dock.load(&prefs);
    // Installed agents reach this core (through `wire-orchestrator-agent mcp`) on the port file.
    let _ = bridge::serve(sh.clone(), None, None);
    Box::into_raw(Box::new(Core { sh, dock, host: handle, syncing: Arc::new(AtomicBool::new(false)), toasts: Vec::new(), revision: 0, last_fingerprint: String::new() }))
}

/// Release the core: stops the agent and the port.
///
/// # Safety
/// `core` comes from `woa_core_new` and isn't used afterwards.
#[no_mangle]
pub unsafe extern "C" fn woa_core_free(core: *mut Core) {
    if core.is_null() {
        return;
    }
    let mut c = Box::from_raw(core);
    c.dock.stop();
    c.sh.stop_capture();
    bridge::stop_serving();
}

/// Free a string the core returned.
///
/// # Safety
/// `s` comes from this library.
#[no_mangle]
pub unsafe extern "C" fn woa_free(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

#[no_mangle]
pub extern "C" fn woa_version() -> *const c_char {
    static V: std::sync::OnceLock<CString> = std::sync::OnceLock::new();
    V.get_or_init(|| CString::new(state::VERSION).unwrap_or_default()).as_ptr()
}

/// The panel's whole state as JSON (see `Core::state`).
///
/// # Safety
/// `core` comes from `woa_core_new`.
#[no_mangle]
pub unsafe extern "C" fn woa_core_poll(core: *mut Core) -> *mut c_char {
    if core.is_null() {
        return std::ptr::null_mut();
    }
    let c = &mut *core;
    c.tick();
    c_string(c.state().to_string())
}

/// Something the person did, as JSON `{"cmd": …}`; the reply is JSON `{"ok": …}`.
///
/// # Safety
/// `core` comes from `woa_core_new`; `json` is a C string.
#[no_mangle]
pub unsafe extern "C" fn woa_core_command(core: *mut Core, json: *const c_char) -> *mut c_char {
    if core.is_null() {
        return std::ptr::null_mut();
    }
    let c = &mut *core;
    let v = parse(json);
    let reply = c.command(&v);
    c_string(reply.to_string())
}

/// The window around the command line, when Wireshark is the window.
struct FfiLineHost<'a> {
    sh: &'a Arc<Shared>,
    host: Option<Arc<HostHandle>>,
}

impl LineHost for FfiLineHost<'_> {
    fn open_dialog(&mut self) {
        if let Some(h) = &self.host {
            h.call(&json!({"action": "open_dialog"}));
        }
    }
    fn save_dialog(&mut self) {
        if let Some(h) = &self.host {
            h.call(&json!({"action": "save_dialog"}));
        }
    }
    fn open_path(&mut self, path: PathBuf) -> Result<usize, String> {
        self.sh.open(&path)
    }
    fn start_capture(&mut self, iface: Option<String>) -> Result<String, String> {
        let name = iface.unwrap_or_else(|| self.sh.prefs().iface.clone());
        self.sh.start_capture(crate::capture::Options { iface: name.clone(), filter: String::new(), promisc: true, max_packets: None, duration: None })?;
        Ok(if name.is_empty() { crate::t!("l'interfaccia scelta in Wireshark", "the interface chosen in Wireshark").into() } else { name })
    }
    fn apply_filter(&mut self, text: &str) -> Result<usize, String> {
        self.sh.apply_filter(text)
    }
    fn goto_number(&mut self, n: u32) -> bool {
        if !self.sh.st().displayed.contains(&n) {
            return false;
        }
        self.sh.select(n)
    }
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_owned()
}
fn b(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}
fn n(v: &Value, k: &str) -> usize {
    v.get(k).and_then(Value::as_u64).unwrap_or(0) as usize
}

impl Core {
    /// Every poll: the session's events, the window's log, what the host says about the window
    /// (in the background when it means reading the file again), the form's checks.
    fn tick(&mut self) {
        let sh = self.sh.clone();
        self.dock.poll(&sh);
        for r in sh.take_requests() {
            match r {
                UiRequest::Follow { tcp, stream } => {
                    if let Some(h) = &self.host {
                        h.call(&json!({"action": "follow", "tcp": tcp, "stream": stream}));
                    }
                }
                UiRequest::Stats(what) => {
                    if let Some(h) = &self.host {
                        h.call(&json!({"action": "stats", "what": what}));
                    }
                }
                UiRequest::Raise => {
                    self.dock.open = true;
                    self.dock.minimized = false;
                }
                UiRequest::Context(p) => match sh.load_context(&p) {
                    Ok(t) | Err(t) => self.toasts.push(t),
                },
                UiRequest::Open(p) => match sh.open(&p) {
                    Ok(k) => self.toasts.push(format!("Aperto: {k} pacchetti")),
                    Err(e) => self.toasts.push(e),
                },
            }
        }
        if self.host.is_some() && !self.syncing.load(Ordering::Relaxed) {
            // Cheap look first; the file is read again only in the background.
            if let Some(v) = sh.host(json!({"action": "ws_info"})) {
                let seen = sh.host_seen();
                let file = v.get("file").and_then(Value::as_str).unwrap_or("");
                let count = v.get("count").and_then(Value::as_u64).unwrap_or(0);
                let filter = v.get("filter").and_then(Value::as_str).unwrap_or("").trim();
                let frame = v.get("frame").and_then(Value::as_u64).unwrap_or(0) as u32;
                let capturing = v.get("capturing").and_then(Value::as_bool).unwrap_or(false);
                sh.st().host_marked = v.get("marked_count").and_then(Value::as_u64);
                if seen.file != file || seen.count != count || seen.filter != filter {
                    self.syncing.store(true, Ordering::Relaxed);
                    let flag = self.syncing.clone();
                    let sh2 = sh.clone();
                    std::thread::spawn(move || {
                        sh2.sync_from_host();
                        flag.store(false, Ordering::Relaxed);
                        sh2.wake();
                    });
                } else {
                    let mut st = sh.st();
                    st.capturing = capturing;
                    if frame > 0 && st.row(frame).is_some() && st.selected != Some(frame) {
                        st.selected = Some(frame);
                    }
                }
            }
        }
        // The settings' background checks (the services' models, the local models).
        if let Some((who, rx)) = self.dock.form.checking.take() {
            match rx.try_recv() {
                Ok(Ok(models)) => {
                    let k = models.len();
                    let mut note = if k == 0 { crate::t!("Il servizio risponde, ma non elenca modelli da chat.", "The service answers, but lists no chat models.").to_owned() } else if k == 1 { crate::t!("Il servizio risponde: 1 modello.", "The service answers: 1 model.").to_owned() } else { crate::tf!("Il servizio risponde: {k} modelli.", "The service answers: {k} models.") };
                    // The address that answered, when it isn't the one typed, takes its place.
                    let fixed = self.dock.form.fixed_url.lock().unwrap_or_else(|e| e.into_inner()).take();
                    let mut url = match &who {
                        None => api::normalize_url(&self.dock.form.url),
                        Some(id) => self.dock.api_agents.iter().find(|a| a.id == *id).map(|a| a.url.clone()).unwrap_or_default(),
                    };
                    if let Some(f) = fixed {
                        note.push_str(&crate::tf!(" Indirizzo corretto in {f}.", " Address corrected to {f}."));
                        match &who {
                            None => self.dock.form.url = f.clone(),
                            Some(id) => {
                                if let Some(a) = self.dock.api_agents.iter_mut().find(|a| a.id == *id) {
                                    a.url = f.clone();
                                }
                                self.dock.save(&self.sh.clone());
                            }
                        }
                        url = f;
                    }
                    if let Some(w) = api::exposure_note(&url) {
                        note.push_str(&format!(" {w}"));
                    }
                    self.dock.form.note = Some((true, note));
                    if who.is_none() && self.dock.form.model.trim().is_empty() {
                        self.dock.form.model = models.first().map(|m| m.0.clone()).unwrap_or_default();
                    }
                    self.dock.form.models = models;
                    self.dock.form.models_for = who;
                }
                Ok(Err(e)) => self.dock.form.note = Some((false, e)),
                Err(std::sync::mpsc::TryRecvError::Empty) => self.dock.form.checking = Some((who, rx)),
                Err(_) => self.dock.form.note = Some((false, crate::t!("Verifica non riuscita.", "Check failed.").into())),
            }
        }
        if let Some(rx) = self.dock.form.local.take() {
            match rx.try_recv() {
                Ok(found) => self.dock.form.found = found,
                Err(std::sync::mpsc::TryRecvError::Empty) => self.dock.form.local = Some(rx),
                Err(_) => {}
            }
        }
    }

    /// The transcript's fingerprint: the panel redraws it when this changes.
    fn fingerprint(&self) -> String {
        let d = &self.dock;
        let mut f = format!("{}{}|{}|{}|{}|{}|{}|{:?}|{}|", crate::lang::code(), d.items.len(), d.queued.len(), d.busy(), d.stopping.is_some(), d.phase as u8, d.open_tools.len(), d.editing.as_ref().map(|(k, _)| *k), d.stopped);
        for it in &d.items {
            match it {
                Item::User { text, chips } => f.push_str(&format!("u{}{}", text.len(), chips.len())),
                Item::Text(t) | Item::Thought(t) | Item::Note(t) | Item::Error(t) => f.push_str(&format!("t{}", t.len())),
                Item::Cmd { text, result, ok } => f.push_str(&format!("c{}{}{}", text.len(), result.len(), ok)),
                Item::Tool { state, summary, result, args, .. } => f.push_str(&format!("T{}{}{}{}", state.id(), summary.len(), result.len(), args.len())),
                Item::Did { text, ok, .. } => f.push_str(&format!("D{}{}", text.len(), ok)),
                Item::Plan(p) => f.push_str(&format!("P{}", p.iter().map(|(t, s)| format!("{}{s}", t.len())).collect::<String>())),
                Item::Done { undone, changes, .. } => f.push_str(&format!("E{undone}{changes}")),
                Item::Perm { answered, .. } => f.push_str(&format!("A{:?}", answered)),
            }
            f.push(',');
        }
        for q in &d.queued {
            f.push_str(&format!("q{}", q.text.len()));
        }
        f
    }

    fn item_json(&self, i: usize, item: &Item) -> Value {
        let secs = self.dock.times.get(i).map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
        let ago = crate::engine::ago(secs);
        let open = self.dock.open_tools.contains(&i);
        match item {
            Item::User { text, chips } => json!({"kind": "user", "text": text, "chips": chips, "ago": ago}),
            Item::Text(t) => json!({"kind": "text", "text": t, "ago": ago}),
            Item::Thought(t) => json!({"kind": "thought", "text": t, "folded": self.dock.thinking_folded}),
            Item::Tool { name, summary, state, args, result, .. } => {
                let summary = if summary.is_empty() { crate::tools::tool_label(name) } else { summary.clone() };
                let raw = !summary.contains(' ') && summary.contains('_');
                json!({"kind": "tool", "summary": summary, "raw": raw, "state": state.id(), "word": state.word(), "args": args, "result": result, "ago": ago, "open": open})
            }
            Item::Did { tool, text, ok, outside, args, result } => {
                let what = if text.is_empty() { crate::tools::tool_label(tool) } else { crate::engine::clip(text, 120) };
                let what = if *outside { crate::tf!("Da un altro agente: {what}", "From another agent: {what}") } else { what };
                let st = if *ok { crate::engine::ToolState::Done } else { crate::engine::ToolState::Failed };
                json!({"kind": "tool", "summary": what, "raw": false, "state": st.id(), "word": st.word(), "args": args, "result": result, "ago": ago, "open": open})
            }
            Item::Cmd { text, result, ok } => {
                let st = if *ok { crate::engine::ToolState::Done } else { crate::engine::ToolState::Failed };
                json!({"kind": "tool", "summary": format!(">_ {text}"), "raw": false, "state": st.id(), "word": st.word(), "args": "", "result": result, "ago": ago, "open": open})
            }
            Item::Plan(p) => json!({"kind": "plan", "steps": p.iter().map(|(t, s)| json!({"text": t, "status": s})).collect::<Vec<_>>()}),
            Item::Note(t) => json!({"kind": "note", "text": t}),
            Item::Error(t) => json!({"kind": "error", "text": t}),
            Item::Done { cost, secs, answered, changes, snapshot, undone } => json!({"kind": "done", "cost": cost, "secs": crate::engine::span(*secs), "answered": answered, "changes": changes, "undoable": snapshot.is_some() && !undone && !self.dock.busy(), "undone": undone}),
            Item::Perm { tool, title, detail, answered, .. } => json!({"kind": "perm", "what": if title.is_empty() { crate::tools::tool_label(tool) } else { title.clone() }, "detail": crate::engine::clip(detail.trim(), 300), "answered": answered}),
        }
    }

    /// The panel's state.
    fn state(&mut self) -> Value {
        let fp = self.fingerprint();
        if fp != self.last_fingerprint {
            self.revision += 1;
            self.last_fingerprint = fp;
        }
        let d = &self.dock;
        let (tone, status) = d.status();
        let choice = d.choice();
        let items: Vec<Value> = d.items.iter().enumerate().map(|(i, it)| self.item_json(i, it)).collect();
        let st = self.sh.st();
        let window = json!({
            "file": st.file.as_ref().map(|p| p.display().to_string()),
            "source": st.source,
            "count": st.rows.len(),
            "displayed": st.displayed.len(),
            "filter": st.filter.clone().unwrap_or_default(),
            "selected": st.selected,
            "capturing": st.capturing,
            "marked": st.marked(),
            "loading": st.loading,
            "stream": crate::dock::selected_stream(&st).map(|(p, s, _)| format!("{} {s}", p.to_uppercase())),
        });
        drop(st);
        let busy_text = if d.waiting_answer() {
            crate::t!("In attesa della tua risposta", "Waiting for your answer").to_owned()
        } else if d.stopping.is_some() {
            crate::t!("Arresto…", "Stopping…").to_owned()
        } else if d.phase == Phase::Starting {
            if d.status_note.is_empty() { crate::t!("Avvio dell'agente…", "Starting the agent…").to_owned() } else { crate::engine::clip(&d.status_note, 80) }
        } else {
            crate::tf!("Sta pensando da {}", "Thinking for {}", crate::engine::span(d.turn.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0)))
        };
        let installed: Vec<Value> = crate::acp::AGENTS.iter().filter(|a| d.available.contains(&a.id)).map(|a| json!({"id": a.id, "title": a.title, "login": a.login})).collect();
        let missing: Vec<Value> = crate::acp::AGENTS.iter().filter(|a| !d.available.contains(&a.id)).map(|a| json!({"id": a.id, "title": a.title, "login": a.login})).collect();
        let tools = self.sh.tools();
        let toasts = std::mem::take(&mut self.toasts);
        let f = &self.dock.form;
        json!({
            "version": state::VERSION,
            "revision": self.revision,
            "lang": crate::lang::code(),
            "open": d.open,
            "minimized": d.minimized,
            "width": d.width,
            "phase": match d.phase { Phase::Off => "off", Phase::Starting => "starting", Phase::Ready => "ready", Phase::Failed => "failed" },
            "busy": d.busy(),
            "busy_text": busy_text,
            "status": {"tone": tone.id(), "text": status},
            "waiting_answer": d.waiting_answer(),
            "stopping": d.stopping.is_some(),
            "stopped": d.stopped,
            "turn_secs": d.turn.map(|t| crate::engine::span(t.elapsed().as_secs_f64())),
            "agent": choice.as_ref().map(|c| json!({"id": c.id(), "title": c.title()})),
            "choices": d.choices().iter().map(|c| json!({"id": c.id(), "title": c.title()})).collect::<Vec<_>>(),
            "show_model": d.phase == Phase::Ready || !d.models.is_empty(),
            "models": d.models.iter().map(|(v, n)| json!({"value": v, "name": n})).collect::<Vec<_>>(),
            "model_current": d.model_current,
            "model_name": d.model_name(),
            "perms": d.perms.id(),
            "perms_label": d.perms.label(),
            "perms_title": d.perms.title(),
            "perms_all": Perms::ALL.iter().map(|p| json!({"id": p.id(), "label": p.label(), "note": p.note(), "title": p.title()})).collect::<Vec<_>>(),
            "attach_view": d.attach_view,
            "attach_sel": d.attach_sel,
            "picked": d.picked.iter().map(|p| match p { Pick::Marked => "marked", Pick::Filter => "filter", Pick::Stream => "stream" }).collect::<Vec<_>>(),
            "files": d.files.iter().map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).collect::<Vec<_>>(),
            "turn_changes": d.turn_changes,
            "items": items,
            "queued": d.queued.iter().map(|q| json!({"text": q.text, "chips": q.chips})).collect::<Vec<_>>(),
            "editing": d.editing.as_ref().map(|(k, t)| json!({"index": k, "text": t})),
            "history_open": d.history_open,
            "unseen": d.unseen,
            "settings_open": d.settings_open,
            "confirm_new": d.confirm_new,
            "focus_chat": d.focus_chat,
            "chat_input": d.chat_input,
            "window": window,
            "toasts": toasts,
            "installed": installed,
            "missing": missing,
            "commands": commands::commands().iter().map(|(n, a, w)| json!({"name": n, "args": a, "what": w})).collect::<Vec<_>>(),
            "paths": {"support": state::support_dir().display().to_string(), "log": api::log_path().display().to_string()},
            "prefs": {
                "api_agents": d.api_agents.iter().map(|a| json!({"id": a.id, "name": a.name, "protocol": a.protocol, "url": a.url, "model": a.model, "needs_key": a.needs_key, "key_state": f.keys.get(&a.id).cloned().unwrap_or_default()})).collect::<Vec<_>>(),
                "always": d.always,
                "instructions": d.agent_instructions,
                "turn_limit": d.turn_limit,
                "default_steps": api::DEFAULT_STEPS,
                "thinking_folded": d.thinking_folded,
                "tshark_path": self.sh.prefs().tshark_path,
                "language": self.sh.prefs().language,
                "tshark": match &tools {
                    Ok(t) => json!({"ok": true, "version": t.version, "path": t.tshark.display().to_string(), "dumpcap": t.dumpcap.is_some(), "editcap": t.editcap.is_some(), "dftest": t.dftest.is_some()}),
                    Err(e) => json!({"ok": false, "error": e}),
                },
                "presets": api::PRESETS.iter().map(|p| json!({"name": p.name, "protocol": p.protocol, "url": p.url, "model": p.model, "needs_key": p.needs_key})).collect::<Vec<_>>(),
                "key_place": keys::place(),
                "form": {
                    "open": f.open, "preset": f.preset, "name": f.name, "protocol": f.protocol, "url": f.url, "model": f.model, "needs_key": f.needs_key,
                    "models": f.models.iter().map(|(v, n)| json!({"value": v, "name": n})).collect::<Vec<_>>(),
                    "models_for": f.models_for,
                    "note": f.note.as_ref().map(|(ok, t)| json!({"ok": ok, "text": t})),
                    "checking": f.checking.is_some(),
                    "found": f.found.iter().filter(|(i, _)| api::LOCAL_SERVERS.get(*i).is_some_and(|(_, url)| !d.api_agents.iter().any(|a| a.url.trim_end_matches('/') == *url))).map(|(i, m)| json!({"preset": i, "name": api::LOCAL_SERVERS[(*i).min(api::LOCAL_SERVERS.len() - 1)].0, "models": m.len(), "first": m.first().map(|x| x.0.clone())})).collect::<Vec<_>>(),
                },
            },
        })
    }

    /// Something the person did.
    fn command(&mut self, v: &Value) -> Value {
        let sh = self.sh.clone();
        let cmd = s(v, "cmd");
        let ok = json!({"ok": true});
        match cmd.as_str() {
            "send" => {
                let text = s(v, "text");
                let now = b(v, "now");
                let text = text.trim().to_owned();
                if text.is_empty() {
                    if now && !self.dock.queued.is_empty() {
                        self.dock.send_queue_now();
                    }
                    return ok;
                }
                let message = crate::kit::expand_command(&text).unwrap_or(text);
                let picked = self.dock.picked.clone();
                let files = self.dock.files.clone();
                let (context, chips) = crate::dock::compose(&sh, self.dock.attach_view, self.dock.attach_sel, &picked, &files);
                self.dock.picked.clear();
                self.dock.files.clear();
                self.dock.chat_input.clear();
                if now && self.dock.busy() {
                    self.dock.queued.insert(0, crate::dock::Queued { text: message, context, chips });
                    self.dock.send_queue_now();
                } else {
                    self.dock.ask(&sh, message, context, chips);
                }
                ok
            }
            "line" => {
                let mut dock = std::mem::take(&mut self.dock);
                let out = {
                    let mut host = FfiLineHost { sh: &sh, host: self.host.clone() };
                    commands::run_line(&mut host, &sh, &mut dock, s(v, "text"))
                };
                self.dock = dock;
                if let Some(t) = out.toast {
                    self.toasts.push(t);
                }
                json!({"ok": true, "open_history": out.open_history})
            }
            "chat_input" => {
                self.dock.chat_input = s(v, "text");
                ok
            }
            "stop" => {
                self.dock.request_stop();
                ok
            }
            "connect" => {
                self.dock.connect(&sh);
                ok
            }
            "disconnect" => {
                self.dock.disconnect();
                ok
            }
            "new" => {
                if self.dock.items.is_empty() || b(v, "confirmed") {
                    self.dock.reset();
                    self.dock.confirm_new = false;
                } else {
                    self.dock.confirm_new = true;
                }
                ok
            }
            "cancel_new" => {
                self.dock.confirm_new = false;
                ok
            }
            "clear_history" => {
                self.dock.clear_history();
                ok
            }
            "answer" => {
                let d = match s(v, "decision").as_str() {
                    "always" => Decision::Always,
                    "deny" => Decision::Deny,
                    _ => Decision::Once,
                };
                if self.dock.answer(n(v, "item"), d) {
                    self.dock.save(&sh);
                }
                ok
            }
            "undo" => {
                let done = self.dock.undo_changes(&sh, n(v, "item"));
                if done {
                    self.toasts.push(crate::t!("Modifiche dell'agente annullate", "The agent's changes were undone").into());
                }
                json!({"ok": done})
            }
            "toggle_tool" => {
                let k = n(v, "item");
                if !self.dock.open_tools.remove(&k) {
                    self.dock.open_tools.insert(k);
                }
                ok
            }
            "queue_remove" => {
                let k = n(v, "index");
                let d = &mut self.dock;
                if k < d.queued.len() {
                    d.queued.remove(k);
                    d.editing = match d.editing.take() {
                        Some((e, _)) if e == k => None,
                        Some((e, t)) if e > k => Some((e - 1, t)),
                        other => other,
                    };
                    if d.queued.is_empty() {
                        d.stopped = false;
                    }
                }
                ok
            }
            "queue_edit" => {
                let k = n(v, "index");
                if let Some(q) = self.dock.queued.get(k) {
                    self.dock.editing = Some((k, q.text.clone()));
                }
                ok
            }
            "queue_save" => {
                let k = n(v, "index");
                let t = s(v, "text");
                if let Some(q) = self.dock.queued.get_mut(k) {
                    if !t.trim().is_empty() {
                        q.text = t.trim().to_owned();
                    }
                }
                self.dock.editing = None;
                ok
            }
            "queue_cancel" => {
                self.dock.editing = None;
                ok
            }
            "send_now" => {
                self.dock.send_queue_now();
                ok
            }
            "set_agent" => {
                self.dock.set_agent(&sh, &s(v, "id"));
                ok
            }
            "set_model" => {
                self.dock.set_model(&sh, &s(v, "value"));
                ok
            }
            "set_perms" => {
                self.dock.set_perms(&sh, Perms::from_id(&s(v, "id")));
                ok
            }
            "attach" => {
                if let Some(x) = v.get("view").and_then(Value::as_bool) {
                    self.dock.attach_view = x;
                }
                if let Some(x) = v.get("sel").and_then(Value::as_bool) {
                    self.dock.attach_sel = x;
                }
                ok
            }
            "pick" => {
                let p = match s(v, "kind").as_str() {
                    "marked" => Pick::Marked,
                    "filter" => Pick::Filter,
                    _ => Pick::Stream,
                };
                if b(v, "on") {
                    if !self.dock.picked.contains(&p) {
                        self.dock.picked.push(p);
                    }
                } else {
                    self.dock.picked.retain(|x| *x != p);
                }
                ok
            }
            "add_file" => {
                let p = PathBuf::from(s(v, "path"));
                if p.is_file() && !self.dock.files.contains(&p) {
                    self.dock.files.push(p);
                }
                ok
            }
            "clear_files" => {
                self.dock.files.clear();
                ok
            }
            "open" => {
                self.dock.open = b(v, "on");
                self.dock.save(&sh);
                ok
            }
            "minimized" => {
                self.dock.minimized = b(v, "on");
                ok
            }
            "width" => {
                self.dock.width = v.get("value").and_then(Value::as_f64).unwrap_or(360.0) as f32;
                let mut p = sh.prefs();
                p.agent_width = self.dock.width;
                p.save();
                ok
            }
            "history" => {
                self.dock.history_open = b(v, "on");
                if b(v, "on") {
                    self.dock.unseen = false;
                }
                ok
            }
            "settings" => {
                self.dock.settings_open = b(v, "on");
                if self.dock.settings_open {
                    let agents = self.dock.api_agents.clone();
                    self.dock.form.refresh_keys(&agents);
                    self.dock.form.look_local();
                    self.dock.checked = None;
                    self.dock.refresh_agents();
                    if b(v, "add") {
                        self.dock.form.open = true;
                    }
                } else {
                    self.dock.form.open = false;
                    self.dock.form.key.clear();
                    // A server started later is found the next time the settings open.
                    self.dock.form.looked = false;
                }
                ok
            }
            "focus_done" => {
                self.dock.focus_chat = false;
                ok
            }
            "plugin_dir" => {
                let p = s(v, "path");
                if !p.is_empty() {
                    state::set_plugin_dir(PathBuf::from(p));
                }
                ok
            }
            "transcript" => json!({"ok": true, "text": self.dock.transcript_text()}),
            "refresh_agents" => {
                self.dock.checked = None;
                self.dock.refresh_agents();
                self.dock.form.looked = false;
                self.dock.form.look_local();
                ok
            }
            "prefs_apply" => {
                let d = &mut self.dock;
                if let Some(x) = v.get("show").and_then(Value::as_bool) {
                    d.open = x;
                }
                if let Some(x) = v.get("folded").and_then(Value::as_bool) {
                    d.thinking_folded = x;
                }
                if let Some(x) = v.get("perms").and_then(Value::as_str) {
                    d.perms = Perms::from_id(x);
                }
                if let Some(a) = v.get("always").and_then(Value::as_array) {
                    d.always = a.iter().filter_map(Value::as_str).map(str::to_owned).collect();
                }
                if let Some(x) = v.get("instructions").and_then(Value::as_str) {
                    d.agent_instructions = x.to_owned();
                }
                if let Some(x) = v.get("turn_limit").and_then(Value::as_u64) {
                    d.turn_limit = x as u32;
                }
                if let Some(x) = v.get("tshark_path").and_then(Value::as_str) {
                    let mut p = sh.prefs();
                    if p.tshark_path != x {
                        p.tshark_path = x.to_owned();
                        drop(p);
                        sh.relocate_tools();
                    }
                }
                if let Some(x) = v.get("language").and_then(Value::as_str) {
                    let mut p = sh.prefs();
                    p.language = if x == "it" || x == "en" { x.to_owned() } else { String::new() };
                    crate::lang::set(&p.language);
                }
                self.dock.save(&sh);
                ok
            }
            // The language Wireshark's window runs in: it decides while the preference is "system".
            "locale" => {
                crate::lang::set_host_locale(&s(v, "name"), &sh.prefs().language);
                json!({"ok": true, "lang": crate::lang::code()})
            }
            "form_preset" => {
                self.dock.form.use_preset(n(v, "index"));
                ok
            }
            "form_set" => {
                let f = &mut self.dock.form;
                if let Some(x) = v.get("name").and_then(Value::as_str) {
                    f.name = x.to_owned();
                }
                if let Some(x) = v.get("url").and_then(Value::as_str) {
                    f.url = x.to_owned();
                }
                if let Some(x) = v.get("protocol").and_then(Value::as_str) {
                    f.protocol = x.to_owned();
                }
                if let Some(x) = v.get("model").and_then(Value::as_str) {
                    f.model = x.to_owned();
                }
                if let Some(x) = v.get("key").and_then(Value::as_str) {
                    f.key = x.to_owned();
                }
                if let Some(x) = v.get("needs_key").and_then(Value::as_bool) {
                    f.needs_key = x;
                }
                if let Some(x) = v.get("open").and_then(Value::as_bool) {
                    f.open = x;
                    if !x {
                        f.key.clear();
                        f.note = None;
                    }
                }
                ok
            }
            "form_check" => {
                let agents = self.dock.api_agents.clone();
                let f = &mut self.dock.form;
                let agent = f.agent(&agents);
                let key = (!f.key.trim().is_empty()).then(|| f.key.clone());
                f.check(agent, key, None);
                ok
            }
            "form_add" => {
                let agents = self.dock.api_agents.clone();
                let agent = self.dock.form.agent(&agents);
                if agent.name.is_empty() || agent.url.is_empty() {
                    self.dock.form.note = Some((false, crate::t!("Servono un nome e l'indirizzo del servizio.", "A name and the address of the service are needed.").into()));
                    return json!({"ok": false});
                }
                if agent.model.is_empty() {
                    self.dock.form.note = Some((false, crate::t!("Scegli il modello: «Prova» li elenca.", "Choose the model: «Check» lists them.").into()));
                    return json!({"ok": false});
                }
                if agent.needs_key && !self.dock.form.key.trim().is_empty() {
                    if let Err(e) = keys::set(&agent.id, &self.dock.form.key) {
                        self.dock.form.note = Some((false, e));
                    }
                    self.dock.form.key.clear();
                }
                self.add_agent(agent)
            }
            "agent_add_found" => {
                let i = n(v, "preset").min(api::LOCAL_SERVERS.len() - 1);
                let (name, url) = api::LOCAL_SERVERS[i];
                let agents = self.dock.api_agents.clone();
                let model = self.dock.form.found.iter().find(|(k, _)| *k == i).and_then(|(_, m)| m.first()).map(|m| m.0.clone()).unwrap_or_default();
                let a = api::ApiAgent { id: api::new_id(name, &agents), name: name.to_owned(), protocol: "openai".into(), url: url.into(), model, needs_key: false };
                self.add_agent(a)
            }
            // A new address for an agent already there (the server moved, another port): the
            // conversation with the old one ends, and the new one is checked at once.
            "agent_url" => {
                let id = s(v, "id");
                let url = api::normalize_url(&s(v, "url"));
                if url.is_empty() {
                    self.dock.form.note = Some((false, crate::t!("Serve l'indirizzo del servizio.", "The address of the service is needed.").into()));
                    return json!({"ok": false});
                }
                let Some(a) = self.dock.api_agents.iter_mut().find(|a| a.id == id) else { return json!({"ok": false}) };
                a.url = url;
                let a = a.clone();
                if self.dock.choice().map(|c| c.id()).as_deref() == Some(format!("api:{id}").as_str()) {
                    self.dock.disconnect();
                }
                self.dock.save(&sh);
                self.dock.form.check(a, None, Some(id));
                ok
            }
            "agent_check" => {
                let id = s(v, "id");
                if let Some(a) = self.dock.api_agents.iter().find(|a| a.id == id).cloned() {
                    self.dock.form.check(a, None, Some(id));
                }
                ok
            }
            "agent_model" => {
                let id = s(v, "id");
                let model = s(v, "model");
                let current = self.dock.choice().map(|c| c.id());
                if current.as_deref() == Some(format!("api:{id}").as_str()) {
                    self.dock.set_model(&sh, &model);
                } else if let Some(x) = self.dock.api_agents.iter_mut().find(|x| x.id == id) {
                    x.model = model;
                    self.dock.save(&sh);
                }
                ok
            }
            "agent_key" => {
                let id = s(v, "id");
                let r = match keys::set(&id, &s(v, "key")) {
                    Ok(()) => {
                        self.dock.form.note = Some((true, crate::tf!("Chiave salvata nel {}.", "Key saved in the {}.", keys::place())));
                        json!({"ok": true})
                    }
                    Err(e) => {
                        self.dock.form.note = Some((false, e.clone()));
                        json!({"ok": false, "error": e})
                    }
                };
                self.dock.form.models_for = Some(id);
                let agents = self.dock.api_agents.clone();
                self.dock.form.refresh_keys(&agents);
                r
            }
            "agent_remove" => {
                let id = s(v, "id");
                let was = self.dock.choice().map(|c| c.id()).as_deref() == Some(format!("api:{id}").as_str());
                self.dock.api_agents.retain(|a| a.id != id);
                keys::delete(&id);
                if was {
                    self.dock.disconnect();
                    self.dock.agent.clear();
                }
                self.dock.form.keys.remove(&id);
                self.dock.save(&sh);
                ok
            }
            "agent_use" => {
                self.dock.set_agent(&sh, &s(v, "id"));
                ok
            }
            "ws_changed" => {
                // Wireshark tells us something changed (a file opened, a capture started): the
                // next tick looks.
                ok
            }
            "toast" => {
                self.toasts.push(s(v, "text"));
                ok
            }
            "tools_version" => json!({"ok": true, "text": self.sh.tools().map(|t| t.version).unwrap_or_else(|e| e)}),
            "reveal_log" => {
                let p = api::log_path();
                if p.is_file() {
                    crate::reveal(&p);
                } else {
                    self.toasts.push(crate::t!("Il registro dell'agente è ancora vuoto.", "The agent's log is still empty.").into());
                }
                ok
            }
            "reveal_support" => {
                crate::reveal(&state::support_dir());
                ok
            }
            "save_file" => match sh.save(std::path::Path::new(&s(v, "path")), b(v, "only_displayed")) {
                Ok(k) => {
                    self.toasts.push(crate::tf!("Salvati {k} pacchetti in {}", "Saved {k} packets to {}", s(v, "path")));
                    json!({"ok": true, "count": k})
                }
                Err(e) => {
                    self.toasts.push(e.clone());
                    json!({"ok": false, "error": e})
                }
            },
            "open_path" => match sh.open(std::path::Path::new(&s(v, "path"))) {
                Ok(k) => json!({"ok": true, "count": k}),
                Err(e) => {
                    self.toasts.push(e.clone());
                    json!({"ok": false, "error": e})
                }
            },
            other => json!({"ok": false, "error": format!("comando sconosciuto: {other}")}),
        }
    }

    fn add_agent(&mut self, a: api::ApiAgent) -> Value {
        let id = format!("api:{}", a.id);
        let first = self.dock.api_agents.is_empty();
        self.dock.form.note = Some((true, crate::tf!("Aggiunto «{}».", "Added «{}».", a.name)));
        self.dock.form.models_for = None;
        self.dock.form.open = false;
        self.dock.api_agents.push(a);
        let agents = self.dock.api_agents.clone();
        self.dock.form.refresh_keys(&agents);
        if first || self.dock.choice().is_none() {
            self.dock.set_agent(&self.sh.clone(), &id);
        }
        self.dock.save(&self.sh.clone());
        json!({"ok": true})
    }
}

/// A tshark row for the plugin's own use (kept for symmetry with the helper's list).
#[allow(dead_code)]
fn row_json(r: &tshark::Row) -> Value {
    json!({"n": r.n, "t": r.t, "src": r.src, "dst": r.dst, "proto": r.proto, "len": r.len, "info": r.info})
}
