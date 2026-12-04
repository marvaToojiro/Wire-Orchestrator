// SPDX-License-Identifier: GPL-2.0-or-later
//! The orchestrator's kit: the team of read-only sub agents an analysis is split between, the
//! skills (methods) and the commands (`/riassunto`…), written for Wire Orchestrator Agent and
//! its `wire_*` tools.
//!
//! - Claude Code (through its ACP program) gets the sub agents as the SDK's `agents` option and
//!   the skills and commands as a plugin (`wire:<nome>`, `/wire:<nome>`) in `_meta`;
//! - any other agent, and the in-app orchestrator, get the same team as text in the instructions.

use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub const PLUGIN: &str = "wire";

/// The read-only tools a sub agent may use (no filter shown, no marks, no capture, no files).
pub const READ_TOOLS: [&str; 10] = ["wire_status", "wire_packets", "wire_packet", "wire_follow_stream", "wire_conversations", "wire_endpoints", "wire_protocol_hierarchy", "wire_expert_info", "wire_names", "wire_io"];

const TEAM_RULES: &str = "Regole della squadra:
- Lavori per l'orchestratore di Wire Orchestrator Agent, su una cattura che la persona può legittimamente osservare.
- Solo lettura: per guardare un sottoinsieme usa wire_packets con il suo filtro (non cambia la finestra). Non applicare filtri alla finestra, non segnare pacchetti, non avviare o fermare catture: lo fa l'orchestratore.
- Ogni affermazione ha la sua prova: numeri dei pacchetti, il filtro che li mostra, i campi che contano. Distingui ciò che vedi da ciò che deduci.
- Password, token e cookie sono già nascosti: non cercare di ricostruirli.
- Restituisci un risultato breve e ordinato: cosa hai trovato, le prove (filtro e numeri dei pacchetti), cosa resta incerto, quali pacchetti l'orchestratore dovrebbe segnare.";

pub struct Agent {
    pub name: &'static str,
    pub description: &'static str,
    pub role: &'static str,
}

/// The team.
pub const AGENTS: &[Agent] = &[
    Agent {
        name: "wire-inventario",
        description: "Fa l'inventario di una cattura: protocolli, host, conversazioni, nomi e andamento nel tempo. Da usare per primo su una cattura nuova.",
        role: "Sei l'inventarista della squadra. Parti da wire_status, poi gerarchia dei protocolli, conversazioni, endpoint, nomi risolti e traffico nel tempo. Restituisci: quanti pacchetti e quanto tempo, i protocolli principali con le percentuali, i 5-10 host e le conversazioni più pesanti, i nomi dei server riconosciuti, eventuali picchi nel tempo.",
    },
    Agent {
        name: "wire-dns",
        description: "Analizza il DNS: domande, risposte, errori, server usati, domini insoliti.",
        role: "Sei lo specialista DNS della squadra. Guarda le domande e le risposte DNS (e mDNS/LLMNR se ci sono): quali server DNS vengono usati, i domini più chiesti, le risposte con errore (NXDOMAIN, SERVFAIL), i tempi di risposta, domini lunghi o casuali, molti sottodomini dello stesso dominio, risposte che puntano a indirizzi privati.",
    },
    Agent {
        name: "wire-web-tls",
        description: "Analizza il traffico web e cifrato: HTTP, nomi dei server TLS, versioni, traffico in chiaro.",
        role: "Sei lo specialista del traffico web della squadra. Guarda le richieste HTTP (metodi, host, risposte), gli handshake TLS (nome del server, versione, ALPN), QUIC se c'è. Indica i servizi raggiunti e le aziende quando le riconosci, il traffico in chiaro che dovrebbe essere cifrato, versioni vecchie del protocollo, errori ricorrenti.",
    },
    Agent {
        name: "wire-prestazioni",
        description: "Controlla la salute delle connessioni: ritrasmissioni, reset, finestre piene, ritardi.",
        role: "Sei lo specialista delle prestazioni della squadra. Parti dagli avvisi esperti, poi guarda le connessioni TCP con problemi (ritrasmissioni, duplicati, reset, finestra zero, connessioni rifiutate) e i ritardi tra domanda e risposta. Per ogni problema indica la conversazione, quanto pesa e la causa più probabile.",
    },
    Agent {
        name: "wire-anomalie",
        description: "Cerca segni di comportamento sospetto da difensore: scansioni, contatti regolari verso l'esterno, porte insolite, ARP strani.",
        role: "Sei l'analista difensivo della squadra. Cerca segni di comportamento anomalo dal punto di vista di chi difende la rete: un host che contatta molte porte o molti indirizzi in poco tempo, contatti regolari e ripetuti verso lo stesso indirizzo esterno, porte o protocolli insoliti, risposte ARP contraddittorie, nomi di dominio sospetti. Per ognuno spiega perché è anomalo, quanto sei sicuro e quali spiegazioni innocue restano possibili.",
    },
    Agent {
        name: "wire-relatore",
        description: "Mette insieme i risultati della squadra in un resoconto chiaro, con le prove.",
        role: "Sei il relatore della squadra. Ricevi i risultati degli altri e li ricontrolli con wire_packets dove serve. Scrivi un resoconto in italiano semplice: prima la risposta in due o tre frasi, poi i punti con le prove (filtro e numeri dei pacchetti), poi cosa resta aperto e cosa conviene guardare dopo.",
    },
];

pub struct Proc {
    pub name: &'static str,
    pub description: &'static str,
    pub body: &'static str,
}

/// The orchestrator's skills (methods it loads when the task matches).
pub const SKILLS: &[Proc] = &[
    Proc {
        name: "orchestrare-analisi",
        description: "Come dividere un'analisi di rete tra i sub agent di Wire Orchestrator Agent e riunire i risultati.",
        body: "Quando la richiesta tocca più aspetti della cattura:
1. wire_status per sapere cosa è aperto; se non c'è niente, chiedi alla persona un file o una cattura dal vivo.
2. Affida a wire-inventario il quadro generale.
3. Secondo la richiesta, affida in parallelo le parti indipendenti: wire-dns, wire-web-tls, wire-prestazioni, wire-anomalie. Dai a ciascuno il perimetro (host, intervallo, protocollo) e cosa deve restituire.
4. Riunisci i risultati, ricontrolla le prove più importanti, togli i doppioni.
5. Nella finestra: applica il filtro che mostra meglio il risultato e segna con wire_mark i pacchetti che lo provano.
6. Se serve un resoconto lungo, affidalo a wire-relatore.",
    },
    Proc {
        name: "prove-nei-pacchetti",
        description: "Come portare prove nell'analisi del traffico: filtri, numeri dei pacchetti, segni e incertezze.",
        body: "Ogni conclusione va provata:
- indica il filtro di visualizzazione che mostra i pacchetti e i loro numeri;
- cita i campi che contano (per esempio dns.qry.name, tls.handshake.extensions_server_name, tcp.analysis.flags);
- segna con wire_mark i pacchetti chiave con un commento breve;
- separa ciò che si vede da ciò che si deduce, e di' quando la cattura non basta per saperlo.",
    },
];

/// The orchestrator's commands (whole procedures, `/wire:<nome>`).
pub const COMMANDS: &[Proc] = &[
    Proc {
        name: "riassunto",
        description: "Riassunto completo della cattura aperta, con la squadra.",
        body: "Riassumi la cattura aperta in Wire Orchestrator Agent usando la squadra: wire-inventario per il quadro, poi wire-dns e wire-web-tls in parallelo. Riunisci, segna i pacchetti più importanti e lascia applicato il filtro più utile. Dettagli della persona: $ARGUMENTS",
    },
    Proc {
        name: "problemi",
        description: "Cerca problemi di rete (lentezza, errori, connessioni rifiutate) e le loro cause.",
        body: "Cerca i problemi di rete nella cattura aperta: affida a wire-prestazioni le connessioni e a wire-dns gli errori di risoluzione. Per ogni problema: dove, quanto pesa, causa probabile, pacchetti di prova. Dettagli della persona: $ARGUMENTS",
    },
    Proc {
        name: "controllo-difensivo",
        description: "Controllo difensivo della cattura: segni di comportamento anomalo sulla propria rete.",
        body: "Fai un controllo difensivo della cattura aperta (rete della persona o autorizzata): wire-inventario per il quadro, wire-anomalie per i segni sospetti, wire-dns per i domini. Riporta ogni segno con quanto sei sicuro e le spiegazioni innocue possibili; non trarre conclusioni oltre le prove. Dettagli della persona: $ARGUMENTS",
    },
    Proc {
        name: "resoconto",
        description: "Resoconto scritto dell'analisi, con prove, da consegnare.",
        body: "Prepara un resoconto dell'analisi fatta finora in questa conversazione: affidalo a wire-relatore con i risultati raccolti. Se manca qualcosa, prima completalo con la squadra. Dettagli della persona: $ARGUMENTS",
    },
];

/// Where the kit's plugin is written.
pub fn dir() -> PathBuf {
    crate::state::support_dir().join("kit").join(PLUGIN)
}

pub fn agent_prompt(a: &Agent) -> String {
    format!("{}\n\n{TEAM_RULES}", a.role)
}

fn write_if_changed(path: &Path, text: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return Ok(());
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path, text)
}

fn proc_file(p: &Proc, skill: bool) -> String {
    let name = if skill { format!("name: {}\n", p.name) } else { String::new() };
    format!("---\n{name}description: {}\n---\n\n{}\n", p.description, p.body.trim())
}

/// Write the plugin (only files that changed). Returns its folder.
pub fn install_in(root: &Path) -> std::io::Result<PathBuf> {
    let manifest = json!({"name": PLUGIN, "version": crate::state::VERSION, "description": "Kit dell'orchestratore di Wire Orchestrator Agent: skill e comandi per l'analisi del traffico.", "author": {"name": "Wire Orchestrator Agent"}});
    write_if_changed(&root.join(".claude-plugin/plugin.json"), &serde_json::to_string_pretty(&manifest).unwrap_or_default())?;
    for s in SKILLS {
        write_if_changed(&root.join("skills").join(s.name).join("SKILL.md"), &proc_file(s, true))?;
    }
    for c in COMMANDS {
        write_if_changed(&root.join("commands").join(format!("{}.md", c.name)), &proc_file(c, false))?;
    }
    Ok(root.to_path_buf())
}

/// The sub agents as the Agent SDK's `agents` option.
pub fn agents_value() -> Value {
    let tools: Vec<String> = READ_TOOLS.iter().map(|t| format!("mcp__{PLUGIN}__{t}")).collect();
    let mut m = Map::new();
    for a in AGENTS {
        m.insert(a.name.to_owned(), json!({"description": a.description, "prompt": agent_prompt(a), "tools": tools}));
    }
    Value::Object(m)
}

/// The `_meta` of `session/new` for Claude Code's ACP program: the team and the plugin.
pub fn claude_meta() -> Option<Value> {
    let plugin = install_in(&dir()).ok()?;
    Some(json!({"claudeCode": {"options": {"agents": agents_value(), "plugins": [{"type": "local", "path": plugin}]}}}))
}

/// What the orchestrator's instructions say about its kit. `loaded`: the agent has the team and
/// the plugin loaded (Claude Code); otherwise it is told to follow the roles itself.
pub fn instructions(loaded: bool) -> String {
    let mut s = String::from("\n\nLa tua squadra (kit di Wire Orchestrator Agent, sempre disponibile)\n");
    if loaded {
        s.push_str("- Sub agent, da chiamare con lo strumento Agent (Task nelle versioni precedenti), subagent_type = il nome; leggono soltanto e ti restituiscono prove:\n");
    } else {
        s.push_str("- Il tuo ambiente non ha i sub agent di Wire Orchestrator Agent: quando il lavoro si divide, segui tu questi ruoli uno alla volta:\n");
    }
    for a in AGENTS {
        s.push_str(&format!("  · {}: {}\n", a.name, a.description));
    }
    if loaded {
        s.push_str(&format!("- Skill: {}. Comandi: {}.\n", SKILLS.iter().map(|p| format!("{PLUGIN}:{}", p.name)).collect::<Vec<_>>().join(", "), COMMANDS.iter().map(|p| format!("/{PLUGIN}:{}", p.name)).collect::<Vec<_>>().join(", ")));
    } else {
        for p in SKILLS {
            s.push_str(&format!("- Metodo «{}»: {}\n", p.name, p.body.replace('\n', " ")));
        }
    }
    s.push_str("- Tu orchestri: dividi, affida, riunisci. Il filtro mostrato nella finestra, i segni, le catture e i salvataggi restano a te.\n");
    s
}

/// The same kit for the orchestrator that runs inside the app: the team is reached with the
/// `squadra` tool, the plan with `piano`.
pub fn instructions_in_app() -> String {
    let mut s = String::from("\n\nLa tua squadra (kit di Wire Orchestrator Agent, sempre disponibile)\n");
    s.push_str("- Affidi una parte con lo strumento squadra (agente = il nome, compito = perimetro e cosa restituire). Ogni sub agent lavora da solo con gli strumenti di sola lettura e ti restituisce le prove; più chiamate a squadra nella stessa risposta lavorano in parallelo:\n");
    for a in AGENTS {
        s.push_str(&format!("  · {}: {}\n", a.name, a.description));
    }
    for p in SKILLS {
        s.push_str(&format!("- Metodo «{}»: {}\n", p.name, p.body.replace('\n', " ")));
    }
    s.push_str("- Il piano si scrive con lo strumento piano (tutti i passi, ciascuno con il suo stato) e si aggiorna man mano.\n");
    s.push_str(&format!("- La persona può scrivere i comandi {}: ti arrivano già come richiesta completa.\n", COMMANDS.iter().map(|p| format!("/{}", p.name)).collect::<Vec<_>>().join(", ")));
    s.push_str("- Tu orchestri: dividi, affida, riunisci. Il filtro mostrato nella finestra, i segni, le catture e i salvataggi restano a te.\n");
    s
}

/// A `/comando argomenti` of the kit, expanded into its whole request; None when it isn't one.
pub fn expand_command(text: &str) -> Option<String> {
    let rest = text.trim().strip_prefix('/')?;
    let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let name = name.strip_prefix("wire:").unwrap_or(name);
    let c = COMMANDS.iter().find(|c| c.name.eq_ignore_ascii_case(name))?;
    let args = args.trim();
    Some(c.body.replace("$ARGUMENTS", if args.is_empty() { "nessuno" } else { args }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_team_reads_only_and_has_unique_names() {
        let v = agents_value();
        let m = v.as_object().unwrap();
        assert_eq!(m.len(), AGENTS.len());
        for (name, a) in m {
            let tools: Vec<&str> = a["tools"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
            assert!(tools.contains(&"mcp__wire__wire_packets"), "{name}");
            assert!(!tools.iter().any(|t| t.ends_with("wire_filter") || t.ends_with("wire_mark") || t.contains("capture") || t.ends_with("save_file")), "{name}");
            assert!(a["prompt"].as_str().unwrap().contains("Solo lettura"));
        }
        let mut seen = std::collections::HashSet::new();
        for p in SKILLS.iter().chain(COMMANDS) {
            assert!(seen.insert(p.name), "{}", p.name);
        }
        assert!(COMMANDS.iter().all(|c| c.body.contains("$ARGUMENTS")));
    }

    #[test]
    fn the_plugin_is_written_and_instructions_name_the_team() {
        let base = std::env::temp_dir().join(format!("woa-kit-{}", std::process::id()));
        let dir = install_in(&base).unwrap();
        assert!(dir.join(".claude-plugin/plugin.json").is_file());
        assert!(dir.join("skills/orchestrare-analisi/SKILL.md").is_file());
        assert!(dir.join("commands/riassunto.md").is_file());
        let loaded = instructions(true);
        assert!(loaded.contains("Task") && loaded.contains("wire-dns") && loaded.contains("/wire:riassunto"));
        let plain = instructions(false);
        assert!(plain.contains("segui tu questi ruoli") && plain.contains("wire-anomalie"));
        let in_app = instructions_in_app();
        assert!(in_app.contains("strumento squadra") && in_app.contains("strumento piano") && in_app.contains("/riassunto"));
    }

    #[test]
    fn kit_commands_expand() {
        let r = expand_command("/riassunto solo il DNS").unwrap();
        assert!(r.contains("wire-inventario") && r.ends_with("solo il DNS"));
        assert!(expand_command("/wire:problemi").unwrap().ends_with("nessuno"));
        assert!(expand_command("/sconosciuto").is_none() && expand_command("riassunto").is_none());
    }
}
