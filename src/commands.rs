// SPDX-License-Identifier: GPL-2.0-or-later
//! The command line's own commands (AIUTO, FILTRO, CATTURA, VAI…): what each does, shared by
//! the Wireshark plugin's command line and the helper's preview window. Anything that isn't a
//! command is a message for the agent.

use crate::dock::{Dock, Item, Perms};
use crate::state::Shared;
use std::path::PathBuf;
use std::sync::Arc;

/// The command line's own commands, in Italian and in English: name, arguments, what it does.
/// Both names are accepted whatever the language; the list shows the language in use.
const TABLE: [[(&str, &str, &str); 2]; 14] = [
    [("AIUTO", "", "Elenca i comandi"), ("HELP", "", "List the commands")],
    [("AGENTE", "<domanda>", "Manda una domanda all'agente (anche: ? domanda)"), ("ASK", "<question>", "Send a question to the agent (also: ? question)")],
    [("APRI", "[percorso]", "Apri un file di cattura"), ("OPEN", "[path]", "Open a capture file")],
    [("CATTURA", "[interfaccia]", "Avvia la cattura dal vivo"), ("CAPTURE", "[interface]", "Start a live capture")],
    [("FERMA", "", "Ferma la cattura"), ("END", "", "Stop the capture")],
    [("FILTRO", "<espressione>", "Applica un filtro di visualizzazione (vuoto lo toglie)"), ("FILTER", "<expression>", "Apply a display filter (empty removes it)")],
    [("VAI", "<numero>", "Vai al pacchetto"), ("GOTO", "<number>", "Go to the packet")],
    [("SEGNA", "[numero]", "Segna o togli il segno a un pacchetto"), ("MARK", "[number]", "Mark or unmark a packet")],
    [("SALVA", "", "Salva i pacchetti"), ("SAVE", "", "Save the packets")],
    [("USA", "<nome dell'agente>", "Scegli l'agente che lavora"), ("USE", "<agent name>", "Choose the agent that works")],
    [("PERMESSI", "chiedi|modifiche|tutto", "Cosa può fare l'agente senza chiedere"), ("PERMISSIONS", "ask|changes|all", "What the agent may do without asking")],
    [("NUOVA", "", "Nuova chat con l'agente"), ("NEW", "", "New chat with the agent")],
    [("PULISCI", "", "Svuota la cronologia (la conversazione continua)"), ("CLEAR", "", "Empty the history (the conversation goes on)")],
    [("STOP", "", "Arresta l'agente"), ("STOP", "", "Stop the agent")],
];

/// The commands in the language in use.
pub fn commands() -> Vec<(&'static str, &'static str, &'static str)> {
    let k = usize::from(crate::lang::en());
    TABLE.iter().map(|pair| pair[k]).collect()
}

/// The Italian name of a command typed in either language (the one `run_line` matches on).
fn canonical(word: &str) -> String {
    TABLE.iter().find(|pair| pair[1].0 == word).map(|pair| pair[0].0.to_owned()).unwrap_or_else(|| word.to_owned())
}

/// Which commands start with what is typed (only while the first word is being typed).
pub fn suggestions(input: &str) -> Vec<usize> {
    let t = input.trim_start();
    if t.is_empty() || t.contains(' ') {
        return Vec::new();
    }
    let up = t.to_uppercase();
    commands().iter().enumerate().filter(|(_, (name, _, _))| name.starts_with(&up) && *name != up).map(|(i, _)| i).collect()
}

/// What the window around the command line does for it.
pub trait LineHost {
    fn open_dialog(&mut self);
    fn save_dialog(&mut self);
    fn open_path(&mut self, path: PathBuf) -> Result<usize, String>;
    /// Start a capture; returns the interface's name.
    fn start_capture(&mut self, iface: Option<String>) -> Result<String, String>;
    fn apply_filter(&mut self, text: &str) -> Result<usize, String>;
    /// Select packet `n` when the filter shows it.
    fn goto_number(&mut self, n: u32) -> bool;
}

/// What running a line asks the window to show.
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    /// A short message to show in passing (when the history isn't open).
    pub toast: Option<String>,
    /// Open the command history (errors and AIUTO).
    pub open_history: bool,
}

/// Run what was typed: one of the line's commands, or a message to the agent.
pub fn run_line(host: &mut dyn LineHost, sh: &Arc<Shared>, dock: &mut Dock, line: String) -> Outcome {
    let mut out = Outcome::default();
    let line = line.trim().to_owned();
    if line.is_empty() {
        return out;
    }
    dock.typed.retain(|t| *t != line);
    dock.typed.push(line.clone());
    if dock.typed.len() > 50 {
        dock.typed.remove(0);
    }
    dock.typed_pos = None;
    if let Some(q) = line.strip_prefix('?') {
        if !q.trim().is_empty() {
            let (ctx, chips) = crate::dock::compose(sh, false, false, &[], &[]);
            dock.ask(sh, q.trim().to_owned(), ctx, chips);
            return out;
        }
    }
    let (word, arg) = match line.split_once(char::is_whitespace) {
        Some((w, a)) => (canonical(&w.to_uppercase()), a.trim().to_owned()),
        None => (canonical(&line.to_uppercase()), String::new()),
    };
    let number = |a: &str| a.trim().trim_start_matches('#').parse::<u32>().ok();
    let result: Option<(bool, String)> = match word.as_str() {
        "AIUTO" | "HELP" | "?" if arg.is_empty() => {
            let mut s = String::from(crate::t!("Comandi:", "Commands:"));
            for (n, a, d) in commands() {
                s.push_str(&format!("\n{n} {a} — {d}"));
            }
            s.push_str(crate::t!("\nTutto il resto va all'agente.", "\nEverything else goes to the agent."));
            Some((true, s))
        }
        "AGENTE" if !arg.is_empty() => {
            let (ctx, chips) = crate::dock::compose(sh, false, false, &[], &[]);
            dock.ask(sh, arg, ctx, chips);
            return out;
        }
        "APRI" => {
            if arg.is_empty() {
                host.open_dialog();
                Some((true, crate::t!("Scegli il file da aprire", "Choose the file to open").into()))
            } else {
                Some(match host.open_path(PathBuf::from(arg.trim_matches('"'))) {
                    Ok(n) => (true, crate::tf!("Aperto: {n} pacchetti", "Opened: {n} packets")),
                    Err(e) => (false, e),
                })
            }
        }
        "CATTURA" if arg.split_whitespace().count() <= 1 => {
            if sh.capture_running() {
                Some((false, crate::t!("La cattura è già in corso", "The capture is already running").into()))
            } else {
                Some(match host.start_capture((!arg.is_empty()).then(|| arg.clone())) {
                    Ok(i) => (true, crate::tf!("Cattura avviata su {i}", "Capture started on {i}")),
                    Err(e) => (false, e),
                })
            }
        }
        "FERMA" if arg.is_empty() => Some(if sh.stop_capture() { (true, crate::t!("Cattura fermata", "Capture stopped").into()) } else { (false, crate::t!("Nessuna cattura in corso", "No capture is running").into()) }),
        "FILTRO" => Some(match host.apply_filter(&arg) {
            Ok(n) => {
                let total = sh.st().rows.len();
                (true, if arg.is_empty() { crate::t!("Filtro tolto", "Filter removed").into() } else { crate::tf!("{n} pacchetti mostrati su {total}", "{n} packets shown out of {total}") })
            }
            Err(e) => (false, crate::tf!("{e} (per una domanda all'agente scrivi ? davanti)", "{e} (for a question to the agent put ? in front)")),
        }),
        "VAI" if number(&arg).is_some() => {
            let n = number(&arg).unwrap_or(0);
            Some(if host.goto_number(n) { (true, crate::tf!("Pacchetto {n}", "Packet {n}")) } else { (false, crate::tf!("Il pacchetto {n} non c'è o è nascosto dal filtro", "Packet {n} is not there or is hidden by the filter")) })
        }
        "SEGNA" if arg.is_empty() || number(&arg).is_some() => {
            let n = number(&arg).or_else(|| sh.st().selected);
            match n {
                Some(n) if sh.st().row(n).is_some() => {
                    let on = !sh.st().is_marked(n);
                    sh.mark(&[n], None, on);
                    Some((true, crate::tf!("Pacchetto {n} {}", "Packet {n} {}", if on { crate::t!("segnato", "marked") } else { crate::t!("non più segnato", "no longer marked") })))
                }
                _ => Some((false, crate::t!("Nessun pacchetto da segnare", "No packet to mark").into())),
            }
        }
        "SALVA" if arg.is_empty() => {
            host.save_dialog();
            Some((true, crate::t!("Salvataggio", "Saving").into()))
        }
        "USA" if !arg.is_empty() && arg.split_whitespace().count() <= 4 => {
            dock.checked = None;
            dock.refresh_agents();
            let a = arg.to_lowercase();
            if let Some(x) = dock.api_agents.iter().find(|x| x.id == a || x.name.to_lowercase().starts_with(&a)).cloned() {
                dock.set_agent(sh, &format!("api:{}", x.id));
                Some((true, crate::tf!("Lavora {}", "{} is working", x.name)))
            } else {
                match crate::acp::AGENTS.iter().find(|k| k.id == a || k.title.to_lowercase().starts_with(&a)) {
                    Some(k) if dock.available.contains(&k.id) => {
                        dock.set_agent(sh, &format!("acp:{}", k.id));
                        Some((true, crate::tf!("Lavora {} (installato)", "{} is working (installed)", k.title)))
                    }
                    Some(k) => Some((false, crate::tf!("{} non è installato su questo computer", "{} is not installed on this computer", k.title))),
                    None => {
                        let names: Vec<String> = dock.api_agents.iter().map(|x| x.name.clone()).chain(crate::acp::AGENTS.iter().map(|k| k.id.to_owned())).collect();
                        Some((false, crate::tf!("Agenti: {}", "Agents: {}", names.join(", "))))
                    }
                }
            }
        }
        "PERMESSI" if arg.split_whitespace().count() <= 1 => {
            let a = arg.to_lowercase();
            let p = if a.starts_with("chied") || a.starts_with("sempre") || a.starts_with("ask") {
                Perms::Ask
            } else if a.starts_with("modif") || a.starts_with("wire") || a.starts_with("chang") {
                Perms::Wire
            } else if a.starts_with("tutt") || a == "all" {
                Perms::All
            } else {
                dock.perms.next()
            };
            dock.set_perms(sh, p);
            Some((true, crate::tf!("Permessi: {}", "Permissions: {}", p.label())))
        }
        "NUOVA" if arg.is_empty() => {
            dock.reset();
            Some((true, crate::t!("Nuova chat", "New chat").into()))
        }
        "PULISCI" if arg.is_empty() => {
            dock.clear_history();
            Some((true, crate::t!("Cronologia svuotata", "History emptied").into()))
        }
        "STOP" if arg.is_empty() => Some(if dock.busy() {
            dock.request_stop();
            (true, crate::t!("Arresto l'agente", "Stopping the agent").into())
        } else {
            (false, crate::t!("L'agente non sta lavorando", "The agent is not working").into())
        }),
        _ => None,
    };
    match result {
        Some((ok, result)) => {
            let shown = result.lines().next().unwrap_or("").to_owned();
            dock.add(Item::Cmd { text: line, result, ok });
            if !ok || word == "AIUTO" || word == "HELP" || word == "?" {
                dock.history_open = true;
                out.open_history = true;
            } else if !dock.history_open {
                out.toast = Some(shown);
            }
        }
        None => {
            let (ctx, chips) = crate::dock::compose(sh, false, false, &[], &[]);
            let message = crate::kit::expand_command(&line).unwrap_or(line);
            dock.ask(sh, message, ctx, chips);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completions_follow_the_first_word() {
        let names = |s: &str| suggestions(s).into_iter().map(|i| commands()[i].0).collect::<Vec<_>>();
        assert_eq!(names("fil"), vec!["FILTRO"]);
        assert!(names("a").contains(&"APRI") && names("a").contains(&"AIUTO") && names("a").contains(&"AGENTE"));
        assert_eq!(names("per"), vec!["PERMESSI"]);
        assert!(names("FILTRO").is_empty());
        assert!(names("filtro dns").is_empty());
        assert!(names("").is_empty());
    }

    struct NoHost;
    impl LineHost for NoHost {
        fn open_dialog(&mut self) {}
        fn save_dialog(&mut self) {}
        fn open_path(&mut self, _: PathBuf) -> Result<usize, String> {
            Err("no".into())
        }
        fn start_capture(&mut self, _: Option<String>) -> Result<String, String> {
            Err("no".into())
        }
        fn apply_filter(&mut self, _: &str) -> Result<usize, String> {
            Ok(0)
        }
        fn goto_number(&mut self, _: u32) -> bool {
            false
        }
    }

    #[test]
    fn commands_answer_and_the_rest_goes_to_the_agent() {
        let sh = Shared::new(true);
        let mut d = Dock::new();
        let o = run_line(&mut NoHost, &sh, &mut d, "aiuto".into());
        assert!(o.open_history && matches!(d.items.last(), Some(Item::Cmd { ok: true, .. })));
        let o = run_line(&mut NoHost, &sh, &mut d, "PERMESSI tutto".into());
        assert_eq!(o.toast.as_deref(), None);
        assert_eq!(d.perms, Perms::All);
        run_line(&mut NoHost, &sh, &mut d, "VAI 7".into());
        assert!(matches!(d.items.last(), Some(Item::Cmd { ok: false, .. })));
        // The English names work whatever the language.
        run_line(&mut NoHost, &sh, &mut d, "permissions ask".into());
        assert_eq!(d.perms, Perms::Ask);
        run_line(&mut NoHost, &sh, &mut d, "goto 7".into());
        assert!(matches!(d.items.last(), Some(Item::Cmd { ok: false, .. })));
    }
}
