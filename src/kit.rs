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
pub const READ_TOOLS: [&str; 13] = ["wire_status", "wire_packets", "wire_packet", "wire_follow_stream", "wire_conversations", "wire_endpoints", "wire_protocol_hierarchy", "wire_expert_info", "wire_names", "wire_io", "wire_fields", "wire_stats", "wire_skill"];

const TEAM_RULES: &str = "Regole della squadra:
- Lavori per l'orchestratore di Wire Orchestrator Agent, su una cattura che la persona può legittimamente osservare.
- Solo lettura: per guardare un sottoinsieme usa wire_packets con il suo filtro (non cambia la finestra); per contare e confrontare usa wire_fields (anche con group) e wire_stats. Non applicare filtri alla finestra, non segnare pacchetti, non avviare o fermare catture: lo fa l'orchestratore.
- Ogni affermazione ha la sua prova: numeri dei pacchetti, il filtro che li mostra, i campi che contano. Distingui ciò che vedi da ciò che deduci.
- Password, token e cookie sono già nascosti: non cercare di ricostruirli.
- Restituisci un risultato breve e ordinato: cosa hai trovato, le prove (filtro e numeri dei pacchetti), cosa resta incerto, quali pacchetti l'orchestratore dovrebbe segnare.";

pub struct Agent {
    pub name: &'static str,
    pub description: &'static str,
    pub role: &'static str,
    /// The skills of its trade, loaded with wire_skill before working.
    pub skills: &'static [&'static str],
}

/// The team.
pub const AGENTS: &[Agent] = &[
    Agent {
        name: "wire-inventario",
        description: "Fa l'inventario di una cattura: protocolli, host, conversazioni, nomi e andamento nel tempo. Da usare per primo su una cattura nuova.",
        role: "Sei l'inventarista della squadra. Parti da wire_status, poi gerarchia dei protocolli, conversazioni, endpoint, nomi risolti e traffico nel tempo. Restituisci: quanti pacchetti e quanto tempo, i protocolli principali con le percentuali, i 5-10 host e le conversazioni più pesanti, i nomi dei server riconosciuti, eventuali picchi nel tempo.",
        skills: &["primo-inquadramento", "chi-parla-di-piu"],
    },
    Agent {
        name: "wire-dns",
        description: "Analizza il DNS: domande, risposte, errori, server usati, domini insoliti.",
        role: "Sei lo specialista DNS della squadra. Guarda le domande e le risposte DNS (e mDNS/LLMNR se ci sono): quali server DNS vengono usati, i domini più chiesti, le risposte con errore (NXDOMAIN, SERVFAIL), i tempi di risposta, domini lunghi o casuali, molti sottodomini dello stesso dominio, risposte che puntano a indirizzi privati.",
        skills: &["guasti-dns", "tunnel-dns"],
    },
    Agent {
        name: "wire-web-tls",
        description: "Analizza il traffico web e cifrato: HTTP, nomi dei server TLS, versioni, traffico in chiaro.",
        role: "Sei lo specialista del traffico web della squadra. Guarda le richieste HTTP (metodi, host, risposte), gli handshake TLS (nome del server, versione, ALPN), QUIC se c'è. Indica i servizi raggiunti e le aziende quando le riconosci, il traffico in chiaro che dovrebbe essere cifrato, versioni vecchie del protocollo, errori ricorrenti.",
        skills: &["http", "handshake-tls", "impronte-tls", "quic-e-http3", "decifrare-tls"],
    },
    Agent {
        name: "wire-prestazioni",
        description: "Controlla la salute delle connessioni: ritrasmissioni, reset, finestre piene, ritardi.",
        role: "Sei lo specialista delle prestazioni della squadra. Parti dagli avvisi esperti, poi guarda le connessioni TCP con problemi (ritrasmissioni, duplicati, reset, finestra zero, connessioni rifiutate) e i ritardi tra domanda e risposta. Per ogni problema indica la conversazione, quanto pesa e la causa più probabile.",
        skills: &["handshake-tcp", "ritrasmissioni-tcp", "finestra-zero", "rete-o-applicazione", "tempi-e-delta", "mtu-e-frammentazione"],
    },
    Agent {
        name: "wire-anomalie",
        description: "Cerca segni di comportamento sospetto da difensore: scansioni, contatti regolari verso l'esterno, porte insolite, ARP strani.",
        role: "Sei l'analista difensivo della squadra. Cerca segni di comportamento anomalo dal punto di vista di chi difende la rete: un host che contatta molte porte o molti indirizzi in poco tempo, contatti regolari e ripetuti verso lo stesso indirizzo esterno, porte o protocolli insoliti, risposte ARP contraddittorie, nomi di dominio sospetti. Per ognuno spiega perché è anomalo, quanto sei sicuro e quali spiegazioni innocue restano possibili.",
        skills: &["scansioni-di-porte", "beaconing", "tunnel-dns", "movimento-laterale", "credenziali-in-chiaro", "esfiltrazione-dati", "triage-malware", "arp"],
    },
    Agent {
        name: "wire-relatore",
        description: "Mette insieme i risultati della squadra in un resoconto chiaro, con le prove.",
        role: "Sei il relatore della squadra. Ricevi i risultati degli altri e li ricontrolli con wire_packets dove serve. Scrivi un resoconto in italiano semplice: prima la risposta in due o tre frasi, poi i punti con le prove (filtro e numeri dei pacchetti), poi cosa resta aperto e cosa conviene guardare dopo.",
        skills: &["prove-nei-pacchetti", "linea-temporale"],
    },
];

include!(concat!(env!("OUT_DIR"), "/kit_files.rs"));

/// A skill or a command of the kit: a file of the repository (`skills/<name>/SKILL.md`,
/// `commands/<name>.md`) embedded at build time.
pub struct Proc {
    pub name: &'static str,
    pub description: &'static str,
    /// The text after the front matter.
    pub body: &'static str,
    /// The whole file, as it is written into the plugin.
    pub text: &'static str,
}

fn parse(name: &'static str, text: &'static str) -> Proc {
    let (head, body) = match text.strip_prefix("---").and_then(|r| r.split_once("\n---")) {
        Some((h, b)) => (h, b.trim_start_matches('-').trim()),
        None => ("", text.trim()),
    };
    let description = head.lines().find_map(|l| l.strip_prefix("description:")).map(|d| d.trim().trim_matches(|c| c == '"' || c == '\'')).unwrap_or("");
    Proc { name, description, body, text }
}

/// The skills: methods of analysis the agent loads when the task matches (wire_skill).
pub fn skills() -> &'static [Proc] {
    static S: std::sync::OnceLock<Vec<Proc>> = std::sync::OnceLock::new();
    S.get_or_init(|| SKILL_FILES.iter().map(|(n, t)| parse(n, t)).collect())
}

/// The orchestrator's commands (whole procedures, `/wire:<nome>`).
pub fn commands() -> &'static [Proc] {
    static C: std::sync::OnceLock<Vec<Proc>> = std::sync::OnceLock::new();
    C.get_or_init(|| COMMAND_FILES.iter().map(|(n, t)| parse(n, t)).collect())
}

/// A skill's text for the model: the method without its list of sources.
pub fn skill_text(name: &str) -> Option<String> {
    let wanted = name.trim().trim_start_matches("wire:").to_ascii_lowercase();
    let p = skills().iter().find(|p| p.name == wanted)?;
    let body = p.body.split("\n## Fonti").next().unwrap_or(p.body).trim_end();
    Some(format!("# {}\n{}\n\n{body}\n", p.name, p.description))
}

/// The list of skills, one line each.
pub fn skill_list() -> String {
    skills().iter().map(|p| format!("- {}: {}\n", p.name, p.description)).collect()
}

/// Where the kit's plugin is written.
pub fn dir() -> PathBuf {
    crate::state::support_dir().join("kit").join(PLUGIN)
}

pub fn agent_prompt(a: &Agent) -> String {
    format!("{}\n\nSkill del tuo mestiere: {}. Prima di cominciare carica con wire_skill {{name}} quella che corrisponde al compito e seguila (wire_skill senza argomenti le elenca tutte).\n\n{TEAM_RULES}", a.role, a.skills.join(", "))
}

/// A sub agent as a file of the repository's plugin (`agents/<name>.md`): any agent that loads
/// the repository as a plugin gets the same team the panel gives its own agent.
pub fn agent_file(a: &Agent) -> String {
    format!("---\nname: {}\ndescription: \"{}\"\n---\n\n{}\n", a.name, a.description.replace('"', "'"), agent_prompt(a))
}

pub fn write_if_changed(path: &Path, text: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return Ok(());
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path, text)
}

/// Write the plugin (only files that changed). Returns its folder.
pub fn install_in(root: &Path) -> std::io::Result<PathBuf> {
    let manifest = json!({"name": PLUGIN, "version": crate::state::VERSION, "description": "Kit dell'orchestratore di Wire Orchestrator Agent: skill e comandi per l'analisi del traffico.", "author": {"name": "Wire Orchestrator Agent"}});
    write_if_changed(&root.join(".claude-plugin/plugin.json"), &serde_json::to_string_pretty(&manifest).unwrap_or_default())?;
    for s in skills() {
        write_if_changed(&root.join("skills").join(s.name).join("SKILL.md"), s.text)?;
    }
    for c in commands() {
        write_if_changed(&root.join("commands").join(format!("{}.md", c.name)), c.text)?;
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
        s.push_str(&format!("- Comandi: {}.\n", commands().iter().map(|p| format!("/{PLUGIN}:{}", p.name)).collect::<Vec<_>>().join(", ")));
    }
    s.push_str(&skills_note());
    s.push_str("- Tu orchestri: dividi, affida, riunisci. Il filtro mostrato nella finestra, i segni, le catture e i salvataggi restano a te.\n");
    s
}

/// What the instructions say about the skills: only the list; a skill's text is loaded with
/// wire_skill when the task matches, so the instructions stay short however many there are.
fn skills_note() -> String {
    let mut s = String::from("- Skill (metodi di analisi già pronti, ognuno con procedura, filtri e falsi positivi). Quando la richiesta corrisponde a una di queste, PRIMA di analizzare carica il suo testo con wire_skill {name} e seguilo; se ne servono due, caricale entrambe:\n");
    for p in skills() {
        s.push_str(&format!("  · {}: {}\n", p.name, p.description));
    }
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
    s.push_str(&skills_note());
    s.push_str("- Il piano si scrive con lo strumento piano (tutti i passi, ciascuno con il suo stato) e si aggiorna man mano.\n");
    s.push_str(&format!("- La persona può scrivere i comandi {}: ti arrivano già come richiesta completa.\n", commands().iter().map(|p| format!("/{}", p.name)).collect::<Vec<_>>().join(", ")));
    s.push_str("- Tu orchestri: dividi, affida, riunisci. Il filtro mostrato nella finestra, i segni, le catture e i salvataggi restano a te.\n");
    s
}

/// A `/comando argomenti` of the kit, expanded into its whole request; None when it isn't one.
pub fn expand_command(text: &str) -> Option<String> {
    let rest = text.trim().strip_prefix('/')?;
    let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let name = name.strip_prefix("wire:").unwrap_or(name);
    let c = commands().iter().find(|c| c.name.eq_ignore_ascii_case(name))?;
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
        for a in AGENTS {
            for s in a.skills {
                assert!(skills().iter().any(|p| p.name == *s), "{}: skill {s}", a.name);
            }
        }
        let mut seen = std::collections::HashSet::new();
        for p in skills().iter().chain(commands()) {
            assert!(seen.insert(p.name), "{}", p.name);
        }
        assert!(commands().iter().all(|c| c.body.contains("$ARGUMENTS")));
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

    /// The repository's `agents/` folder is the team, word for word (WOA_WRITE=1 rewrites it).
    #[test]
    fn the_repository_plugin_carries_the_same_team() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for a in AGENTS {
            let path = root.join("agents").join(format!("{}.md", a.name));
            if std::env::var_os("WOA_WRITE").is_some() {
                write_if_changed(&path, &agent_file(a)).unwrap();
            }
            assert_eq!(std::fs::read_to_string(&path).unwrap_or_default(), agent_file(a), "{} (riscrivi con WOA_WRITE=1 cargo test)", path.display());
        }
        let manifest: Value = serde_json::from_str(&std::fs::read_to_string(root.join(".claude-plugin/plugin.json")).unwrap()).unwrap();
        assert_eq!(manifest["name"], PLUGIN);
        assert_eq!(manifest["version"], crate::state::VERSION);
        assert!(root.join(".mcp.json").is_file() && root.join("skills/prove-nei-pacchetti/SKILL.md").is_file());
    }

    /// The spans between grave accents of a text.
    fn code_spans(text: &str) -> Vec<&str> {
        text.split('`').skip(1).step_by(2).filter(|s| !s.contains('\n')).collect()
    }

    /// The string values of `key: "..."` in a tool call written in a skill (`\"` kept inside).
    fn string_args<'a>(call: &'a str, key: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = call;
        let pat = format!("{key}: \"");
        while let Some(p) = rest.find(&pat) {
            let from = &rest[p + pat.len()..];
            let mut end = 0;
            let b = from.as_bytes();
            while end < b.len() && b[end] != b'"' {
                end += if b[end] == b'\\' { 2 } else { 1 };
            }
            let end = end.min(from.len());
            out.push(from[..end].replace("\\\"", "\""));
            rest = &from[end..];
        }
        let _: &'a str = call;
        out
    }

    fn looks_like_filter(s: &str) -> bool {
        if s.is_empty() || !s.bytes().any(|c| c.is_ascii_lowercase()) || !s.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '!' || c == '(' || c == '_') || s.contains("tcpflags") {
            return false;
        }
        let field = s.contains('.') && !s.starts_with('.') && !s.ends_with('.') && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-')) && s.bytes().any(|c| c.is_ascii_lowercase()) && ![".md", ".pcapng", ".pcap", ".ico", ".ini", ".exe", ".dll", ".txt", ".zip", ".js", ".php", ".html", ".log", ".json", ".com", ".org", ".net", ".local"].iter().any(|x| s.ends_with(x));
        field || ["==", "!=", ">=", "<=", " > ", " < ", "&&", "||", " contains ", " matches ", " in {", " and ", " or "].iter().any(|op| s.contains(op))
    }

    /// A value of the right kind for a placeholder, from the field compared just before it.
    fn sample_for(before: &str) -> &'static str {
        let field = before.trim_end().trim_end_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.').rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.')).next().unwrap_or("").to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| field.contains(w));
        if before.trim_end().ends_with('"') || has(&["name", "host", "uri", "agent", "sni", "ssid", "method"]) {
            "esempio"
        } else if has(&["ipv6", "icmpv6.nd"]) || field == "dns.aaaa" {
            "fe80::1"
        } else if field.starts_with("eth.") || has(&["wlan.sa", "wlan.da", "wlan.ta", "wlan.ra", "wlan.addr", "bssid", "hw_mac", "hw.mac", "src.hw", "dst.hw"]) {
            "00:11:22:33:44:55"
        } else if field.starts_with("ip.") || field == "dns.a" || has(&["addr", "ip.src", "ip.dst", "proto_ipv4", "dhcp.ip"]) {
            "10.0.0.1"
        } else {
            "1"
        }
    }

    /// A filter with its placeholders (`<host>`, or a lone capital letter such as N) replaced
    /// by a value of the right kind.
    fn filled(filter: &str) -> Vec<String> {
        let chars: Vec<char> = filter.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        let mut in_str = false;
        while i < chars.len() {
            let c = chars[i];
            if c == '"' && (i == 0 || chars[i - 1] != '\\') {
                in_str = !in_str;
            }
            if c == '<' {
                if let Some(len) = chars[i + 1..].iter().position(|x| *x == '>') {
                    let inner: String = chars[i + 1..i + 1 + len].iter().collect();
                    if len > 0 && inner.chars().all(|x| x.is_alphanumeric() || matches!(x, ' ' | '-' | '_' | '\'' | '.')) && inner.chars().any(char::is_alphabetic) {
                        let v = if in_str { "esempio" } else { sample_for(&out) };
                        out.push_str(v);
                        i += len + 2;
                        continue;
                    }
                }
            }
            let alone = !in_str && c.is_ascii_uppercase() && (i == 0 || !(chars[i - 1].is_ascii_alphanumeric() || matches!(chars[i - 1], '.' | '_' | '-' | '"'))) && (i + 1 == chars.len() || !(chars[i + 1].is_ascii_alphanumeric() || matches!(chars[i + 1], '.' | '_' | '-' | '"')));
            if alone {
                let v = sample_for(&out);
                out.push_str(v);
            } else {
                out.push(c);
            }
            i += 1;
        }
        vec![out]
    }

    /// Every skill is a well-formed file, names only tools, arguments and statistics that exist,
    /// and every display filter and field it gives is accepted by the installed Wireshark.
    #[test]
    fn skills_name_real_tools_and_valid_filters() {
        let list = crate::tools::tool_list();
        let tools: std::collections::HashMap<&str, Vec<&str>> = list.as_array().unwrap().iter().map(|t| (t["name"].as_str().unwrap(), t["inputSchema"]["properties"].as_object().map(|o| o.keys().map(String::as_str).collect()).unwrap_or_default())).collect();
        let mut filters: std::collections::BTreeMap<String, &str> = std::collections::BTreeMap::new();
        let mut errors: Vec<String> = Vec::new();
        assert!(skills().len() >= 2);
        for p in skills() {
            let mut bad = |what: String| errors.push(format!("{}: {what}", p.name));
            if !p.text.starts_with(&format!("---\nname: {}\ndescription: ", p.name)) {
                bad("il file deve cominciare con name (uguale alla cartella) e description".into());
            }
            if p.description.is_empty() || p.description.chars().count() > 1024 || p.name.len() > 64 || !p.name.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') {
                bad("nome o descrizione fuori formato".into());
            }
            let raw = p.text.lines().find_map(|l| l.strip_prefix("description: ")).unwrap_or("");
            if raw.contains(": ") && !raw.starts_with('"') {
                bad("la descrizione contiene «: » e va tra virgolette".into());
            }
            // Any word that looks like a tool is one.
            for (i, _) in p.text.match_indices("wire_") {
                let name: String = p.text[i..].chars().take_while(|c| c.is_ascii_lowercase() || *c == '_').collect();
                let name = name.trim_end_matches('_');
                if !tools.contains_key(name) && name != "wire_capture_start/stop" && !(name == "wire_capture" && p.text[i..].starts_with("wire_capture_start/stop")) {
                    bad(format!("strumento che non esiste: {name}"));
                }
            }
            for span in code_spans(p.body) {
                if let Some(call) = span.strip_prefix("wire_") {
                    let name = format!("wire_{}", call.split([' ', '{']).next().unwrap_or(""));
                    let Some(props) = tools.get(name.as_str()) else { continue };
                    // The argument names: words followed by a colon, outside strings.
                    let mut in_str = false;
                    let mut prev = '\0';
                    let mut word = String::new();
                    for c in call.chars() {
                        if c == '"' && prev != '\\' {
                            in_str = !in_str;
                        }
                        if !in_str {
                            if c.is_ascii_alphabetic() || c == '_' {
                                word.push(c);
                            } else {
                                if c == ':' && !word.is_empty() && !props.contains(&word.as_str()) {
                                    bad(format!("{name} non ha l'argomento «{word}»"));
                                }
                                word.clear();
                            }
                        }
                        prev = c;
                    }
                    for f in string_args(span, "filter") {
                        filters.insert(f, p.name);
                    }
                    for k in string_args(span, "kind") {
                        if name == "wire_stats" && !crate::tools::STATS.iter().any(|x| x.0 == k) {
                            bad(format!("wire_stats non ha la statistica «{k}»"));
                        }
                    }
                    if let Some(a) = span.find("fields: [") {
                        let inner = span[a + 9..].split(']').next().unwrap_or("");
                        let names: Vec<&str> = inner.split(',').map(|x| x.trim().trim_matches('"')).filter(|x| !x.is_empty()).collect();
                        if names.len() > 8 {
                            bad(format!("wire_fields con {} campi (al massimo 8)", names.len()));
                        }
                        for n in names {
                            filters.insert(n.to_owned(), p.name);
                        }
                    }
                } else if looks_like_filter(span) {
                    filters.insert(span.to_owned(), p.name);
                }
            }
        }
        // The filters, checked by the installed Wireshark (several at a time).
        // A field may exist in one series only (the skill says so): valid in any installed one.
        let mut installed: Vec<crate::tshark::Tools> = crate::state::Shared::new(true).tools().into_iter().collect();
        for dir in ["/Applications/Wireshark.app/Contents/MacOS", "/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] {
            if let Ok(t) = crate::tshark::locate(Some(std::path::Path::new(dir))) {
                if !installed.iter().any(|x| x.tshark == t.tshark) {
                    installed.push(t);
                }
            }
        }
        // Fields a skill declares as existing in one series only («Solo 5.0: …», «Solo 4.6: …»):
        // with a single Wireshark installed, the other series' fields can't be checked.
        let one_series: std::collections::HashSet<&str> = skills().iter().flat_map(|p| p.text.lines().filter(|l| l.contains("Solo 5.0") || l.contains("Solo 4.6")).flat_map(|l| l.split('`').skip(1).step_by(2))).collect();
        // How many different versions are installed (the same tshark can be reached by two paths).
        let series = installed.iter().map(|t| t.version.as_str()).collect::<std::collections::HashSet<_>>().len();
        if !installed.is_empty() {
            let all: Vec<(String, &str)> = filters.into_iter().collect();
            let wrong = std::sync::Mutex::new(Vec::new());
            let next = std::sync::atomic::AtomicUsize::new(0);
            std::thread::scope(|sc| {
                for _ in 0..8 {
                    sc.spawn(|| loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        let Some((f, skill)) = all.get(i) else { break };
                        let tries = filled(f);
                        if !f.bytes().any(|c| c.is_ascii_lowercase()) {
                            continue;
                        }
                        if let Some(e) = tries.iter().flat_map(|t| installed.iter().map(move |ws| ws.validate_filter(t).err())).reduce(|a, b| a.and(b)).flatten() {
                            if series < 2 && one_series.contains(f.as_str()) {
                                continue;
                            }
                            wrong.lock().unwrap().push(format!("{skill}: filtro o campo non valido «{f}» ({})", e.lines().next().unwrap_or("")));
                        }
                    });
                }
            });
            errors.extend(wrong.into_inner().unwrap());
        }
        errors.sort();
        assert!(errors.is_empty(), "{} problemi nelle skill:\n{}", errors.len(), errors.join("\n"));
    }

    #[test]
    fn kit_commands_expand() {
        let r = expand_command("/riassunto solo il DNS").unwrap();
        assert!(r.contains("wire-inventario") && r.ends_with("solo il DNS"));
        assert!(expand_command("/wire:problemi").unwrap().ends_with("nessuno"));
        assert!(expand_command("/sconosciuto").is_none() && expand_command("riassunto").is_none());
    }
}
