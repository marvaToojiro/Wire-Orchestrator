// SPDX-License-Identifier: GPL-2.0-or-later
//! The command line's own commands (AIUTO, FILTRO, CATTURA, VAI…): what each does, shared by
//! the Wireshark plugin's command line and the helper's preview window. Anything that isn't a
//! command is a message for the agent.

use crate::dock::{Dock, Item, Perms};
use crate::state::Shared;
use std::path::PathBuf;
use std::sync::Arc;

/// The command line's own commands: name, arguments, what it does.
pub const COMMANDS: [(&str, &str, &str); 14] = [
    ("AIUTO", "", "Elenca i comandi"),
    ("AGENTE", "<domanda>", "Manda una domanda all'agente (anche: ? domanda)"),
    ("APRI", "[percorso]", "Apri un file di cattura"),
    ("CATTURA", "[interfaccia]", "Avvia la cattura dal vivo"),
    ("FERMA", "", "Ferma la cattura"),
    ("FILTRO", "<espressione>", "Applica un filtro di visualizzazione (vuoto lo toglie)"),
    ("VAI", "<numero>", "Vai al pacchetto"),
    ("SEGNA", "[numero]", "Segna o togli il segno a un pacchetto"),
    ("SALVA", "", "Salva i pacchetti"),
    ("USA", "<nome dell'agente>", "Scegli l'agente che lavora"),
    ("PERMESSI", "chiedi|modifiche|tutto", "Cosa può fare l'agente senza chiedere"),
    ("NUOVA", "", "Nuova chat con l'agente"),
    ("PULISCI", "", "Svuota la cronologia (la conversazione continua)"),
    ("STOP", "", "Arresta l'agente"),
];

/// Which commands start with what is typed (only while the first word is being typed).
pub fn suggestions(input: &str) -> Vec<usize> {
    let t = input.trim_start();
    if t.is_empty() || t.contains(' ') {
        return Vec::new();
    }
    let up = t.to_uppercase();
    COMMANDS.iter().enumerate().filter(|(_, (name, _, _))| name.starts_with(&up) && *name != up).map(|(i, _)| i).collect()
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
        Some((w, a)) => (w.to_uppercase(), a.trim().to_owned()),
        None => (line.to_uppercase(), String::new()),
    };
    let number = |a: &str| a.trim().trim_start_matches('#').parse::<u32>().ok();
    let result: Option<(bool, String)> = match word.as_str() {
        "AIUTO" | "HELP" | "?" if arg.is_empty() => {
            let mut s = String::from("Comandi:");
            for (n, a, d) in COMMANDS {
                s.push_str(&format!("\n{n} {a} — {d}"));
            }
            s.push_str("\nTutto il resto va all'agente.");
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
                Some((true, "Scegli il file da aprire".into()))
            } else {
                Some(match host.open_path(PathBuf::from(arg.trim_matches('"'))) {
                    Ok(n) => (true, format!("Aperto: {n} pacchetti")),
                    Err(e) => (false, e),
                })
            }
        }
        "CATTURA" if arg.split_whitespace().count() <= 1 => {
            if sh.capture_running() {
                Some((false, "La cattura è già in corso".into()))
            } else {
                Some(match host.start_capture((!arg.is_empty()).then(|| arg.clone())) {
                    Ok(i) => (true, format!("Cattura avviata su {i}")),
                    Err(e) => (false, e),
                })
            }
        }
        "FERMA" if arg.is_empty() => Some(if sh.stop_capture() { (true, "Cattura fermata".into()) } else { (false, "Nessuna cattura in corso".into()) }),
        "FILTRO" => Some(match host.apply_filter(&arg) {
            Ok(n) => {
                let total = sh.st().rows.len();
                (true, if arg.is_empty() { "Filtro tolto".into() } else { format!("{n} pacchetti mostrati su {total}") })
            }
            Err(e) => (false, format!("{e} (per una domanda all'agente scrivi ? davanti)")),
        }),
        "VAI" if number(&arg).is_some() => {
            let n = number(&arg).unwrap_or(0);
            Some(if host.goto_number(n) { (true, format!("Pacchetto {n}")) } else { (false, format!("Il pacchetto {n} non c'è o è nascosto dal filtro")) })
        }
        "SEGNA" if arg.is_empty() || number(&arg).is_some() => {
            let n = number(&arg).or_else(|| sh.st().selected);
            match n {
                Some(n) if sh.st().row(n).is_some() => {
                    let on = !sh.st().is_marked(n);
                    sh.mark(&[n], None, on);
                    Some((true, format!("Pacchetto {n} {}", if on { "segnato" } else { "non più segnato" })))
                }
                _ => Some((false, "Nessun pacchetto da segnare".into())),
            }
        }
        "SALVA" if arg.is_empty() => {
            host.save_dialog();
            Some((true, "Salvataggio".into()))
        }
        "USA" if !arg.is_empty() && arg.split_whitespace().count() <= 4 => {
            dock.checked = None;
            dock.refresh_agents();
            let a = arg.to_lowercase();
            if let Some(x) = dock.api_agents.iter().find(|x| x.id == a || x.name.to_lowercase().starts_with(&a)).cloned() {
                dock.set_agent(sh, &format!("api:{}", x.id));
                Some((true, format!("Lavora {}", x.name)))
            } else {
                match crate::acp::AGENTS.iter().find(|k| k.id == a || k.title.to_lowercase().starts_with(&a)) {
                    Some(k) if dock.available.contains(&k.id) => {
                        dock.set_agent(sh, &format!("acp:{}", k.id));
                        Some((true, format!("Lavora {} (installato)", k.title)))
                    }
                    Some(k) => Some((false, format!("{} non è installato su questo computer", k.title))),
                    None => {
                        let names: Vec<String> = dock.api_agents.iter().map(|x| x.name.clone()).chain(crate::acp::AGENTS.iter().map(|k| k.id.to_owned())).collect();
                        Some((false, format!("Agenti: {}", names.join(", "))))
                    }
                }
            }
        }
        "PERMESSI" if arg.split_whitespace().count() <= 1 => {
            let a = arg.to_lowercase();
            let p = if a.starts_with("chied") || a.starts_with("sempre") {
                Perms::Ask
            } else if a.starts_with("modif") || a.starts_with("wire") {
                Perms::Wire
            } else if a.starts_with("tutt") {
                Perms::All
            } else {
                dock.perms.next()
            };
            dock.set_perms(sh, p);
            Some((true, format!("Permessi: {}", p.label())))
        }
        "NUOVA" if arg.is_empty() => {
            dock.reset();
            Some((true, "Nuova chat".into()))
        }
        "PULISCI" if arg.is_empty() => {
            dock.clear_history();
            Some((true, "Cronologia svuotata".into()))
        }
        "STOP" if arg.is_empty() => Some(if dock.busy() {
            dock.request_stop();
            (true, "Arresto l'agente".into())
        } else {
            (false, "L'agente non sta lavorando".into())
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
        let names = |s: &str| suggestions(s).into_iter().map(|i| COMMANDS[i].0).collect::<Vec<_>>();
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
    }
}
