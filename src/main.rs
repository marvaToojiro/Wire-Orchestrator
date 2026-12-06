// SPDX-License-Identifier: GPL-2.0-or-later
//! The helper program of Wire Orchestrator Agent: the MCP server any agent starts (`mcp`), its
//! installation into an agent (`install`, `connect`), the agent check from the terminal
//! (`check-agent`) and, when built with the `window` feature, a stand-alone preview window of
//! the panel (also `--screenshot`). The agent's real home is the Wireshark plugin
//! (wireshark-plugin/), whose panel lives inside Wireshark's window.

#![cfg_attr(all(not(debug_assertions), feature = "window"), windows_subsystem = "windows")]

#[cfg(feature = "window")]
fn main() -> eframe::Result {
    wire_orchestrator_core::window::main()
}

/// Built without the preview window: everything an agent needs, and nothing to draw.
#[cfg(not(feature = "window"))]
fn main() {
    use wire_orchestrator_core::{bridge, check, connect, state};
    let args: Vec<String> = std::env::args().skip(1).collect();
    wire_orchestrator_core::lang::set(&state::Prefs::load().language);
    let usage = wire_orchestrator_core::tf!(
        "{} {} (senza finestra di anteprima)\n\nUso:\n  wire-orchestrator-agent mcp                      (server MCP su stdin/stdout: strumenti, skill e comandi per qualunque agente)\n  wire-orchestrator-agent installa <agente>        (skill e collegamento MCP dentro claude, codex, gemini, opencode o cursor)\n  wire-orchestrator-agent collega [agente]         (come collegare un agente a Wireshark, senza installare niente)\n  wire-orchestrator-agent prova-agente [...]       (prova un agente dal terminale)\n  wire-orchestrator-agent --version",
        "{} {} (without the preview window)\n\nUsage:\n  wire-orchestrator-agent mcp                      (MCP server on stdin/stdout: tools, skills and commands for any agent)\n  wire-orchestrator-agent install <agent>          (skills and MCP connection inside claude, codex, gemini, opencode or cursor)\n  wire-orchestrator-agent connect [agent]          (how to connect an agent to Wireshark, without installing anything)\n  wire-orchestrator-agent check-agent [...]        (try an agent from the terminal)\n  wire-orchestrator-agent --version\n\nThe Italian names (installa, collega, prova-agente, --rimuovi) work too.",
        state::NAME,
        state::VERSION
    );
    let code = match args.first().map(String::as_str) {
        Some("mcp") => bridge::mcp_main(),
        Some("prova-agente") | Some("check-agent") => check::check_main(&args[1..]),
        Some("collega") | Some("connect") => connect::connect_main(&args[1..]),
        Some("installa") | Some("install") => connect::install_main(&args[1..]),
        Some("--version") | Some("-V") => {
            println!("{} {}", state::NAME, state::VERSION);
            0
        }
        Some("--help") | Some("-h") | None => {
            println!("{usage}");
            0
        }
        Some(other) => {
            eprintln!("{}", wire_orchestrator_core::tf!("«{other}» chiede la finestra di anteprima, che in questa versione non è compilata (serve «cargo build --release»).\n\n{usage}", "«{other}» asks for the preview window, which is not compiled in this build («cargo build --release» is needed).\n\n{usage}"));
            2
        }
    };
    std::process::exit(code);
}
