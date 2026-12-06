// SPDX-License-Identifier: GPL-2.0-or-later
//! `wire-orchestrator-agent collega [agente]`: what to type (or which file to write) to connect
//! a session of an agent — Claude Code, Codex, Gemini CLI, OpenCode, Cursor, VS Code — to
//! Wireshark through this program's MCP server, with this program's own path already in it, and
//! whether Wireshark with the plugin answers right now.

use crate::state;
use serde_json::json;
use std::path::{Path, PathBuf};

/// The agents `collega` knows: the name to type and the one to show.
pub const AGENTS: [(&str, &str); 6] = [("claude", "Claude Code"), ("codex", "Codex"), ("gemini", "Gemini CLI"), ("opencode", "OpenCode"), ("cursor", "Cursor"), ("vscode", "VS Code")];

fn quoted(path: &str) -> String {
    if path.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | ':' | '\\')) {
        path.to_owned()
    } else {
        format!("'{}'", path.replace('\'', "'\\''"))
    }
}

/// The instructions for one agent, with `exe` as the server's command.
pub fn recipe(agent: &str, exe: &str) -> Option<String> {
    let q = quoted(exe);
    let servers = serde_json::to_string_pretty(&json!({"mcpServers": {"wire": {"command": exe, "args": ["mcp"]}}})).unwrap_or_default();
    Some(match agent {
        "claude" => crate::tf!("Claude Code — un comando nel terminale (vale per tutti i progetti):\n\n  claude mcp add --transport stdio --scope user wire -- {q} mcp\n\nOppure, con il repository come plugin (porta anche skill, comandi e sub agent):\n\n  claude plugin marketplace add <cartella o indirizzo del repository>\n  claude plugin install wire@wire-orchestrator-agent\n", "Claude Code — one command in the terminal (it holds for every project):\n\n  claude mcp add --transport stdio --scope user wire -- {q} mcp\n\nOr, with the repository as a plugin (it brings skills, commands and sub agents too):\n\n  claude plugin marketplace add <folder or address of the repository>\n  claude plugin install wire@wire-orchestrator-agent\n"),
        "codex" => crate::tf!("Codex — un comando nel terminale:\n\n  codex mcp add wire -- {q} mcp\n\nOppure in ~/.codex/config.toml:\n\n  [mcp_servers.wire]\n  command = {}\n  args = [\"mcp\"]\n", "Codex — one command in the terminal:\n\n  codex mcp add wire -- {q} mcp\n\nOr in ~/.codex/config.toml:\n\n  [mcp_servers.wire]\n  command = {}\n  args = [\"mcp\"]\n", json!(exe)),
        "gemini" => crate::tf!("Gemini CLI — un comando nel terminale:\n\n  gemini mcp add -s user wire {q} mcp\n\nOppure in ~/.gemini/settings.json:\n\n{servers}\n", "Gemini CLI — one command in the terminal:\n\n  gemini mcp add -s user wire {q} mcp\n\nOr in ~/.gemini/settings.json:\n\n{servers}\n"),
        "opencode" => crate::tf!("OpenCode — un comando nel terminale:\n\n  opencode mcp add wire --global -- {q} mcp\n\nOppure in ~/.config/opencode/opencode.json:\n\n{}\n", "OpenCode — one command in the terminal:\n\n  opencode mcp add wire --global -- {q} mcp\n\nOr in ~/.config/opencode/opencode.json:\n\n{}\n", serde_json::to_string_pretty(&json!({"$schema": "https://opencode.ai/config.json", "mcp": {"servers": {"wire": {"type": "local", "command": [exe, "mcp"]}}}})).unwrap_or_default()),
        "cursor" => crate::tf!("Cursor — in ~/.cursor/mcp.json (o .cursor/mcp.json nel progetto):\n\n{servers}\n", "Cursor — in ~/.cursor/mcp.json (or .cursor/mcp.json in the project):\n\n{servers}\n"),
        "vscode" => crate::tf!("VS Code — in .mcp.json nella cartella del progetto:\n\n{servers}\n", "VS Code — in .mcp.json in the project folder:\n\n{servers}\n"),
        _ => return None,
    })
}

/// The whole answer of `collega`.
pub fn report(agent: Option<&str>, exe: &str, window: bool, tshark: Result<String, String>) -> Result<String, String> {
    let mut s = crate::tf!("{} {} — collegare un agente a Wireshark\n\n", "{} {} — connecting an agent to Wireshark\n\n", state::NAME, state::VERSION);
    s.push_str(&crate::tf!("Programma: {exe}\n", "Program: {exe}\n"));
    s.push_str(&match tshark {
        Ok(t) => format!("TShark: {t}\n"),
        Err(e) => crate::tf!("TShark: non trovato ({e}). Senza TShark gli strumenti non leggono le catture.\n", "TShark: not found ({e}). Without TShark the tools do not read captures.\n"),
    });
    s.push_str(if window {
        crate::t!("Wireshark: aperto con il plugin, risponde. Gli strumenti guideranno la sua finestra.\n\n", "Wireshark: open with the plugin, it answers. The tools will drive its window.\n\n")
    } else {
        crate::t!("Wireshark: non risponde (chiuso, o senza il plugin). Gli strumenti lavoreranno da soli sul file aperto con wire_open_file e si collegheranno alla finestra appena Wireshark si apre con il plugin.\n\n", "Wireshark: it does not answer (closed, or without the plugin). The tools will work alone on the file opened with wire_open_file and will connect to the window as soon as Wireshark opens with the plugin.\n\n")
    });
    match agent {
        Some(a) => s.push_str(&recipe(a, exe).ok_or_else(|| crate::tf!("Agente sconosciuto: {a}. Quelli che conosco: {}.", "Unknown agent: {a}. The ones I know: {}.", AGENTS.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")))?),
        None => {
            for (a, _) in AGENTS {
                s.push_str(&recipe(a, exe).unwrap_or_default());
                s.push('\n');
            }
        }
    }
    s.push_str(crate::t!("\nQualunque altro programma che parla MCP: avvia «", "\nAny other program that speaks MCP: start «"));
    s.push_str(&crate::tf!("{q} mcp» come server su ingresso e uscita standard.\nDentro l'agente: chiedi «usa wire_status», poi wire_skill per l'elenco delle skill.\nLe modifiche alla finestra chieste da un agente esterno vanno confermate nel pannello «Assistente» di Wireshark.\n", "{q} mcp» as a server on standard input and output.\nInside the agent: ask «use wire_status», then wire_skill for the list of skills.\nChanges to the window asked by an outside agent must be confirmed in Wireshark's «Assistant» panel.\n", q = quoted(exe)));
    Ok(s)
}

pub fn connect_main(args: &[String]) -> i32 {
    let agent = args.first().map(|a| a.trim().to_ascii_lowercase());
    if matches!(agent.as_deref(), Some("-h") | Some("--help")) {
        println!("{}", crate::tf!("Uso: wire-orchestrator-agent collega [{}]\nSenza agente mostra le istruzioni per tutti.", "Usage: wire-orchestrator-agent connect [{}]\nWithout an agent it shows the instructions for all of them.", AGENTS.iter().map(|x| x.0).collect::<Vec<_>>().join("|")));
        return 0;
    }
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "wire-orchestrator-agent".into());
    let tshark = crate::tshark::locate(None).map(|t| format!("{} ({})", t.version, t.tshark.display()));
    match report(agent.as_deref(), &exe, crate::bridge::window_answers(), tshark) {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            2
        }
    }
}

// ---- `installa`: the kit and the MCP connection inside one agent ----

/// The agents `installa` can set up by itself.
pub const INSTALLABLE: [&str; 5] = ["claude", "codex", "gemini", "opencode", "cursor"];

/// The prefix of everything `installa` writes into an agent's folders, so nothing of the
/// person's own is ever overwritten and everything can be found again and removed.
const MARK: &str = "wire-";

fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// Where an agent keeps what the person installed for every project: (its own folder, the
/// folder of its skills).
pub fn agent_dirs(agent: &str, home: &Path) -> (PathBuf, PathBuf) {
    match agent {
        "claude" => {
            let root = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|p| !p.is_empty()).map(PathBuf::from).unwrap_or_else(|| home.join(".claude"));
            (root.clone(), root.join("skills"))
        }
        // Codex, Gemini CLI, OpenCode and Cursor read the shared folder of the Agent Skills standard.
        "cursor" => (home.join(".cursor"), home.join(".agents/skills")),
        other => (home.join(format!(".{other}")), home.join(".agents/skills")),
    }
}

/// A skill as it is installed: its folder and name carry the prefix.
fn installed_skill(p: &crate::kit::Proc) -> (String, String) {
    let name = format!("{MARK}{}", p.name);
    (name.clone(), p.text.replacen(&format!("name: {}\n", p.name), &format!("name: {name}\n"), 1))
}

/// The names the kit's files had up to version 1.0.2, when skills, sub agents and commands were
/// in Italian: an installation over an older one removes them.
const OLD_SKILLS: [&str; 27] = [
    "prove-nei-pacchetti", "orchestrare-analisi", "chi-parla-di-piu", "costruire-filtri", "tempi-e-delta", "impronte-tls", "ntp-e-orologi", "tunnel-dns", "finestra-zero", "scansioni-di-porte", "guasti-dns", "mtu-e-frammentazione", "primo-inquadramento", "ritrasmissioni-tcp", "credenziali-in-chiaro", "handshake-tcp", "rete-o-applicazione", "handshake-tls", "ipv6-e-neighbor-discovery", "posta", "esfiltrazione-dati", "movimento-laterale", "linea-temporale", "decifrare-tls", "triage-malware", "quic-e-http3", "smb-e-condivisioni",
];
const OLD_AGENTS: [&str; 4] = ["wire-inventario", "wire-prestazioni", "wire-anomalie", "wire-relatore"];
const OLD_COMMANDS: [&str; 4] = ["riassunto", "problemi", "controllo-difensivo", "resoconto"];

/// Write (or remove) the kit's files for one agent. Returns what was done, a line each.
pub fn kit_files(agent: &str, root: &Path, skills: &Path, remove: bool) -> std::io::Result<Vec<String>> {
    let mut done = Vec::new();
    // What earlier versions installed under the Italian names is taken away either way.
    for old in OLD_SKILLS {
        let dir = skills.join(format!("{MARK}{old}"));
        if dir.join("SKILL.md").is_file() {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
    if agent == "claude" {
        for old in OLD_AGENTS {
            let _ = std::fs::remove_file(root.join("agents").join(format!("{old}.md")));
        }
        for old in OLD_COMMANDS {
            let _ = std::fs::remove_file(root.join("commands").join("wire").join(format!("{old}.md")));
        }
    }
    for p in crate::kit::skills() {
        let (name, text) = installed_skill(p);
        let dir = skills.join(&name);
        if remove {
            if dir.join("SKILL.md").is_file() {
                std::fs::remove_dir_all(&dir)?;
            }
        } else {
            crate::kit::write_if_changed(&dir.join("SKILL.md"), &text)?;
        }
    }
    done.push(crate::tf!("{} {} skill ({MARK}<nome>) in {}", "{} {} skills ({MARK}<name>) in {}", if remove { crate::t!("Tolte", "Removed") } else { crate::t!("Installate", "Installed") }, crate::kit::skills().len(), skills.display()));
    // Claude Code also has sub agents and commands of the person's own.
    if agent == "claude" {
        for a in crate::kit::AGENTS {
            let path = root.join("agents").join(format!("{}.md", a.name));
            if remove {
                let _ = std::fs::remove_file(&path);
            } else {
                crate::kit::write_if_changed(&path, &crate::kit::agent_file(a))?;
            }
        }
        let commands = root.join("commands").join("wire");
        if remove {
            let _ = std::fs::remove_dir_all(&commands);
        } else {
            for c in crate::kit::commands() {
                crate::kit::write_if_changed(&commands.join(format!("{}.md", c.name)), c.text)?;
            }
        }
        done.push(crate::tf!("{} {} sub agent in {} e {} comandi in {}", "{} {} sub agents in {} and {} commands in {}", if remove { crate::t!("Tolti", "Removed") } else { crate::t!("Installati", "Installed") }, crate::kit::AGENTS.len(), root.join("agents").display(), crate::kit::commands().len(), commands.display()));
    }
    Ok(done)
}

/// The commands that register (or forget) the MCP server with an agent's own program.
pub fn mcp_commands(agent: &str, exe: &str, remove: bool) -> Vec<Vec<String>> {
    let v = |parts: &[&str]| parts.iter().map(|s| (*s).to_owned()).collect::<Vec<String>>();
    let forget = match agent {
        "claude" => v(&["claude", "mcp", "remove", "--scope", "user", "wire"]),
        "codex" => v(&["codex", "mcp", "remove", "wire"]),
        "gemini" => v(&["gemini", "mcp", "remove", "-s", "user", "wire"]),
        "opencode" => v(&["opencode", "mcp", "remove", "wire"]),
        _ => return Vec::new(),
    };
    if remove {
        return vec![forget];
    }
    let add = match agent {
        "claude" => v(&["claude", "mcp", "add", "--transport", "stdio", "--scope", "user", "wire", "--", exe, "mcp"]),
        "codex" => v(&["codex", "mcp", "add", "wire", "--", exe, "mcp"]),
        "gemini" => v(&["gemini", "mcp", "add", "-s", "user", "wire", exe, "mcp"]),
        _ => v(&["opencode", "mcp", "add", "wire", "--global", "--", exe, "mcp"]),
    };
    // Forgotten first, so a second installation replaces the first instead of failing.
    vec![forget, add]
}

/// Cursor has no command for it: its file of servers gains (or loses) the `wire` entry, and
/// keeps everything else it holds.
pub fn cursor_file(path: &Path, exe: &str, remove: bool) -> Result<(), String> {
    let mut v: serde_json::Value = match std::fs::read_to_string(path) {
        Ok(t) if !t.trim().is_empty() => serde_json::from_str(&t).map_err(|e| crate::tf!("{} non è JSON valido ({e}): non lo tocco.", "{} is not valid JSON ({e}): I leave it alone.", path.display()))?,
        _ => json!({}),
    };
    let Some(obj) = v.as_object_mut() else { return Err(crate::tf!("{} non contiene un oggetto: non lo tocco.", "{} does not hold an object: I leave it alone.", path.display())) };
    let servers = obj.entry("mcpServers").or_insert_with(|| json!({}));
    let Some(servers) = servers.as_object_mut() else { return Err(crate::tf!("{}: «mcpServers» non è un oggetto: non lo tocco.", "{}: «mcpServers» is not an object: I leave it alone.", path.display())) };
    if remove {
        servers.remove("wire");
    } else {
        servers.insert("wire".into(), json!({"command": exe, "args": ["mcp"]}));
    }
    crate::kit::write_if_changed(path, &format!("{}\n", serde_json::to_string_pretty(&v).unwrap_or_default())).map_err(|e| format!("{}: {e}", path.display()))
}

/// This program in a place that stays when the cloned repository goes: the settings folder.
fn settled_program() -> Result<PathBuf, String> {
    let me = std::env::current_exe().map_err(|e| crate::tf!("Non trovo il mio percorso: {e}", "I cannot find my own path: {e}"))?;
    let dest = state::support_dir().join("bin").join(me.file_name().unwrap_or_default());
    if me != dest {
        std::fs::create_dir_all(dest.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
        // Removed first: a program that is running can be replaced, not written over.
        let _ = std::fs::remove_file(&dest);
        std::fs::copy(&me, &dest).map_err(|e| crate::tf!("Non riesco a copiare il programma in {}: {e}", "Cannot copy the program to {}: {e}", dest.display()))?;
    }
    Ok(dest)
}

pub fn install_main(args: &[String]) -> i32 {
    let remove = args.iter().any(|a| a == "--rimuovi" || a == "--remove");
    let names: Vec<String> = args.iter().filter(|a| !a.starts_with("--")).map(|a| a.trim().to_ascii_lowercase()).collect();
    let usage = crate::tf!("Uso: wire-orchestrator-agent installa <{}> [--rimuovi]\nInstalla nell'agente le skill di analisi e il collegamento MCP verso Wireshark (per Claude Code anche sub agent e comandi). Tocca solo le cartelle personali di quell'agente; non installa niente dentro Wireshark.", "Usage: wire-orchestrator-agent install <{}> [--remove]\nInstalls into the agent the analysis skills and the MCP connection to Wireshark (for Claude Code sub agents and commands too). It touches only that agent's personal folders; it installs nothing inside Wireshark.", INSTALLABLE.join("|"));
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{usage}");
        return 0;
    }
    let [agent] = names.as_slice() else {
        eprintln!("{}", crate::tf!("Indica un agente.\n\n{usage}", "Name an agent.\n\n{usage}"));
        return 2;
    };
    if !INSTALLABLE.contains(&agent.as_str()) {
        eprintln!("{}", crate::tf!("Agente sconosciuto: {agent}.\n\n{usage}\nPer gli altri programmi che parlano MCP: wire-orchestrator-agent collega", "Unknown agent: {agent}.\n\n{usage}\nFor other programs that speak MCP: wire-orchestrator-agent connect"));
        return 2;
    }
    let label = AGENTS.iter().find(|x| x.0 == agent).map(|x| x.1).unwrap_or(agent);
    let exe = match settled_program() {
        Ok(p) => p.display().to_string(),
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    println!("{} {} — {} {label}\n", state::NAME, state::VERSION, if remove { crate::t!("rimozione da", "removal from") } else { crate::t!("installazione in", "installation into") });
    if !remove {
        println!("{}", crate::tf!("Programma: {exe}", "Program: {exe}"));
    }
    let (root, skills) = agent_dirs(agent, &home());
    match kit_files(agent, &root, &skills, remove) {
        Ok(lines) => lines.iter().for_each(|l| println!("{l}")),
        Err(e) => {
            eprintln!("{}", crate::tf!("Non riesco a scrivere i file: {e}", "Cannot write the files: {e}"));
            return 1;
        }
    }
    // The MCP connection: with the agent's own program, or (Cursor) in its file.
    let mut by_hand = false;
    if agent == "cursor" {
        let file = root.join("mcp.json");
        match cursor_file(&file, &exe, remove) {
            Ok(()) => println!("{}", crate::tf!("Collegamento MCP «wire» {} {}", "MCP connection «wire» {} {}", if remove { crate::t!("tolto da", "removed from") } else { crate::t!("scritto in", "written to") }, file.display())),
            Err(e) => {
                eprintln!("{e}");
                by_hand = true;
            }
        }
    } else {
        let commands = mcp_commands(agent, &exe, remove);
        let last = commands.len().saturating_sub(1);
        for (i, c) in commands.iter().enumerate() {
            let out = std::process::Command::new(&c[0]).args(&c[1..]).stdin(std::process::Stdio::null()).output();
            // The first of two only forgets an older entry: it may well find none.
            if i < last {
                continue;
            }
            match out {
                Ok(o) if o.status.success() => println!("{}", crate::tf!("Collegamento MCP «wire» {} con: {}", "MCP connection «wire» {} with: {}", if remove { "tolto" } else { "registrato" }, c.join(" "))),
                Ok(o) => {
                    eprintln!("{}", crate::tf!("«{}» non è riuscito: {}", "«{}» failed: {}", c.join(" "), String::from_utf8_lossy(if o.stderr.is_empty() { &o.stdout } else { &o.stderr }).trim()));
                    by_hand = true;
                }
                Err(_) => {
                    eprintln!("{}", crate::tf!("Non trovo il programma «{}» nel PATH.", "I cannot find the program «{}» in the PATH.", c[0]));
                    by_hand = true;
                }
            }
        }
    }
    if remove {
        println!("{}", crate::tf!("\nFatto. Il programma resta in {exe}: puoi cancellarlo a mano.", "\nDone. The program stays in {exe}: you can delete it by hand."));
        return if by_hand { 1 } else { 0 };
    }
    if by_hand {
        println!("{}", crate::tf!("\nIl collegamento MCP va fatto a mano:\n\n{}", "\nThe MCP connection must be made by hand:\n\n{}", recipe(agent, &exe).unwrap_or_default()));
    }
    println!("{}", crate::tf!("\nFatto. Chiudi e riapri la sessione di {label}: vedrà il server «wire» (strumenti wire_*) e le skill.", "\nDone. Close and reopen the {label} session: it will see the «wire» server (wire_* tools) and the skills."));
    println!("Wireshark: {}", if crate::bridge::window_answers() { crate::t!("aperto con il plugin, risponde.", "open with the plugin, it answers.") } else { crate::t!("non risponde. Gli strumenti lavorano da soli sul file aperto con wire_open_file; il pannello dentro Wireshark è un'installazione a parte (AGENTS.md, secondo tempo).", "it does not answer. The tools work alone on the file opened with wire_open_file; the panel inside Wireshark is a separate installation (AGENTS.md, second stage).") });
    if by_hand { 1 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_agent_has_its_recipe_with_the_program_path() {
        let exe = "/Applications/Cose Mie/wire-orchestrator-agent";
        for (a, _) in AGENTS {
            let r = recipe(a, exe).unwrap();
            assert!(r.contains("wire-orchestrator-agent") && r.contains("mcp"), "{a}");
        }
        assert!(recipe("claude", exe).unwrap().contains("-- '/Applications/Cose Mie/wire-orchestrator-agent' mcp"));
        assert!(recipe("opencode", exe).unwrap().contains("\"servers\""));
        let all = report(None, exe, false, Err("manca".into())).unwrap();
        assert!(all.contains("non risponde") && all.contains("codex mcp add wire") && all.contains("non trovato"));
        assert!(report(Some("altro"), exe, true, Ok("TShark 5.0".into())).is_err());
    }

    /// `installa` writes only files that carry its mark, removes only those, and keeps what an
    /// agent's file of servers already holds.
    #[test]
    fn the_kit_installs_into_an_agent_and_leaves_again() {
        let base = std::env::temp_dir().join(format!("woa-install-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (root, skills) = (base.join(".claude"), base.join(".claude/skills"));
        // Something of the person's own, with the name of one of the kit's skills.
        std::fs::create_dir_all(skills.join("http")).unwrap();
        std::fs::write(skills.join("http/SKILL.md"), "mio").unwrap();
        // What a version with the Italian names left behind goes away.
        std::fs::create_dir_all(skills.join("wire-tunnel-dns")).unwrap();
        std::fs::write(skills.join("wire-tunnel-dns/SKILL.md"), "old").unwrap();
        std::fs::create_dir_all(root.join("agents")).unwrap();
        std::fs::write(root.join("agents/wire-inventario.md"), "old").unwrap();
        let lines = kit_files("claude", &root, &skills, false).unwrap();
        assert_eq!(lines.len(), 2);
        assert!(!skills.join("wire-tunnel-dns").exists() && !root.join("agents/wire-inventario.md").exists());
        let text = std::fs::read_to_string(skills.join("wire-dns-tunnelling/SKILL.md")).unwrap();
        assert!(text.starts_with("---\nname: wire-dns-tunnelling\ndescription: "));
        assert!(root.join("agents/wire-dns.md").is_file() && root.join("commands/wire/summary.md").is_file());
        assert_eq!(std::fs::read_to_string(skills.join("http/SKILL.md")).unwrap(), "mio");
        kit_files("claude", &root, &skills, true).unwrap();
        assert!(!skills.join("wire-dns-tunnelling").exists() && !root.join("agents/wire-dns.md").exists() && !root.join("commands/wire").exists());
        assert_eq!(std::fs::read_to_string(skills.join("http/SKILL.md")).unwrap(), "mio");
        // The other agents: only skills, in the shared folder.
        let (root, skills) = agent_dirs("codex", &base);
        assert!(skills.ends_with(".agents/skills"));
        assert_eq!(kit_files("codex", &root, &skills, false).unwrap().len(), 1);
        assert!(!root.join("agents").exists());

        let file = base.join(".cursor/mcp.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, r#"{"mcpServers": {"altro": {"command": "x"}}, "resto": 1}"#).unwrap();
        cursor_file(&file, "/p/wire-orchestrator-agent", false).unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert!(v["mcpServers"]["wire"]["command"] == "/p/wire-orchestrator-agent" && v["mcpServers"]["altro"]["command"] == "x" && v["resto"] == 1);
        cursor_file(&file, "", true).unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert!(v["mcpServers"].get("wire").is_none() && v["mcpServers"]["altro"]["command"] == "x");
        std::fs::write(&file, "non json").unwrap();
        assert!(cursor_file(&file, "/p/x", false).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "non json");

        let add = mcp_commands("claude", "/p/x", false);
        assert_eq!(add.len(), 2);
        assert!(add[1].ends_with(&["--".to_owned(), "/p/x".to_owned(), "mcp".to_owned()]));
        assert_eq!(mcp_commands("codex", "/p/x", true), vec![vec!["codex", "mcp", "remove", "wire"]]);
        let _ = std::fs::remove_dir_all(&base);
    }
}
