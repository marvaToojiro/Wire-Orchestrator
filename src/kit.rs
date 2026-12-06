// SPDX-License-Identifier: GPL-2.0-or-later
//! The orchestrator's kit: the team of read-only sub agents an analysis is split between, the
//! skills (methods) and the commands (`/summary`…), written for Wire Orchestrator Agent and
//! its `wire_*` tools.
//!
//! - Claude Code (through its ACP program) gets the sub agents as the SDK's `agents` option and
//!   the skills and commands as a plugin (`wire:<name>`, `/wire:<name>`) in `_meta`;
//! - any other agent, and the in-app orchestrator, get the same team as text in the instructions.

use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub const PLUGIN: &str = "wire";

/// The read-only tools a sub agent may use (no filter shown, no marks, no capture, no files).
pub const READ_TOOLS: [&str; 13] = ["wire_status", "wire_packets", "wire_packet", "wire_follow_stream", "wire_conversations", "wire_endpoints", "wire_protocol_hierarchy", "wire_expert_info", "wire_names", "wire_io", "wire_fields", "wire_stats", "wire_skill"];

const TEAM_RULES: &str = "Team rules:
- You work for the orchestrator of Wire Orchestrator Agent, on a capture the person may legitimately observe.
- Read only: to look at a subset use wire_packets with its own filter (it does not change the window); to count and compare use wire_fields (also with group) and wire_stats. Do not apply filters to the window, do not mark packets, do not start or stop captures: the orchestrator does that.
- Every statement has its evidence: packet numbers, the filter that shows them, the fields that matter. Tell what you see from what you deduce.
- Passwords, tokens and cookies are already hidden: do not try to reconstruct them.
- Return a short, ordered result: what you found, the evidence (filter and packet numbers), what stays uncertain, which packets the orchestrator should mark.
- Write in the language the orchestrator's task is written in.";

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
        name: "wire-inventory",
        description: "Takes the inventory of a capture: protocols, hosts, conversations, names and traffic over time. To be used first on a new capture.",
        role: "You are the team's inventory taker. Start from wire_status, then protocol hierarchy, conversations, endpoints, resolved names and traffic over time. Return: how many packets and how much time, the main protocols with their percentages, the 5-10 heaviest hosts and conversations, the names of the servers recognised, any peaks over time.",
        skills: &["first-look", "top-talkers"],
    },
    Agent {
        name: "wire-dns",
        description: "Analyses DNS: queries, responses, errors, servers used, unusual domains.",
        role: "You are the team's DNS specialist. Look at the DNS queries and responses (and mDNS/LLMNR if present): which DNS servers are used, the most requested domains, the responses with an error (NXDOMAIN, SERVFAIL), the response times, long or random domains, many subdomains of the same domain, responses pointing to private addresses.",
        skills: &["dns-failures", "dns-tunnelling"],
    },
    Agent {
        name: "wire-web-tls",
        description: "Analyses web and encrypted traffic: HTTP, TLS server names, versions, clear-text traffic.",
        role: "You are the team's web traffic specialist. Look at the HTTP requests (methods, hosts, responses), the TLS handshakes (server name, version, ALPN), QUIC if present. Name the services reached and the companies when you recognise them, the clear-text traffic that should be encrypted, old protocol versions, recurring errors.",
        skills: &["http", "tls-handshake", "tls-fingerprints", "quic-and-http3", "decrypting-tls"],
    },
    Agent {
        name: "wire-performance",
        description: "Checks the health of the connections: retransmissions, resets, full windows, delays.",
        role: "You are the team's performance specialist. Start from the expert notes, then look at the TCP connections with problems (retransmissions, duplicates, resets, zero window, refused connections) and at the delays between request and response. For each problem give the conversation, how much it weighs and the most likely cause.",
        skills: &["tcp-handshake", "tcp-retransmissions", "zero-window", "network-or-application", "timing-and-deltas", "mtu-and-fragmentation"],
    },
    Agent {
        name: "wire-anomalies",
        description: "Looks for signs of suspicious behaviour as a defender: scans, regular contacts towards the outside, unusual ports, odd ARP.",
        role: "You are the team's defensive analyst. Look for signs of anomalous behaviour from the point of view of whoever defends the network: a host contacting many ports or many addresses in a short time, regular and repeated contacts towards the same external address, unusual ports or protocols, contradictory ARP replies, suspicious domain names. For each one explain why it is anomalous, how sure you are and which harmless explanations remain possible.",
        skills: &["port-scans", "beaconing", "dns-tunnelling", "lateral-movement", "cleartext-credentials", "data-exfiltration", "malware-triage", "arp"],
    },
    Agent {
        name: "wire-reporter",
        description: "Puts the team's results together in a clear report, with the evidence.",
        role: "You are the team's reporter. You receive the others' results and recheck them with wire_packets where needed. Write a report in plain words: first the answer in two or three sentences, then the points with their evidence (filter and packet numbers), then what stays open and what is worth looking at next.",
        skills: &["packet-evidence", "timeline"],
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

/// The orchestrator's commands (whole procedures, `/wire:<name>`).
pub fn commands() -> &'static [Proc] {
    static C: std::sync::OnceLock<Vec<Proc>> = std::sync::OnceLock::new();
    C.get_or_init(|| COMMAND_FILES.iter().map(|(n, t)| parse(n, t)).collect())
}

/// A skill's text for the model: the method without its list of sources.
pub fn skill_text(name: &str) -> Option<String> {
    let wanted = name.trim().trim_start_matches("wire:").to_ascii_lowercase();
    let p = skills().iter().find(|p| p.name == wanted)?;
    let body = p.body.split("\n## Sources").next().unwrap_or(p.body).trim_end();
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
    format!("{}\n\nSkills of your trade: {}. Before starting load with wire_skill {{name}} the one that matches the task and follow it (wire_skill without arguments lists them all).\n\n{TEAM_RULES}", a.role, a.skills.join(", "))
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
    let manifest = json!({"name": PLUGIN, "version": crate::state::VERSION, "description": "The Wire Orchestrator Agent kit: skills and commands for traffic analysis.", "author": {"name": "Wire Orchestrator Agent"}});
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
    let mut s = String::from("\n\nYour team (the Wire Orchestrator Agent kit, always available)\n");
    if loaded {
        s.push_str("- Sub agents, to be called with the Agent tool (Task in earlier versions), subagent_type = the name; they only read and return evidence to you:\n");
    } else {
        s.push_str("- Your environment does not have the sub agents of Wire Orchestrator Agent: when the work splits, follow these roles yourself, one at a time:\n");
    }
    for a in AGENTS {
        s.push_str(&format!("  · {}: {}\n", a.name, a.description));
    }
    if loaded {
        s.push_str(&format!("- Commands: {}.\n", commands().iter().map(|p| format!("/{PLUGIN}:{}", p.name)).collect::<Vec<_>>().join(", ")));
    }
    s.push_str(&skills_note());
    s.push_str("- You orchestrate: split, hand out, bring together. The filter shown in the window, the marks, the captures and the saved files stay with you.\n");
    s
}

/// What the instructions say about the skills: only the list; a skill's text is loaded with
/// wire_skill when the task matches, so the instructions stay short however many there are.
fn skills_note() -> String {
    let mut s = String::from("- Skills (ready-made methods of analysis, each with procedure, filters and false positives). When the request matches one of these, BEFORE analysing load its text with wire_skill {name} and follow it; if two are needed, load both:\n");
    for p in skills() {
        s.push_str(&format!("  · {}: {}\n", p.name, p.description));
    }
    s
}

/// The same kit for the orchestrator that runs inside the app: the team is reached with the
/// `team` tool, the plan with `plan`.
pub fn instructions_in_app() -> String {
    let mut s = String::from("\n\nYour team (the Wire Orchestrator Agent kit, always available)\n");
    s.push_str("- You hand out a part with the team tool (agent = the name, task = scope and what to return). Each sub agent works alone with the read-only tools and returns the evidence to you; several team calls in the same answer run in parallel:\n");
    for a in AGENTS {
        s.push_str(&format!("  · {}: {}\n", a.name, a.description));
    }
    s.push_str(&skills_note());
    s.push_str("- The plan is written with the plan tool (all the steps, each with its status) and updated as you go.\n");
    s.push_str(&format!("- The person can type the commands {}: they reach you already as a complete request.\n", commands().iter().map(|p| format!("/{}", p.name)).collect::<Vec<_>>().join(", ")));
    s.push_str("- You orchestrate: split, hand out, bring together. The filter shown in the window, the marks, the captures and the saved files stay with you.\n");
    s
}

/// A `/command arguments` of the kit, expanded into its whole request; None when it isn't one.
pub fn expand_command(text: &str) -> Option<String> {
    let rest = text.trim().strip_prefix('/')?;
    let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let name = name.strip_prefix("wire:").unwrap_or(name);
    // The commands' earlier Italian names still work.
    let name = match name.to_ascii_lowercase().as_str() {
        "riassunto" => "summary",
        "problemi" => "problems",
        "controllo-difensivo" => "defensive-check",
        "resoconto" => "report",
        _ => name,
    };
    let c = commands().iter().find(|c| c.name.eq_ignore_ascii_case(name))?;
    let args = args.trim();
    Some(c.body.replace("$ARGUMENTS", if args.is_empty() { "none" } else { args }))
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
            assert!(a["prompt"].as_str().unwrap().contains("Read only"));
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
        assert!(dir.join("skills/orchestrating-analysis/SKILL.md").is_file());
        assert!(dir.join("commands/summary.md").is_file());
        let loaded = instructions(true);
        assert!(loaded.contains("Task") && loaded.contains("wire-dns") && loaded.contains("/wire:summary"));
        let plain = instructions(false);
        assert!(plain.contains("follow these roles yourself") && plain.contains("wire-anomalies"));
        let in_app = instructions_in_app();
        assert!(in_app.contains("the team tool") && in_app.contains("the plan tool") && in_app.contains("/summary"));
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
            assert_eq!(std::fs::read_to_string(&path).unwrap_or_default(), agent_file(a), "{} (rewrite with WOA_WRITE=1 cargo test)", path.display());
        }
        let manifest: Value = serde_json::from_str(&std::fs::read_to_string(root.join(".claude-plugin/plugin.json")).unwrap()).unwrap();
        assert_eq!(manifest["name"], PLUGIN);
        assert_eq!(manifest["version"], crate::state::VERSION);
        assert!(root.join(".mcp.json").is_file() && root.join("skills/packet-evidence/SKILL.md").is_file());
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
            "example"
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
                        let v = if in_str { "example" } else { sample_for(&out) };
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
                bad("the file must start with name (equal to the folder) and description".into());
            }
            if p.description.is_empty() || p.description.chars().count() > 1024 || p.name.len() > 64 || !p.name.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') {
                bad("name or description out of format".into());
            }
            let raw = p.text.lines().find_map(|l| l.strip_prefix("description: ")).unwrap_or("");
            if raw.contains(": ") && !raw.starts_with('"') {
                bad("the description contains «: » and must be quoted".into());
            }
            // Any word that looks like a tool is one.
            for (i, _) in p.text.match_indices("wire_") {
                let name: String = p.text[i..].chars().take_while(|c| c.is_ascii_lowercase() || *c == '_').collect();
                let name = name.trim_end_matches('_');
                if !tools.contains_key(name) && name != "wire_capture_start/stop" && !(name == "wire_capture" && p.text[i..].starts_with("wire_capture_start/stop")) {
                    bad(format!("tool that does not exist: {name}"));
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
                                    bad(format!("{name} has no argument «{word}»"));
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
                            bad(format!("wire_stats has no statistic «{k}»"));
                        }
                    }
                    if let Some(a) = span.find("fields: [") {
                        let inner = span[a + 9..].split(']').next().unwrap_or("");
                        let names: Vec<&str> = inner.split(',').map(|x| x.trim().trim_matches('"')).filter(|x| !x.is_empty()).collect();
                        if names.len() > 8 {
                            bad(format!("wire_fields with {} fields (8 at most)", names.len()));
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
        // Fields a skill declares as existing in one series only («5.0 only: …», «4.6 only: …»):
        // with a single Wireshark installed, the other series' fields can't be checked.
        let one_series: std::collections::HashSet<&str> = skills().iter().flat_map(|p| p.text.lines().filter(|l| l.contains("5.0 only") || l.contains("4.6 only")).flat_map(|l| l.split('`').skip(1).step_by(2))).collect();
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
                            wrong.lock().unwrap().push(format!("{skill}: invalid filter or field «{f}» ({})", e.lines().next().unwrap_or("")));
                        }
                    });
                }
            });
            errors.extend(wrong.into_inner().unwrap());
        }
        errors.sort();
        assert!(errors.is_empty(), "{} problems in the skills:\n{}", errors.len(), errors.join("\n"));
    }

    #[test]
    fn kit_commands_expand() {
        let r = expand_command("/summary only the DNS").unwrap();
        assert!(r.contains("wire-inventory") && r.ends_with("only the DNS"));
        assert!(expand_command("/wire:problems").unwrap().ends_with("none"));
        assert_eq!(expand_command("/riassunto x"), expand_command("/summary x"));
        assert!(expand_command("/unknown").is_none() && expand_command("summary").is_none());
    }
}
