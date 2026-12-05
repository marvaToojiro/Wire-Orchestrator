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
            "--agente" => agent = it.next().cloned().unwrap_or_default(),
            "--file" => file = it.next().map(PathBuf::from),
            "--permessi" => perms = Perms::from_id(it.next().map(String::as_str).unwrap_or("wire")),
            "--url" => url = it.next().cloned().unwrap_or_default(),
            "--modello" => model = it.next().cloned().unwrap_or_default(),
            "--protocollo" => protocol = it.next().cloned().unwrap_or_default(),
            "-h" | "--help" => {
                println!("Uso: wire-orchestrator-agent prova-agente [--agente api:<id>|acp:claude|codex|opencode|gemini] [--url URL --modello M [--protocollo openai|anthropic]] [--file cattura] [--permessi ask|wire|all] [messaggio]");
                return 0;
            }
            // An unknown option is a typing mistake, never a message for the agent.
            w if w.starts_with("--") => {
                eprintln!("Opzione sconosciuta: {w}. Con --help vedi quelle che esistono.");
                return 2;
            }
            w => words.push(w.to_owned()),
        }
    }
    let message = if words.is_empty() { "Guarda lo stato della finestra e dimmi in due frasi cosa è aperto.".to_owned() } else { words.join(" ") };
    let in_app = if !url.is_empty() {
        Some(api::ApiAgent { id: "prova".into(), name: "Prova".into(), protocol: if protocol.is_empty() { "openai".into() } else { protocol }, url, model, needs_key: false })
    } else if let Some(id) = agent.strip_prefix("api:") {
        match state::Prefs::load().api_agents.into_iter().find(|a| a.id == id) {
            Some(a) => Some(a),
            None => {
                eprintln!("Nessun agente «{id}» nelle impostazioni.");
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
            eprintln!("Non riesco ad aprire {}: {e}", f.display());
            return 1;
        }
    }
    let (conn, instructions) = if let Some(a) = in_app {
        let instructions = format!("{INSTRUCTIONS}{}", crate::kit::instructions_in_app());
        println!("» squadra: {} sub agent (dentro l'app, con lo strumento squadra)", crate::kit::AGENTS.len());
        println!("» {} · modello {} · permessi: {}", a.name, a.model, perms.label());
        let setup = api::Setup { agent: a, sh: sh.clone(), instructions: instructions.clone(), turn_limit: 0, transport: api::curl_transport() };
        (Engine::Api(api::Conn::start(setup, Arc::new(|| {}))), instructions)
    } else {
        let agent = agent.strip_prefix("acp:").unwrap_or(&agent).to_owned();
        let Some(kind) = acp::agent(&agent).filter(acp::installed).or_else(acp::first_installed) else {
            eprintln!("Nessun agente installato (Claude Code, Codex, OpenCode o Gemini CLI). Per l'agente dentro l'app: --agente api:<id> oppure --url … --modello ….");
            return 1;
        };
        crate::bridge::serve(sh.clone(), None, None);
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("wire-orchestrator-agent"));
        let cwd = std::env::temp_dir().join("wire-orchestrator-prova");
        let _ = std::fs::create_dir_all(&cwd);
        let mcp = acp::mcp_stdio("wire", &exe, &["mcp"], &[("WIRE_AGENT_PORT_FILE", port_file.display().to_string()), ("WIRE_AGENT_SESSION", sh.session.clone())]);
        let (mcp, meta, instructions) = dock::session_kit(kind, mcp);
        println!("» squadra: {} sub agent{}", crate::kit::AGENTS.len(), if meta.is_some() { " (caricati come sub agent veri)" } else { " (come ruoli nelle istruzioni)" });
        println!("» {} · permessi: {}", kind.title, perms.label());
        (Engine::Acp(acp::Conn::start(acp::Setup { kind, cwd, mcp, instructions: instructions.clone(), model: None, meta }, Arc::new(|| {}))), instructions)
    };
    let started = Instant::now();
    let mut seen = 0;
    let mut code = 1;
    let mut out = std::io::stdout();
    while started.elapsed().as_secs() < 600 {
        if let Ok(log) = sh.log.lock() {
            for l in &log[seen..] {
                println!("\n  ▸ {} — {}{}", l.tool, l.text, if l.ok { "" } else { " (errore)" });
            }
            seen = log.len();
        }
        let Ok(e) = conn_events(&conn).recv_timeout(std::time::Duration::from_millis(200)) else { continue };
        match e {
            Event::Status(s) => println!("» {s}"),
            Event::Ready { agent, version, system_prompt } => {
                println!("» collegato a {agent} {version} (istruzioni come prompt di sistema: {})", if system_prompt { "sì" } else { "no" });
                let mut blocks = vec![context_free(&sh), message.clone()];
                if !system_prompt {
                    blocks.insert(0, format!("[Istruzioni di Wire Orchestrator Agent]\n{instructions}"));
                }
                println!("> {message}");
                conn_prompt(&conn, blocks);
            }
            Event::Models { choices, current, .. } => println!("» modelli: {} (in uso: {current})", choices.iter().map(|(v, _)| v.as_str()).collect::<Vec<_>>().join(", ")),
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
                    println!("\n  ✕ permesso negato: {name}");
                    let reject = options.iter().find(|o| o.kind.starts_with("reject")).map(|o| o.id.clone());
                    conn_answer(&conn, &id, reject.as_deref());
                }
            },
            Event::Cost(_) => {}
            Event::TurnEnd { stop, error } => {
                println!("\n» fine del turno: {stop}{} ({:.0} s)", error.map(|e| format!(" — {e}")).unwrap_or_default(), started.elapsed().as_secs_f64());
                code = 0;
                break;
            }
            Event::Failed(m) => {
                eprintln!("✕ {m}");
                break;
            }
            Event::Closed(t) => {
                eprintln!("✕ il programma dell'agente si è chiuso {t}");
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
    if st.rows.is_empty() { "[Contesto da Wire Orchestrator Agent — nessuna cattura aperta.]".to_owned() } else { format!("[Contesto da Wire Orchestrator Agent — aperto: {}, {} pacchetti.]", st.source, st.rows.len()) }
}
