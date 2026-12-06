// SPDX-License-Identifier: GPL-2.0-or-later
//! The stand-alone preview window of the helper program: the work area (what Wireshark handed
//! over, the packet list the agent reads), the agent's panel on the right and the command line
//! at the bottom — the same panel the Wireshark plugin shows inside Wireshark's window.
//!
//! `wire-orchestrator-agent [file.pcapng]` opens the window (one at a time: a second start brings
//! the first forward and opens its file there).
//! `wire-orchestrator-agent --context <file.json>` takes a capture the Lua bridge exported.
//! `wire-orchestrator-agent mcp` is the agent's tool server (MCP over standard input and output)
//! for an installed agent: it works in the open window (or the plugin) through its port.
//! `wire-orchestrator-agent prova-agente …` sends one message to the agent from the terminal.
//! `wire-orchestrator-agent --screenshot <file.png> [--screen welcome|packets|agent|agent-work|agent-settings] [file]`
//! draws the window without taking focus, saves a picture and quits.

use crate::dock::Dock;
use crate::state::{self, Shared, UiRequest};
use crate::{bridge, capture, chat, check, line, prefs, style, tshark, widgets, work};
use egui::{Align2, Color32, CornerRadius, Key, Modifiers, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Instant;

fn usage() -> String {
    crate::tf!(
        "{} {}\n\nUso:\n  wire-orchestrator-agent [file.pcapng]\n  wire-orchestrator-agent --context <contesto.json>      (quello che il ponte Lua di Wireshark esporta)\n  wire-orchestrator-agent mcp                             (server MCP su stdin/stdout: strumenti, skill e comandi per qualunque agente)\n  wire-orchestrator-agent installa <claude|codex|gemini|opencode|cursor> [--rimuovi]   (skill e collegamento MCP dentro quell'agente)\n  wire-orchestrator-agent collega [claude|codex|gemini|opencode|cursor|vscode]   (come collegare un agente a Wireshark)\n  wire-orchestrator-agent prova-agente [--agente api:<id>|acp:claude|codex|opencode|gemini] [--url URL --modello M [--protocollo openai|anthropic]] [--file cattura] [--permessi ask|wire|all] [messaggio]\n  wire-orchestrator-agent --screenshot <file.png> [--screen welcome|packets|agent|agent-work|agent-settings] [file]\n  wire-orchestrator-agent --version",
        "{} {}\n\nUsage:\n  wire-orchestrator-agent [file.pcapng]\n  wire-orchestrator-agent --context <context.json>       (what Wireshark's Lua bridge exports)\n  wire-orchestrator-agent mcp                             (MCP server on stdin/stdout: tools, skills and commands for any agent)\n  wire-orchestrator-agent install <claude|codex|gemini|opencode|cursor> [--remove]   (skills and MCP connection inside that agent)\n  wire-orchestrator-agent connect [claude|codex|gemini|opencode|cursor|vscode]   (how to connect an agent to Wireshark)\n  wire-orchestrator-agent check-agent [--agent api:<id>|acp:claude|codex|opencode|gemini] [--url URL --model M [--protocol openai|anthropic]] [--file capture] [--perms ask|wire|all] [message]\n  wire-orchestrator-agent --screenshot <file.png> [--screen welcome|packets|agent|agent-work|agent-settings] [file]\n  wire-orchestrator-agent --version\n\nThe Italian names (installa, collega, prova-agente, --rimuovi) work too.",
        state::NAME,
        state::VERSION
    )
}

pub fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    crate::lang::set(&state::Prefs::load().language);
    match args.first().map(String::as_str) {
        Some("mcp") => std::process::exit(bridge::mcp_main()),
        Some("prova-agente") | Some("check-agent") => std::process::exit(check::check_main(&args[1..])),
        Some("collega") | Some("connect") => std::process::exit(crate::connect::connect_main(&args[1..])),
        Some("installa") | Some("install") => std::process::exit(crate::connect::install_main(&args[1..])),
        Some("--version") | Some("-V") => {
            println!("{} {}", state::NAME, state::VERSION);
            return Ok(());
        }
        Some("--help") | Some("-h") => {
            println!("{}", usage());
            return Ok(());
        }
        _ => {}
    }
    let mut screenshot = None;
    let mut screen = String::new();
    let mut file: Option<PathBuf> = None;
    let mut context: Option<PathBuf> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--screenshot" => screenshot = it.next().map(PathBuf::from),
            "--screen" => screen = it.next().cloned().unwrap_or_default(),
            "--context" => context = it.next().map(PathBuf::from),
            s if s.starts_with("-psn_") => {}
            s if s.starts_with("--") => {
                eprintln!("{}", crate::tf!("Opzione sconosciuta: {s}\n\n{}", "Unknown option: {s}\n\n{}", usage()));
                std::process::exit(2);
            }
            s => file = Some(PathBuf::from(s)),
        }
    }
    let quiet = screenshot.is_some();
    if screen.is_empty() {
        screen = if quiet { "agent".into() } else { "welcome".into() };
    }
    let sh = Shared::new(quiet);
    let file = file.map(|f| std::fs::canonicalize(&f).unwrap_or(f));
    if !quiet && !bridge::serve(sh.clone(), file.as_deref(), context.as_deref()) {
        return Ok(());
    }
    if let Some(f) = &file {
        if let Err(e) = sh.open(f) {
            eprintln!("{}", crate::tf!("Non riesco ad aprire {}: {e}", "Cannot open {}: {e}", f.display()));
        }
    }
    if let Some(c) = &context {
        sh.request(UiRequest::Context(c.clone()));
    }
    if quiet && screen != "welcome" {
        let mut st = sh.st();
        if !st.rows.is_empty() {
            let pick = if st.rows.len() > 4 { st.rows[3].n } else { st.rows[0].n };
            st.selected = Some(pick);
        }
    }
    let title = file.as_ref().and_then(|f| f.file_name()).map(|n| format!("{} — {}", n.to_string_lossy(), state::NAME)).unwrap_or_else(|| state::NAME.to_owned());
    let mut viewport = egui::ViewportBuilder::default().with_title(title).with_inner_size([1052.0, 637.0]).with_min_inner_size([720.0, 440.0]).with_resizable(true);
    if quiet {
        viewport = viewport.with_active(false).with_window_level(if cfg!(windows) { egui::WindowLevel::AlwaysOnBottom } else { egui::WindowLevel::AlwaysOnTop });
    }
    let mut native = eframe::NativeOptions { viewport, centered: true, persist_window: !quiet, ..Default::default() };
    #[cfg(target_os = "macos")]
    if quiet {
        native.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = &mut native;
    let sh2 = sh.clone();
    let result = eframe::run_native(state::NAME, native, Box::new(move |cc| Ok(Box::new(App::new(cc, sh2, screenshot, screen)))));
    sh.stop_capture();
    if !quiet {
        bridge::stop_serving();
    }
    result
}

/// What `--screenshot` is doing.
struct Shot {
    path: PathBuf,
    frames: u32,
    asked: bool,
}

pub struct App {
    pub sh: Arc<Shared>,
    pub dock: Dock,
    pub quiet: bool,
    shot: Option<Shot>,
    pub capture_filter: String,
    pub iface_pick: String,
    pub ifaces: Vec<tshark::Iface>,
    pub ifaces_loaded: bool,
    ifaces_rx: Option<Receiver<Vec<tshark::Iface>>>,
    pub tip: usize,
    toasts: Vec<(String, Instant)>,
    file_pick: Option<Receiver<Option<PathBuf>>>,
    save_pick: Option<Receiver<Option<PathBuf>>>,
    filter_text: String,
    filter_error: String,
    filter_seen: String,
    quit: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, sh: Arc<Shared>, screenshot: Option<PathBuf>, screen: String) -> App {
        style::install_fonts(&cc.egui_ctx);
        style::apply(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();
        sh.set_wake(Arc::new(move || ctx.request_repaint()));
        let quiet = screenshot.is_some();
        let prefs = sh.prefs().clone();
        if !quiet {
            cc.egui_ctx.set_zoom_factor(prefs.zoom.clamp(0.6, 2.0));
        }
        let mut dock = Dock::new();
        let agent_screen = screen == "agent" || screen == "agent-settings" || screen == "agent-work";
        dock.open = if quiet { agent_screen } else { prefs.agent_open };
        dock.width = prefs.agent_width;
        dock.load(&prefs);
        if quiet && screen == "agent-work" {
            dock.demo_working();
        } else if quiet && agent_screen {
            dock.demo();
            dock.settings_open = screen == "agent-settings";
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let sh_i = sh.clone();
        std::thread::spawn(move || {
            let list = sh_i.tools().map(|t| t.interfaces()).unwrap_or_default();
            let _ = tx.send(list);
            sh_i.wake();
        });
        App {
            sh,
            dock,
            quiet,
            shot: screenshot.map(|path| Shot { path, frames: 0, asked: false }),
            capture_filter: if quiet { String::new() } else { prefs.capture_filter.clone() },
            iface_pick: if quiet { String::new() } else { prefs.iface.clone() },
            ifaces: Vec::new(),
            ifaces_loaded: false,
            ifaces_rx: Some(rx),
            tip: 1,
            toasts: Vec::new(),
            file_pick: None,
            save_pick: None,
            filter_text: String::new(),
            filter_error: String::new(),
            filter_seen: String::new(),
            quit: false,
        }
    }

    pub fn toast(&mut self, text: &str) {
        self.toasts.push((text.to_owned(), Instant::now()));
    }

    pub fn has_packets(&self) -> bool {
        !self.sh.st().rows.is_empty()
    }

    /// Open a capture file (in the window's thread: a few seconds on a very large file).
    pub fn open_path(&mut self, p: PathBuf) -> Result<usize, String> {
        let r = self.sh.open(&p);
        if r.is_ok() {
            self.sh.st().wireshark = None;
        }
        r
    }

    pub fn open_dialog(&mut self) {
        if self.file_pick.is_none() {
            self.file_pick = Some(pick_file(crate::t!("Apri un file di cattura", "Open a capture file")));
        }
    }

    pub fn save_dialog(&mut self) {
        if self.save_pick.is_none() {
            let name = self.sh.st().file.as_ref().and_then(|f| f.file_stem()).map(|s| format!("{}-agente.pcapng", s.to_string_lossy())).unwrap_or_else(|| "cattura.pcapng".into());
            self.save_pick = Some(pick_save(&name));
        }
    }

    /// Start a capture on an interface (name or readable name), or the chosen/first one.
    pub fn start_capture(&mut self, iface: Option<String>) -> Result<String, String> {
        let tools = self.sh.tools()?;
        let list = tools.interfaces();
        let wanted = iface.or_else(|| (!self.iface_pick.is_empty()).then(|| self.iface_pick.clone()));
        let name = match wanted {
            Some(i) => list.iter().find(|x| x.name == i || x.friendly.eq_ignore_ascii_case(&i) || x.label() == i).map(|x| x.name.clone()).unwrap_or(i),
            None => list.iter().find(|x| !x.name.starts_with("utun") && !x.name.starts_with("lo") && !x.name.starts_with("awdl") && !x.name.starts_with("llw") && !x.name.starts_with("anpi")).or(list.first()).map(|x| x.name.clone()).ok_or(crate::t!("Non trovo interfacce di rete.", "No network interfaces found."))?,
        };
        let opts = capture::Options { iface: name.clone(), filter: self.capture_filter.clone(), promisc: self.sh.prefs().promisc, max_packets: None, duration: None };
        self.sh.start_capture(opts)?;
        self.sh.st().wireshark = None;
        Ok(name)
    }

    pub fn start_capture_from_welcome(&mut self) {
        match self.start_capture(None) {
            Ok(i) => self.toast(&crate::tf!("Cattura avviata su {i}", "Capture started on {i}")),
            Err(e) => self.toast(&e),
        }
    }

    pub fn apply_filter_text(&mut self, text: &str) -> Result<usize, String> {
        self.filter_text = text.trim().to_owned();
        let r = self.sh.apply_filter(text);
        self.filter_error = r.as_ref().err().cloned().unwrap_or_default();
        self.filter_seen = self.filter_text.clone();
        r
    }

    /// Select packet `n` when the filter shows it.
    pub fn goto_number(&mut self, n: u32) -> bool {
        if !self.sh.st().displayed.contains(&n) {
            return false;
        }
        self.sh.select(n)
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let sh = self.sh.clone();
        self.dock.poll(&sh);
        if let Some(rx) = &self.ifaces_rx {
            if let Ok(list) = rx.try_recv() {
                self.ifaces = list;
                self.ifaces_loaded = true;
                self.ifaces_rx = None;
            }
        }
        for r in sh.take_requests() {
            match r {
                UiRequest::Raise => ctx.send_viewport_cmd(egui::ViewportCommand::Focus),
                UiRequest::Context(p) => match sh.load_context(&p) {
                    Ok(s) => {
                        self.toast(&s);
                        self.dock.open = true;
                        self.dock.minimized = false;
                        self.dock.focus_chat = true;
                    }
                    Err(e) => self.toast(&e),
                },
                UiRequest::Open(p) => match self.open_path(p) {
                    Ok(n) => self.toast(&crate::tf!("Aperto: {n} pacchetti", "Opened: {n} packets")),
                    Err(e) => self.toast(&e),
                },
                UiRequest::Follow { tcp, stream } => self.toast(&crate::tf!("L'agente segue il flusso {} {stream}", "The agent follows the {} stream {stream}", if tcp { "TCP" } else { "UDP" })),
                UiRequest::Stats(what) => self.toast(&crate::tf!("L'agente guarda: {}", "The agent looks at: {}", match what {
                    "conversations" => crate::t!("conversazioni", "conversations"),
                    "endpoints" => "endpoint",
                    "hierarchy" => crate::t!("gerarchia dei protocolli", "protocol hierarchy"),
                    "expert" => crate::t!("avvisi esperti", "expert notes"),
                    "names" => crate::t!("nomi risolti", "resolved names"),
                    "io" => crate::t!("traffico nel tempo", "traffic over time"),
                    other => other,
                })),
            }
        }
        if let Some(rx) = &self.file_pick {
            if let Ok(got) = rx.try_recv() {
                self.file_pick = None;
                if let Some(p) = got {
                    match self.open_path(p) {
                        Ok(n) => self.toast(&crate::tf!("Aperto: {n} pacchetti", "Opened: {n} packets")),
                        Err(e) => self.toast(&e),
                    }
                }
            }
        }
        if let Some(rx) = &self.save_pick {
            if let Ok(got) = rx.try_recv() {
                self.save_pick = None;
                if let Some(p) = got {
                    match sh.save(&p, false) {
                        Ok(n) => self.toast(&crate::tf!("Salvati {n} pacchetti in {}", "Saved {n} packets to {}", p.display())),
                        Err(e) => self.toast(&e),
                    }
                }
            }
        }
        let current = sh.st().filter.clone().unwrap_or_default();
        if current != self.filter_seen {
            self.filter_text = current.clone();
            self.filter_seen = current;
            self.filter_error.clear();
        }
        self.toasts.retain(|(_, t)| t.elapsed().as_secs_f32() < 4.0);
        if !self.toasts.is_empty() || sh.capture_running() || self.dock.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(400));
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        let cmd = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        if cmd(Key::J) {
            self.dock.open = !self.dock.open;
            let mut p = self.sh.prefs();
            p.agent_open = self.dock.open;
            p.save();
        }
        if cmd(Key::O) {
            self.open_dialog();
        }
        if cmd(Key::S) && self.has_packets() {
            self.save_dialog();
        }
        if cmd(Key::E) {
            if self.sh.capture_running() {
                self.sh.stop_capture();
                self.toast(crate::t!("Cattura fermata", "Capture stopped"));
            } else {
                self.start_capture_from_welcome();
            }
        }
        if cmd(Key::Slash) {
            ctx.memory_mut(|m| m.request_focus(egui::Id::new("filter-bar")));
        }
        if cmd(Key::M) {
            if let Some(n) = self.sh.st().selected {
                let on = !self.sh.st().is_marked(n);
                self.sh.mark(&[n], None, on);
            }
        }
        if cmd(Key::Comma) {
            self.dock.settings_open = true;
        }
        if cmd(Key::W) {
            self.sh.close();
            self.toast(crate::t!("Chiuso", "Closed"));
        }
        if cmd(Key::Q) {
            self.quit = true;
        }
    }

    fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        self.keys(&ctx);
        egui::Panel::top("toolbar").exact_size(style::TOOLBAR_H).frame(egui::Frame::new().fill(style::CHROME).inner_margin(egui::Margin { left: 8, right: 8, top: 4, bottom: 4 })).show(ui, |ui| self.toolbar(ui));
        egui::Panel::top("filterbar").exact_size(28.0).frame(egui::Frame::new().fill(style::CHROME).inner_margin(egui::Margin { left: 2, right: 4, top: 1, bottom: 5 })).show(ui, |ui| self.filter_bar(ui));
        egui::Panel::bottom("status").exact_size(style::STATUS_H).frame(egui::Frame::new().fill(style::STATUS).inner_margin(egui::Margin { left: 10, right: 12, top: 0, bottom: 0 })).show(ui, |ui| self.status_bar(ui));
        if self.dock.open {
            let width = self.dock.width;
            let resp = egui::Panel::right("agent-dock").default_size(width).size_range(260.0..=560.0).resizable(true).frame(egui::Frame::new().fill(style::BACK).inner_margin(egui::Margin::ZERO)).show(ui, |ui| chat::show(self, ui));
            let nw = resp.response.rect.width();
            if (nw - self.dock.width).abs() > 1.0 && !self.quiet {
                self.dock.width = nw;
                let mut p = self.sh.prefs();
                p.agent_width = nw;
                p.save();
            }
        }
        egui::Panel::bottom("command-line").exact_size(style::COMMAND_H).frame(egui::Frame::new().inner_margin(egui::Margin::ZERO)).show(ui, |ui| line::command_line(self, ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(style::PANE)).show(ui, |ui| {
            if self.has_packets() {
                work::packets(self, ui);
            } else {
                work::welcome(self, ui);
            }
        });
        prefs::settings_window(self, &ctx);
        self.draw_toasts(&ctx);
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (logo, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            ui.painter().circle_filled(logo.center(), 11.0, Color32::from_rgb(0x1f, 0x6f, 0xd6));
            widgets::sparkle(ui.painter(), logo.shrink(5.0), Color32::WHITE);
            ui.label(RichText::new("Wire Orchestrator Agent").font(style::prop(13.0)).color(style::TEXT_MAIN));
            let sep = |ui: &mut Ui| {
                let (r, _) = ui.allocate_exact_size(vec2(1.0, 22.0), Sense::hover());
                ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44)));
            };
            sep(ui);
            let capturing = self.sh.capture_running();
            let has = self.has_packets();
            if tool_button(ui, crate::t!("Apri…", "Open…"), true, crate::t!("Apri un file di cattura (⌘O)", "Open a capture file (⌘O)")).clicked() {
                self.open_dialog();
            }
            if tool_button(ui, if capturing { crate::t!("Ferma", "Stop") } else { crate::t!("Cattura", "Capture") }, true, crate::t!("Avvia o ferma la cattura dal vivo (⌘E)", "Start or stop the live capture (⌘E)")).clicked() {
                if capturing {
                    self.sh.stop_capture();
                    self.toast(crate::t!("Cattura fermata", "Capture stopped"));
                } else {
                    self.start_capture_from_welcome();
                }
            }
            if tool_button(ui, crate::t!("Salva…", "Save…"), has, crate::t!("Salva i pacchetti con i segni dell'agente (⌘S)", "Save the packets with the agent's marks (⌘S)")).clicked() {
                self.save_dialog();
            }
            if tool_button(ui, crate::t!("Chiudi", "Close"), has, crate::t!("Chiudi la cattura (⌘W)", "Close the capture (⌘W)")).clicked() {
                self.sh.close();
            }
            sep(ui);
            if tool_button(ui, crate::t!("Preferenze…", "Preferences…"), true, crate::t!("Agenti, permessi, Wireshark (⌘,)", "Agents, permissions, Wireshark (⌘,)")).clicked() {
                self.dock.settings_open = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if self.dock.busy() { crate::t!("Orchestrator al lavoro", "Orchestrator at work") } else { "Wire Orchestrator" };
                let open = self.dock.open;
                let resp = agent_toggle(ui, label, open, self.dock.busy());
                if resp.clicked() {
                    self.dock.open = !self.dock.open;
                    let mut p = self.sh.prefs();
                    p.agent_open = self.dock.open;
                    p.save();
                }
                resp.on_hover_text(crate::t!("Mostra o nascondi il pannello dell'agente (⌘J). Per chiedere qualcosa usa la riga di comando in basso.", "Show or hide the agent's panel (⌘J). To ask something use the command line at the bottom."));
            });
        });
    }

    fn filter_bar(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let (bm, _) = ui.allocate_exact_size(vec2(16.0, 20.0), Sense::hover());
            ui.painter().rect_filled(Rect::from_center_size(bm.center(), vec2(10.0, 14.0)), 1.0, style::LINK);
            let apply_w = 70.0;
            let field_w = (full.width() - 16.0 - apply_w - 24.0).max(100.0);
            let (fr, _) = ui.allocate_exact_size(vec2(field_w, 22.0), Sense::hover());
            let valid = self.filter_error.is_empty();
            let fill = if self.filter_text.trim().is_empty() { style::FIELD_BG } else if valid { Color32::from_rgb(0x1d, 0x45, 0x26) } else { Color32::from_rgb(0x5a, 0x1e, 0x1e) };
            ui.painter().rect_filled(fr, 3.0, fill);
            ui.painter().rect_stroke(fr, 3.0, Stroke::new(1.0, Color32::from_rgb(0x48, 0x48, 0x48)), egui::StrokeKind::Inside);
            let inner = Rect::from_min_max(pos2(fr.left() + 6.0, fr.top()), pos2(fr.right() - 6.0, fr.bottom()));
            let mut fui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)));
            let te = egui::TextEdit::singleline(&mut self.filter_text).id(egui::Id::new("filter-bar")).frame(egui::Frame::NONE).desired_width(inner.width()).font(style::prop(13.0)).text_color(style::TEXT_MAIN).hint_text(RichText::new(crate::t!("Applica un filtro di visualizzazione … <⌘/>", "Apply a display filter … <⌘/>")).color(Color32::from_rgb(0x7a, 0x7a, 0x7a)));
            let resp = fui.add(te);
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let (ab, ar) = ui.allocate_exact_size(vec2(apply_w, 22.0), Sense::click());
            ui.painter().rect_filled(ab, 3.0, style::LINK);
            ui.painter().text(ab.center(), Align2::CENTER_CENTER, crate::t!("Applica", "Apply"), style::prop(12.5), Color32::WHITE);
            if enter || ar.clicked() {
                let t = self.filter_text.clone();
                match self.apply_filter_text(&t) {
                    Ok(n) => {
                        let total = self.sh.st().rows.len();
                        self.toast(&if t.trim().is_empty() { crate::t!("Filtro tolto", "Filter removed").to_owned() } else { crate::tf!("{n} pacchetti mostrati su {total}", "{n} packets shown out of {total}") });
                    }
                    Err(e) => self.toast(&e),
                }
            }
            if !self.filter_error.is_empty() {
                ar.on_hover_text(&self.filter_error);
            }
        });
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        let sh = self.sh.clone();
        let (n, shown, src, capturing, marked, dirty) = {
            let st = sh.st();
            (st.rows.len(), st.displayed.len(), st.source.clone(), st.capturing, st.marked().len(), st.dirty)
        };
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (dot, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            ui.painter().rect_filled(dot, 2.0, if capturing { style::GREEN } else { Color32::from_rgb(0x70, 0x70, 0x70) });
            let left = if n == 0 {
                crate::t!("Pronto per caricare o catturare", "Ready to load or capture").to_owned()
            } else if capturing {
                crate::tf!("Cattura in corso: {src}", "Capture running: {src}")
            } else {
                format!("{src}{}", if dirty { crate::t!(" (segni non salvati)", " (unsaved marks)") } else { "" })
            };
            ui.label(RichText::new(left).font(style::prop(12.5)).color(style::TEXT_DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("Profilo: {}", match self.dock.choice() {
                    Some(c) => c.title(),
                    None => crate::t!("nessun agente", "no agent").into(),
                })).font(style::prop(12.5)).color(style::TEXT_DIM));
                let (dot, _) = ui.allocate_exact_size(vec2(6.0, 6.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.0, Color32::from_rgb(0x70, 0x70, 0x70));
                ui.add_space(30.0);
                let mid = if n == 0 { crate::t!("Nessun pacchetto", "No packets").to_owned() } else { crate::tf!("Pacchetti: {n} · Mostrati: {shown} ({:.1}%) · Segnati: {marked}", "Packets: {n} · Shown: {shown} ({:.1}%) · Marked: {marked}", shown as f32 * 100.0 / n.max(1) as f32) };
                ui.label(RichText::new(mid).font(style::prop(12.5)).color(style::TEXT_DIM));
                let (dot, _) = ui.allocate_exact_size(vec2(6.0, 6.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.0, Color32::from_rgb(0x70, 0x70, 0x70));
            });
        });
    }

    fn draw_toasts(&mut self, ctx: &egui::Context) {
        if self.toasts.is_empty() {
            return;
        }
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::new("toasts")).fixed_pos(pos2(screen.left() + 16.0, screen.bottom() - 80.0)).order(egui::Order::Tooltip).show(ctx, |ui| {
            for (t, _) in self.toasts.iter().rev().take(3) {
                egui::Frame::new().fill(Color32::from_rgb(0x2c, 0x2c, 0x2c)).stroke(Stroke::new(1.0, Color32::from_rgb(0x55, 0x55, 0x55))).corner_radius(6).inner_margin(egui::Margin::symmetric(12, 7)).show(ui, |ui| {
                    ui.label(RichText::new(t).font(style::prop(12.5)).color(style::TEXT_MAIN));
                });
            }
        });
    }

    /// `--screenshot`: draw about 120 frames, ask for the picture, save it and quit.
    fn screenshot_step(&mut self, ctx: &egui::Context) {
        let Some(shot) = self.shot.as_mut() else { return };
        shot.frames += 1;
        ctx.request_repaint();
        if let Some(image) = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        }) {
            let w = image.width() as u32;
            let h = image.height() as u32;
            let ok = image::RgbaImage::from_raw(w, h, image.as_raw().to_vec()).map(|img| img.save(&shot.path).is_ok()).unwrap_or(false);
            if ok {
                println!("{}", shot.path.display());
            } else {
                eprintln!("{}", crate::tf!("Non riesco a salvare {}", "Cannot save {}", shot.path.display()));
            }
            self.quit = true;
            return;
        }
        if shot.frames == 120 && !shot.asked {
            shot.asked = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        if shot.frames > 400 {
            eprintln!("{}", crate::tf!("Nessuna immagine ricevuta dalla finestra.", "No image received from the window."));
            self.quit = true;
        }
    }
}

impl crate::commands::LineHost for App {
    fn open_dialog(&mut self) {
        App::open_dialog(self);
    }
    fn save_dialog(&mut self) {
        App::save_dialog(self);
    }
    fn open_path(&mut self, path: PathBuf) -> Result<usize, String> {
        App::open_path(self, path)
    }
    fn start_capture(&mut self, iface: Option<String>) -> Result<String, String> {
        App::start_capture(self, iface)
    }
    fn apply_filter(&mut self, text: &str) -> Result<usize, String> {
        self.apply_filter_text(text)
    }
    fn goto_number(&mut self, n: u32) -> bool {
        App::goto_number(self, n)
    }
}

fn tool_button(ui: &mut Ui, label: &str, enabled: bool, tip: &str) -> egui::Response {
    let g = ui.painter().layout_no_wrap(label.to_owned(), style::prop(12.5), style::TEXT_MAIN);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 18.0, 26.0), if enabled { Sense::click() } else { Sense::hover() });
    let bg = if !enabled {
        Color32::from_rgb(0x30, 0x30, 0x30)
    } else if resp.hovered() {
        Color32::from_rgb(0x55, 0x55, 0x55)
    } else {
        Color32::from_rgb(0x3e, 0x3e, 0x3e)
    };
    ui.painter().rect_filled(r, 4.0, bg);
    ui.painter().galley(pos2(r.left() + 9.0, r.center().y - g.size().y / 2.0), g, if enabled { style::TEXT_MAIN } else { style::TEXT_FAINT });
    if enabled {
        widgets::hand(ui, &resp);
    }
    resp.on_hover_text(tip)
}

/// The agent pill at the far right of the toolbar.
fn agent_toggle(ui: &mut Ui, label: &str, open: bool, busy: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), style::prop(12.5), Color32::WHITE);
    let w = galley.size().x + 36.0;
    let (r, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
    let bg = if open {
        style::AGENT_ON
    } else if resp.hovered() {
        style::AGENT_HOVER
    } else {
        style::AGENT_OFF
    };
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(13), bg);
    p.rect_stroke(r, CornerRadius::same(13), Stroke::new(1.0, style::AGENT_LINE), egui::StrokeKind::Inside);
    widgets::sparkle(p, Rect::from_center_size(pos2(r.left() + 15.0, r.center().y), vec2(15.0, 15.0)), Color32::WHITE);
    p.galley(pos2(r.left() + 27.0, r.center().y - galley.size().y / 2.0), galley, Color32::WHITE);
    if busy {
        let t = ui.input(|i| i.time) as f32;
        let a = (t * 3.0).sin() * 0.5 + 0.5;
        p.circle_filled(pos2(r.right() - 4.0, r.top() + 4.0), 3.5, Color32::from_rgba_unmultiplied(0xb5, 0xff, 0x8a, (120.0 + a * 135.0) as u8));
    }
    widgets::hand(ui, &resp);
    resp
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
        let ctx = ui.ctx().clone();
        self.screenshot_step(&ctx);
        if self.quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.09, 0.09, 0.09, 1.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.sh.stop_capture();
        self.dock.stop();
    }
}

// ---- the system's dialogs and file manager ----

fn dialog(script: Vec<String>) -> Receiver<Option<PathBuf>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let out = if script.is_empty() { None } else { std::process::Command::new(&script[0]).args(&script[1..]).output().ok() };
        let path = out.filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).filter(|s| !s.is_empty()).map(PathBuf::from);
        let _ = tx.send(path);
    });
    rx
}

/// Ask the system for a file to open (in the background; the answer comes on the channel).
pub fn pick_file(prompt: &str) -> Receiver<Option<PathBuf>> {
    let script = if cfg!(target_os = "macos") {
        vec!["osascript".to_owned(), "-e".to_owned(), format!("POSIX path of (choose file with prompt \"{}\")", prompt.replace('"', "'"))]
    } else if cfg!(windows) {
        vec!["powershell".to_owned(), "-NoProfile".to_owned(), "-Command".to_owned(), format!("Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = '{}'; if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}", prompt.replace('\'', ""))]
    } else if Path::new("/usr/bin/zenity").exists() {
        vec!["zenity".to_owned(), "--file-selection".to_owned(), format!("--title={prompt}")]
    } else {
        vec!["kdialog".to_owned(), "--getopenfilename".to_owned()]
    };
    dialog(script)
}

/// Ask where to save a capture file.
pub fn pick_save(suggested: &str) -> Receiver<Option<PathBuf>> {
    let s = suggested.replace('"', "'");
    let script = if cfg!(target_os = "macos") {
        vec!["osascript".to_owned(), "-e".to_owned(), format!("POSIX path of (choose file name with prompt \"{}\" default name \"{s}\")", crate::t!("Salva i pacchetti come", "Save the packets as"))]
    } else if cfg!(windows) {
        vec!["powershell".to_owned(), "-NoProfile".to_owned(), "-Command".to_owned(), format!("Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.SaveFileDialog; $d.FileName = '{}'; if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}", s.replace('\'', ""))]
    } else if Path::new("/usr/bin/zenity").exists() {
        vec!["zenity".to_owned(), "--file-selection".to_owned(), "--save".to_owned(), format!("--filename={s}")]
    } else {
        vec!["kdialog".to_owned(), "--getsavefilename".to_owned(), s]
    };
    dialog(script)
}

/// Show a folder in the system's file manager.
pub fn reveal(path: &Path) {
    let _ = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(path).spawn()
    } else if cfg!(windows) {
        std::process::Command::new("explorer").arg(path).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(path).spawn()
    };
}
