// SPDX-License-Identifier: GPL-2.0-or-later
//! `wire-orchestrator-agent prova-agente [--agente …] [--file cattura] [--permessi ask|wire|all]
//! messaggio`: one message to the agent, printed as it goes, with the tools working on a
//! window of their own that nobody sees (a private port file), so the person's window is never
//! touched. Tools outside the permissions are refused. For checking that the agent works here.

use crate::acp;
use crate::api;
use crate::dock::{self, Engine, INSTRUCTIONS, Perms};
use crate::engine::{Event, auto_option, clip};
use crate::state::{self, Shared};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

pub fn check_main(args: &[String]) -> i32 {
    use std::io::Write;
    let mut agent = String::new();
    let mut file: Option<PathBuf> = None;
    let mut perms = Perms::Wire;
    let (mut url, mut model, mut protocol) = (String::new(), String::new(), String::new());
    let mut words = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--agente" | "--agent" => agent = it.next().cloned().unwrap_or_default(),
            "--file" => file = it.next().map(PathBuf::from),
            "--permessi" | "--perms" => perms = Perms::from_id(it.next().map(String::as_str).unwrap_or("wire")),
            "--url" => url = it.next().cloned().unwrap_or_default(),
            "--modello" | "--model" => model = it.next().cloned().unwrap_or_default(),
            "--protocollo" | "--protocol" => protocol = it.next().cloned().unwrap_or_default(),
            "-h" | "--help" => {
                println!("{}", crate::tf!("Uso: wire-orchestrator-agent prova-agente [--agente api:<id>|acp:claude|codex|opencode|gemini] [--url URL --modello M [--protocollo openai|anthropic]] [--file cattura] [--permessi ask|wire|all] [messaggio]", "Usage: wire-orchestrator-agent check-agent [--agent api:<id>|acp:claude|codex|opencode|gemini] [--url URL --model M [--protocol openai|anthropic]] [--file capture] [--perms ask|wire|all] [message]"));
                return 0;
            }
            // An unknown option is a typing mistake, never a message for the agent.
            w if w.starts_with("--") => {
                eprintln!("{}", crate::tf!("Opzione sconosciuta: {w}. Con --help vedi quelle che esistono.", "Unknown option: {w}. --help shows the ones that exist."));
                return 2;
            }
            w => words.push(w.to_owned()),
        }
    }
    let message = if words.is_empty() { crate::t!("Guarda lo stato della finestra e dimmi in due frasi cosa è aperto.", "Look at the status of the window and tell me in two sentences what is open.").to_owned() } else { words.join(" ") };
    let in_app = if !url.is_empty() {
        Some(api::ApiAgent { id: "prova".into(), name: crate::t!("Prova", "Check").into(), protocol: if protocol.is_empty() { "openai".into() } else { protocol }, url, model, needs_key: false })
    } else if let Some(id) = agent.strip_prefix("api:") {
        match state::Prefs::load().api_agents.into_iter().find(|a| a.id == id) {
            Some(a) => Some(a),
            None => {
                eprintln!("{}", crate::tf!("Nessun agente «{id}» nelle impostazioni.", "No agent «{id}» in the settings."));
                return 1;
            }
        }
    } else {
        None
    };
    let port_file = std::env::temp_dir().join(format!("wire-orchestrator-prova-{}.port", std::process::id()));
    state::use_port_file(port_file.clone());
    let sh = Shared::new(true);
    if let Some(f) = &file {
        if let Err(e) = sh.open(f) {
            eprintln!("{}", crate::tf!("Non riesco ad aprire {}: {e}", "Cannot open {}: {e}", f.display()));
            return 1;
        }
    }
    let (conn, instructions) = if let Some(a) = in_app {
        let instructions = format!("{INSTRUCTIONS}{}", crate::kit::instructions_in_app());
        println!("{}", crate::tf!("» squadra: {} sub agent (dentro l'app, con lo strumento squadra)", "» team: {} sub agents (inside the app, with the team tool)", crate::kit::AGENTS.len()));
        println!("{}", crate::tf!("» {} · modello {} · permessi: {}", "» {} · model {} · permissions: {}", a.name, a.model, perms.label()));
        let setup = api::Setup { agent: a, sh: sh.clone(), instructions: instructions.clone(), turn_limit: 0, transport: api::curl_transport() };
        (Engine::Api(api::Conn::start(setup, Arc::new(|| {}))), instructions)
    } else {
        let agent = agent.strip_prefix("acp:").unwrap_or(&agent).to_owned();
        let Some(kind) = acp::agent(&agent).filter(acp::installed).or_else(acp::first_installed) else {
            eprintln!("{}", crate::tf!("Nessun agente installato (Claude Code, Codex, OpenCode o Gemini CLI). Per l'agente dentro l'app: --agente api:<id> oppure --url … --modello ….", "No agent installed (Claude Code, Codex, OpenCode or Gemini CLI). For the agent inside the app: --agent api:<id> or --url … --model …."));
            return 1;
        };
        crate::bridge::serve(sh.clone(), None, None);
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("wire-orchestrator-agent"));
        let cwd = std::env::temp_dir().join("wire-orchestrator-prova");
        let _ = std::fs::create_dir_all(&cwd);
        let mcp = acp::mcp_stdio("wire", &exe, &["mcp"], &[("WIRE_AGENT_PORT_FILE", port_file.display().to_string()), ("WIRE_AGENT_SESSION", sh.session.clone())]);
        let (mcp, meta, instructions) = dock::session_kit(kind, mcp);
        println!("{}", crate::tf!("» squadra: {} sub agent{}", "» team: {} sub agents{}", crate::kit::AGENTS.len(), if meta.is_some() { crate::t!(" (caricati come sub agent veri)", " (loaded as real sub agents)") } else { crate::t!(" (come ruoli nelle istruzioni)", " (as roles in the instructions)") }));
        println!("{}", crate::tf!("» {} · permessi: {}", "» {} · permissions: {}", kind.title, perms.label()));
        (Engine::Acp(acp::Conn::start(acp::Setup { kind, cwd, mcp, instructions: instructions.clone(), model: None, meta }, Arc::new(|| {}))), instructions)
    };
    let started = Instant::now();
    let mut seen = 0;
    let mut code = 1;
    let mut out = std::io::stdout();
    while started.elapsed().as_secs() < 600 {
        if let Ok(log) = sh.log.lock() {
            for l in &log[seen..] {
                println!("\n  ▸ {} — {}{}", l.tool, l.text, if l.ok { "" } else { crate::t!(" (errore)", " (error)") });
            }
            seen = log.len();
        }
        let Ok(e) = conn_events(&conn).recv_timeout(std::time::Duration::from_millis(200)) else { continue };
        match e {
            Event::Status(s) => println!("» {s}"),
            Event::Ready { agent, version, system_prompt } => {
                println!("{}", crate::tf!("» collegato a {agent} {version} (istruzioni come prompt di sistema: {})", "» connected to {agent} {version} (instructions as system prompt: {})", if system_prompt { crate::t!("sì", "yes") } else { "no" }));
                let mut blocks = vec![context_free(&sh), message.clone()];
                if !system_prompt {
                    blocks.insert(0, format!("[Instructions of Wire Orchestrator Agent]\n{instructions}"));
                }
                println!("> {message}");
                conn_prompt(&conn, blocks);
            }
            Event::Models { choices, current, .. } => println!("{}", crate::tf!("» modelli: {} (in uso: {current})", "» models: {} (in use: {current})", choices.iter().map(|(v, _)| v.as_str()).collect::<Vec<_>>().join(", "))),
            Event::Text(t) => {
                print!("{t}");
                let _ = out.flush();
            }
            Event::Thought(_) => {}
            Event::Tool { name, title, detail, .. } => println!("\n  · {} {}", if name.is_empty() { title } else { name }, clip(&detail, 100)),
            Event::ToolUpdate { status: Some(s), detail, .. } if s == "failed" => println!("\n  ✕ {}", detail.unwrap_or_default()),
            Event::ToolUpdate { .. } => {}
            Event::Plan(p) => println!("\n  piano: {}", p.iter().map(|(t, s)| format!("[{s}] {t}")).collect::<Vec<_>>().join(" · ")),
            Event::Permission { id, name, options, .. } => match auto_option(perms.id(), &name, &options) {
                Some(o) => conn_answer(&conn, &id, Some(&o)),
                None => {
                    println!("{}", crate::tf!("\n  ✕ permesso negato: {name}", "\n  ✕ permission denied: {name}"));
                    let reject = options.iter().find(|o| o.kind.starts_with("reject")).map(|o| o.id.clone());
                    conn_answer(&conn, &id, reject.as_deref());
                }
            },
            Event::Cost(_) => {}
            Event::TurnEnd { stop, error } => {
                println!("{}", crate::tf!("\n» fine del turno: {stop}{} ({:.0} s)", "\n» end of the turn: {stop}{} ({:.0} s)", error.map(|e| format!(" — {e}")).unwrap_or_default(), started.elapsed().as_secs_f64()));
                code = 0;
                break;
            }
            Event::Failed(m) => {
                eprintln!("✕ {m}");
                break;
            }
            Event::Closed(t) => {
                eprintln!("{}", crate::tf!("✕ il programma dell'agente si è chiuso {t}", "✕ the agent's program closed {t}"));
                break;
            }
        }
    }
    match &conn {
        Engine::Api(c) => c.kill(),
        Engine::Acp(c) => c.kill(),
    }
    let _ = std::fs::remove_file(&port_file);
    code
}

fn conn_events(c: &Engine) -> &std::sync::mpsc::Receiver<Event> {
    match c {
        Engine::Api(c) => &c.events,
        Engine::Acp(c) => &c.events,
    }
}

fn conn_prompt(c: &Engine, blocks: Vec<String>) {
    match c {
        Engine::Api(c) => c.prompt(blocks),
        Engine::Acp(c) => c.prompt(blocks),
    }
}

fn conn_answer(c: &Engine, id: &serde_json::Value, option: Option<&str>) {
    match c {
        Engine::Api(c) => c.answer_permission(id, option),
        Engine::Acp(c) => c.answer_permission(id, option),
    }
}

/// The context line for the check (the same words the window sends).
fn context_free(sh: &Shared) -> String {
    let st = sh.st();
    if st.rows.is_empty() { "[Context from Wire Orchestrator Agent — no capture open.]".to_owned() } else { format!("[Context from Wire Orchestrator Agent — open: {}, {} packets.]", st.source, st.rows.len()) }
}
