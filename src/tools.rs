// SPDX-License-Identifier: GPL-2.0-or-later
//! The agent's tools on the capture (the `wire_*` tools), answered by Wireshark's
//! tshark. Every answer is plain text for the
//! model; credentials are hidden before they leave (redact.rs).

use crate::capture::{self, Options};
use crate::redact;
use crate::state::{Shared, Store, UiRequest};
use crate::tshark::sev_label;
use serde_json::{Value, json};
use std::time::Duration;

const MAX_TEXT: usize = 60_000;

pub fn tool_list() -> Value {
    let t = |name: &str, desc: &str, props: Value, required: &[&str]| json!({"name": name, "description": desc, "inputSchema": {"type": "object", "properties": props, "required": required}});
    let layer = json!({"type": "string", "enum": ["eth", "ip", "ipv6", "tcp", "udp"], "description": "Livello (predefinito tcp)."});
    let only = json!({"type": "boolean", "description": "Solo i pacchetti mostrati dal filtro di visualizzazione (predefinito false)."});
    let show = json!({"type": "boolean", "description": "Apri anche la vista corrispondente nella finestra, perché la persona la veda."});
    json!([
        t("wire_status", "Stato di Wire Orchestrator Agent: cosa è aperto (file, cattura esportata da Wireshark o cattura dal vivo), quanti pacchetti, filtro applicato, pacchetto selezionato, intervallo di tempo, avvisi esperti per gravità.", json!({}), &[]),
        t("wire_interfaces", "Le interfacce di rete del computer (nome di sistema e nome leggibile).", json!({}), &[]),
        t("wire_capture_start", "Avvia una cattura dal vivo (sostituisce quello che è aperto). Senza interfaccia usa l'ultima scelta o la principale. Filtro di cattura in sintassi pcap: \"port 53\", \"host 1.2.3.4 and tcp\", \"not port 22\".", json!({
            "interface": {"type": "string", "description": "es. en0"},
            "capture_filter": {"type": "string"},
            "duration_s": {"type": "number", "description": "Si ferma da sola dopo questi secondi."},
            "max_packets": {"type": "integer", "description": "Si ferma da sola dopo questi pacchetti."},
            "promiscuous": {"type": "boolean"}
        }), &[]),
        t("wire_capture_stop", "Ferma la cattura dal vivo e riassume cosa ha raccolto.", json!({}), &[]),
        t("wire_wait", "Aspetta mentre la cattura raccoglie pacchetti (al massimo 60 s, o finché ne arrivano until_packets), poi dice cosa è arrivato.", json!({
            "seconds": {"type": "number"}, "until_packets": {"type": "integer"}
        }), &["seconds"]),
        t("wire_open_file", "Apre un file di cattura (.pcapng, .pcap, .cap) nella finestra.", json!({"path": {"type": "string", "description": "Percorso assoluto."}}), &["path"]),
        t("wire_save_file", "Salva i pacchetti in un file (.pcapng conserva i commenti dei segni; .pcap il formato classico).", json!({"path": {"type": "string"}, "only_displayed": only}), &["path"]),
        t("wire_filter", "Applica un filtro di visualizzazione nella finestra (sintassi dei display filter di Wireshark: \"dns\", \"ip.addr == 10.0.0.1\", \"tcp.flags.syn == 1 && !tcp.flags.ack\", \"http.request.method == \\\"POST\\\"\", \"tls.handshake.extensions_server_name contains \\\"google\\\"\", \"tcp.analysis.flags\", \"frame.len > 1000\"). Stringa vuota per togliere il filtro. Restituisce quanti pacchetti passano e i primi. Lo stesso filtro viene proposto a Wireshark (Strumenti › Wire Orchestrator Agent › Applica le azioni dell'agente).", json!({"filter": {"type": "string"}}), &["filter"]),
        t("wire_packets", "Elenco dei pacchetti (No., tempo, origine, destinazione, protocollo, lunghezza, info). Con filter valuta quel filtro senza cambiare la finestra; senza, elenca quelli mostrati.", json!({
            "filter": {"type": "string"}, "offset": {"type": "integer"}, "limit": {"type": "integer", "description": "Al massimo 500 (predefinito 60)."}
        }), &[]),
        t("wire_packet", "Un pacchetto per intero: l'albero dei protocolli con il nome di ogni campo da usare nei filtri, gli avvisi esperti e i byte in esadecimale. Lo seleziona anche nella finestra.", json!({
            "number": {"type": "integer"}, "bytes": {"type": "boolean", "description": "Includi i byte (predefinito true)."}, "max_depth": {"type": "integer"}
        }), &["number"]),
        t("wire_follow_stream", "Il contenuto di un flusso TCP o UDP ricomposto in ordine, con chi parla (client/server). Indica stream oppure packet (un pacchetto del flusso).", json!({
            "protocol": {"type": "string", "enum": ["tcp", "udp"]}, "stream": {"type": "integer"}, "packet": {"type": "integer"},
            "max_bytes": {"type": "integer", "description": "Predefinito 16000."}, "show": show
        }), &[]),
        t("wire_conversations", "Conversazioni tra coppie di indirizzi (o indirizzo:porta), con pacchetti e byte in ciascun verso, inizio e durata.", json!({
            "layer": layer, "sort": {"type": "string", "enum": ["bytes", "packets", "start"]}, "limit": {"type": "integer"}, "only_displayed": only, "show": show
        }), &[]),
        t("wire_endpoints", "Gli indirizzi (o indirizzo:porta) visti, con pacchetti e byte inviati e ricevuti.", json!({
            "layer": layer, "sort": {"type": "string", "enum": ["bytes", "packets"]}, "limit": {"type": "integer"}, "only_displayed": only, "show": show
        }), &[]),
        t("wire_protocol_hierarchy", "Gerarchia dei protocolli: quanta parte del traffico porta ciascun protocollo, annidato per livello.", json!({"only_displayed": only, "show": show}), &[]),
        t("wire_expert_info", "Avvisi esperti raggruppati (errori, avvisi, note: ritrasmissioni, ACK duplicati, pacchetti malformati, errori DNS/HTTP...) con i pacchetti coinvolti.", json!({
            "min_severity": {"type": "string", "enum": ["chat", "note", "warning", "error"]}, "limit": {"type": "integer"}, "show": show
        }), &[]),
        t("wire_names", "I nomi che il traffico rivela: risposte DNS (nome → indirizzi), server TLS (SNI) e host HTTP, con il primo pacchetto in cui compaiono.", json!({"show": show}), &[]),
        t("wire_io", "Pacchetti e byte per intervallo di tempo (traffico nel tempo).", json!({"interval_s": {"type": "number"}, "only_displayed": only, "show": show}), &[]),
        t("wire_mark", "Segna dei pacchetti nella finestra (o li smarca) e dà loro un commento, salvato nei file .pcapng e proposto a Wireshark come evidenziazione.", json!({
            "numbers": {"type": "array", "items": {"type": "integer"}}, "comment": {"type": "string"}, "unmark": {"type": "boolean"}
        }), &["numbers"]),
    ])
}

fn arg_str<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a.get(k).and_then(Value::as_str)
}
fn arg_u64(a: &Value, k: &str) -> Option<u64> {
    a.get(k).and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)).or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())))
}
fn arg_f64(a: &Value, k: &str) -> Option<f64> {
    a.get(k).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())))
}
fn arg_bool(a: &Value, k: &str) -> Option<bool> {
    a.get(k).and_then(Value::as_bool)
}

fn clip_text(mut s: String) -> String {
    if s.len() > MAX_TEXT {
        let mut cut = MAX_TEXT;
        while !s.is_char_boundary(cut) {
            cut -= 1;
        }
        s.truncate(cut);
        s.push_str("\n… (testo tagliato: chiedi meno righe o usa un filtro)");
    }
    s
}

fn layer_name(l: &str) -> (&'static str, &'static str) {
    match l {
        "eth" => ("eth", "Ethernet"),
        "ip" => ("ip", "IPv4"),
        "ipv6" => ("ipv6", "IPv6"),
        "udp" => ("udp", "UDP"),
        _ => ("tcp", "TCP"),
    }
}

/// Run one tool. The answer is text for the model; errors are plain sentences.
pub fn call(sh: &Shared, tool: &str, args: &Value) -> Result<String, String> {
    if sh.has_host() && tool != "wire_wait" {
        sh.sync_from_host();
    }
    let out = match tool {
        "wire_status" => Ok(status(sh)),
        "wire_interfaces" => Ok(interfaces_text(sh)),
        "wire_capture_start" => capture_start(sh, args),
        "wire_capture_stop" => {
            let was = sh.stop_capture();
            let st = sh.st();
            Ok(format!("{}{} pacchetti in memoria.", if was { "Cattura fermata. " } else { "Nessuna cattura in corso. " }, st.rows.len()))
        }
        "wire_wait" => wait(sh, args),
        "wire_open_file" => {
            let path = arg_str(args, "path").ok_or("Serve il percorso del file (path).")?;
            let n = sh.open(std::path::Path::new(path))?;
            Ok(format!("Aperto {path}: {n} pacchetti.\n\n{}", status(sh)))
        }
        "wire_save_file" => {
            let path = arg_str(args, "path").ok_or("Serve il percorso del file (path).")?;
            let n = sh.save(std::path::Path::new(path), arg_bool(args, "only_displayed").unwrap_or(false))?;
            Ok(format!("Salvati {n} pacchetti in {path}."))
        }
        "wire_filter" => {
            let text = arg_str(args, "filter").unwrap_or("").trim().to_owned();
            match sh.apply_filter(&text) {
                Ok(n) => {
                    let st = sh.st();
                    let rows: Vec<u32> = st.displayed.iter().take(20).copied().collect();
                    let mut s = if text.is_empty() { format!("Filtro tolto: si vedono tutti i {n} pacchetti.\n") } else { format!("Filtro «{text}» applicato: {n} pacchetti su {}.\n", st.rows.len()) };
                    if !rows.is_empty() {
                        s.push('\n');
                        s.push_str(&rows_text(&st, &rows));
                        if n > rows.len() {
                            s.push_str(&format!("… altri {} (usa wire_packets con offset).\n", n - rows.len()));
                        }
                    }
                    if st.wireshark.is_some() {
                        s.push_str("\nIn Wireshark il filtro si applica da Strumenti › Wire Orchestrator Agent › Applica le azioni dell'agente.\n");
                    }
                    Ok(s)
                }
                Err(e) => Err(e),
            }
        }
        "wire_packets" => packets(sh, args),
        "wire_packet" => packet(sh, args),
        "wire_follow_stream" => follow(sh, args),
        "wire_conversations" => {
            let (layer, label) = layer_name(arg_str(args, "layer").unwrap_or("tcp"));
            if arg_bool(args, "show").unwrap_or(false) {
                sh.request(UiRequest::Stats("conversations"));
            }
            let (file, filter) = file_and_filter(sh, arg_bool(args, "only_displayed").unwrap_or(false))?;
            let tools = sh.tools()?;
            let mut list = tools.conversations(&file, layer, filter.as_deref())?;
            match arg_str(args, "sort").unwrap_or("bytes") {
                "packets" => list.sort_by(|a, b| b.packets.cmp(&a.packets)),
                "start" => list.sort_by(|a, b| a.start.total_cmp(&b.start)),
                _ => list.sort_by(|a, b| b.bytes.cmp(&a.bytes)),
            }
            let limit = arg_u64(args, "limit").unwrap_or(40).clamp(1, 500) as usize;
            let mut s = format!("{} conversazioni {label} (mostro {}):\n", list.len(), list.len().min(limit));
            s.push_str("A | B | pacchetti | byte | A→B pacchetti/byte | B→A pacchetti/byte | inizio s | durata s\n");
            for c in list.iter().take(limit) {
                s.push_str(&format!("{} | {} | {} | {} | {}/{} | {}/{} | {:.3} | {:.3}\n", c.a, c.b, c.packets, c.bytes, c.ab_packets, c.ab_bytes, c.ba_packets, c.ba_bytes, c.start, c.duration));
            }
            Ok(s)
        }
        "wire_endpoints" => {
            let (layer, label) = layer_name(arg_str(args, "layer").unwrap_or("ip"));
            if arg_bool(args, "show").unwrap_or(false) {
                sh.request(UiRequest::Stats("endpoints"));
            }
            let (file, filter) = file_and_filter(sh, arg_bool(args, "only_displayed").unwrap_or(false))?;
            let tools = sh.tools()?;
            let mut list = tools.endpoints(&file, layer, filter.as_deref())?;
            if arg_str(args, "sort") == Some("packets") {
                list.sort_by(|a, b| b.packets.cmp(&a.packets));
            } else {
                list.sort_by(|a, b| b.bytes.cmp(&a.bytes));
            }
            let limit = arg_u64(args, "limit").unwrap_or(40).clamp(1, 500) as usize;
            let mut s = format!("{} endpoint {label} (mostro {}):\nindirizzo | pacchetti | byte | inviati pacchetti/byte | ricevuti pacchetti/byte\n", list.len(), list.len().min(limit));
            for e in list.iter().take(limit) {
                s.push_str(&format!("{} | {} | {} | {}/{} | {}/{}\n", e.addr, e.packets, e.bytes, e.tx_packets, e.tx_bytes, e.rx_packets, e.rx_bytes));
            }
            Ok(s)
        }
        "wire_protocol_hierarchy" => {
            if arg_bool(args, "show").unwrap_or(false) {
                sh.request(UiRequest::Stats("hierarchy"));
            }
            let (file, filter) = file_and_filter(sh, arg_bool(args, "only_displayed").unwrap_or(false))?;
            let tools = sh.tools()?;
            let rows = tools.hierarchy(&file, filter.as_deref())?;
            let total_p = rows.first().map(|r| r.packets).unwrap_or(0).max(1) as f64;
            let total_b = rows.first().map(|r| r.bytes).unwrap_or(0).max(1) as f64;
            let mut s = String::from("protocollo | % pacchetti | pacchetti | % byte | byte\n");
            for r in rows {
                s.push_str(&format!("{}{} | {:.1} | {} | {:.1} | {}\n", "  ".repeat(r.depth), r.name, r.packets as f64 * 100.0 / total_p, r.packets, r.bytes as f64 * 100.0 / total_b, r.bytes));
            }
            Ok(s)
        }
        "wire_expert_info" => {
            if arg_bool(args, "show").unwrap_or(false) {
                sh.request(UiRequest::Stats("expert"));
            }
            let min = match arg_str(args, "min_severity").unwrap_or("chat") {
                "error" => 3,
                "warning" => 2,
                "note" => 1,
                _ => 0,
            };
            let (file, _) = file_and_filter(sh, false)?;
            let tools = sh.tools()?;
            let groups: Vec<_> = tools.expert(&file, None)?.into_iter().filter(|g| g.sev >= min).collect();
            let limit = arg_u64(args, "limit").unwrap_or(60).clamp(1, 500) as usize;
            if groups.is_empty() {
                return Ok("Nessun avviso esperto a questo livello.".into());
            }
            let mut s = String::from("gravità | gruppo | messaggio | quanti | pacchetti\n");
            for g in groups.iter().take(limit) {
                let frames: Vec<String> = g.frames.iter().take(12).map(|n| n.to_string()).collect();
                let more = if g.frames.len() > 12 { format!(" … (+{})", g.frames.len() - 12) } else { String::new() };
                s.push_str(&format!("{} | {} | {} | {} | {}{}\n", sev_label(g.sev), g.group, redact::line(&g.text), g.frames.len(), frames.join(", "), more));
            }
            Ok(s)
        }
        "wire_names" => {
            if arg_bool(args, "show").unwrap_or(false) {
                sh.request(UiRequest::Stats("names"));
            }
            let (file, _) = file_and_filter(sh, false)?;
            let tools = sh.tools()?;
            let names = tools.names(&file)?;
            if names.is_empty() {
                return Ok("Nessun nome trovato (né risposte DNS, né server TLS, né host HTTP).".into());
            }
            let mut s = String::from("nome | fonte | indirizzi | primo pacchetto | volte\n");
            for n in names.iter().take(400) {
                let src = match n.source {
                    "dns" => "DNS",
                    "sni" => "TLS SNI",
                    _ => "HTTP Host",
                };
                s.push_str(&format!("{} | {} | {} | {} | {}\n", n.name, src, n.addrs.join(", "), n.first_frame, n.count));
            }
            Ok(s)
        }
        "wire_io" => {
            if arg_bool(args, "show").unwrap_or(false) {
                sh.request(UiRequest::Stats("io"));
            }
            let interval = arg_f64(args, "interval_s").unwrap_or(1.0).max(0.01);
            let st = sh.st();
            let slots = io_slots(&st, interval, arg_bool(args, "only_displayed").unwrap_or(false));
            let mut s = format!("intervallo {interval} s — inizio s | pacchetti | byte\n");
            let step = (slots.len() / 300).max(1);
            for chunk in slots.chunks(step) {
                let (t, p, b) = chunk.iter().fold((chunk[0].0, 0u64, 0u64), |acc, x| (acc.0, acc.1 + x.1, acc.2 + x.2));
                s.push_str(&format!("{t:.2} | {p} | {b}\n"));
            }
            Ok(s)
        }
        "wire_mark" => {
            let numbers: Vec<u32> = args.get("numbers").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_u64()).map(|v| v as u32).collect()).unwrap_or_default();
            if numbers.is_empty() {
                return Err("Indica i numeri dei pacchetti (numbers).".into());
            }
            let unmark = arg_bool(args, "unmark").unwrap_or(false);
            let n = sh.mark(&numbers, arg_str(args, "comment"), !unmark);
            Ok(format!("{} {n} pacchetti.", if unmark { "Smarcati" } else { "Segnati" }))
        }
        other => Err(format!("Strumento sconosciuto: {other}.")),
    };
    let short: String = match &out {
        Ok(t) => t.lines().next().unwrap_or("").chars().take(140).collect(),
        Err(e) => e.chars().take(140).collect(),
    };
    let args_text = serde_json::to_string_pretty(args).unwrap_or_default();
    let result_text: String = match &out {
        Ok(t) | Err(t) => t.chars().take(8000).collect(),
    };
    sh.note_call(tool, describe(tool, args, &short), out.is_ok(), args_text, result_text);
    out.map(clip_text)
}

/// The open file and, when asked, the display filter to restrict to.
fn file_and_filter(sh: &Shared, only_displayed: bool) -> Result<(std::path::PathBuf, Option<String>), String> {
    let st = sh.st();
    let file = st.file.clone().ok_or("Niente di aperto: nessun file e nessuna cattura. Usa wire_capture_start o wire_open_file, oppure apri l'agente da Wireshark.")?;
    let filter = if only_displayed { st.filter.clone() } else { None };
    Ok((file, filter))
}

/// Packets and bytes per interval of `interval` seconds.
pub fn io_slots(st: &Store, interval: f64, only_displayed: bool) -> Vec<(f64, u64, u64)> {
    let mut slots: Vec<(f64, u64, u64)> = Vec::new();
    let first = st.rows.first().map(|r| r.epoch).unwrap_or(0.0);
    for r in &st.rows {
        if only_displayed && !st.displayed.contains(&r.n) {
            continue;
        }
        let k = ((r.epoch - first).max(0.0) / interval).floor() as usize;
        while slots.len() <= k {
            let i = slots.len();
            slots.push((i as f64 * interval, 0, 0));
        }
        slots[k].1 += 1;
        slots[k].2 += r.len as u64;
    }
    if slots.is_empty() {
        slots.push((0.0, 0, 0));
    }
    slots
}

/// What the agent did, in a few words, for the panel.
fn describe(tool: &str, a: &Value, short: &str) -> String {
    let what = match tool {
        "wire_status" => "ha guardato lo stato".to_owned(),
        "wire_interfaces" => "ha elencato le interfacce".to_owned(),
        "wire_capture_start" => format!("ha avviato la cattura{}", arg_str(a, "interface").map(|i| format!(" su {i}")).unwrap_or_default()),
        "wire_capture_stop" => "ha fermato la cattura".to_owned(),
        "wire_wait" => format!("aspetta {} s", arg_f64(a, "seconds").unwrap_or(0.0)),
        "wire_open_file" => format!("ha aperto {}", arg_str(a, "path").unwrap_or("")),
        "wire_save_file" => format!("ha salvato {}", arg_str(a, "path").unwrap_or("")),
        "wire_filter" => format!("filtro «{}»", arg_str(a, "filter").unwrap_or("")),
        "wire_packets" => match arg_str(a, "filter") {
            Some(f) if !f.is_empty() => format!("ha letto i pacchetti «{f}»"),
            _ => "ha letto l'elenco dei pacchetti".to_owned(),
        },
        "wire_packet" => format!("ha aperto il pacchetto {}", arg_u64(a, "number").unwrap_or(0)),
        "wire_follow_stream" => format!("ha seguito il flusso {} {}", arg_str(a, "protocol").unwrap_or("tcp").to_uppercase(), arg_u64(a, "stream").map(|s| s.to_string()).unwrap_or_default()),
        "wire_conversations" => "ha guardato le conversazioni".to_owned(),
        "wire_endpoints" => "ha guardato gli endpoint".to_owned(),
        "wire_protocol_hierarchy" => "ha guardato la gerarchia dei protocolli".to_owned(),
        "wire_expert_info" => "ha guardato gli avvisi esperti".to_owned(),
        "wire_names" => "ha guardato i nomi risolti".to_owned(),
        "wire_io" => "ha guardato il traffico nel tempo".to_owned(),
        "wire_mark" => "ha segnato dei pacchetti".to_owned(),
        t => t.to_owned(),
    };
    if short.is_empty() { what } else { format!("{what} — {short}") }
}

pub fn status(sh: &Shared) -> String {
    let cap = sh.capture_info();
    let st = sh.st();
    let mut s = String::new();
    if st.rows.is_empty() && cap.is_none() && !st.loading {
        s.push_str("Niente di aperto: nessun file e nessuna cattura. Usa wire_capture_start o wire_open_file, oppure apri l'agente da Wireshark (Strumenti › Wire Orchestrator Agent › Apri l'agente).\n");
    }
    if st.loading {
        s.push_str("Lettura della cattura in corso.\n");
    }
    if let Some((o, secs, running)) = &cap {
        if *running {
            s.push_str(&format!("Cattura dal vivo IN CORSO su {} da {:.0} s, {} pacchetti{}.\n", o.iface, secs, st.rows.len(), if o.filter.is_empty() { String::new() } else { format!(", filtro di cattura «{}»", o.filter) }));
        } else if !st.rows.is_empty() {
            s.push_str(&format!("Cattura dal vivo su {} ferma ({} pacchetti){}.\n", o.iface, st.rows.len(), if st.dirty { ", non salvata" } else { "" }));
        }
    }
    if let Some(w) = &st.wireshark {
        s.push_str(&format!("Da Wireshark: {}{}{}\n", w.name, if w.filter.is_empty() { String::new() } else { format!(", filtro di Wireshark «{}»", w.filter) }, if w.truncated { " (esportazione limitata ai primi pacchetti)" } else { "" }));
    }
    if let Some(f) = &st.file {
        s.push_str(&format!("File: {}{}\n", f.display(), if st.dirty { " (segni non salvati)" } else { "" }));
    }
    if !st.capture_note.is_empty() {
        s.push_str(&format!("{}\n", st.capture_note));
    }
    let n = st.rows.len();
    s.push_str(&format!("Pacchetti: {n}, mostrati: {}\n", st.displayed.len()));
    if let Some(m) = st.host_marked {
        s.push_str(&format!("Segnati in Wireshark: {m}\n"));
    }
    if let Some(f) = &st.filter {
        s.push_str(&format!("Filtro di visualizzazione: {f}\n"));
    }
    if n > 0 {
        s.push_str(&format!("Dal {} per {:.3} s\n", epoch_text(st.rows[0].epoch), st.duration()));
        s.push_str(&format!("Flussi TCP: {}, flussi UDP: {}\n", st.tcp_streams(), st.udp_streams()));
        let mut sev = [0usize; 4];
        for r in &st.rows {
            if let Some(v) = r.sev {
                sev[v as usize] += 1;
            }
        }
        s.push_str(&format!("Pacchetti con avvisi esperti — errori: {}, avvisi: {}, note: {}, chat: {}\n", sev[3], sev[2], sev[1], sev[0]));
        let marked: Vec<String> = st.marked().iter().take(40).map(|n| n.to_string()).collect();
        if !marked.is_empty() {
            s.push_str(&format!("Segnati: {}\n", marked.join(", ")));
        }
    }
    if let Some(sel) = st.selected {
        if let Some(r) = st.row(sel) {
            s.push_str(&format!("Selezionato: {} {} → {} {} {}\n", r.n, r.src, r.dst, r.proto, redact::line(&r.info)));
        }
    }
    s
}

/// A clock reading of an epoch time (local when the system tells us the offset is unknown: UTC).
pub fn epoch_text(epoch: f64) -> String {
    let secs = epoch.floor() as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC", rem / 3600, (rem % 3600) / 60, rem % 60)
}

fn interfaces_text(sh: &Shared) -> String {
    let Ok(tools) = sh.tools() else { return "tshark non trovato: non posso elencare le interfacce.".into() };
    let list = tools.interfaces();
    if list.is_empty() {
        return "Nessuna interfaccia (dumpcap non risponde o manca il permesso di cattura).".into();
    }
    let mut s = String::from("interfaccia | nome leggibile\n");
    for i in list {
        s.push_str(&format!("{} | {}\n", i.name, if i.friendly.is_empty() { "—" } else { &i.friendly }));
    }
    s
}

fn capture_start(sh: &Shared, a: &Value) -> Result<String, String> {
    let tools = sh.tools()?;
    let list = tools.interfaces();
    let iface = match arg_str(a, "interface").filter(|s| !s.is_empty()) {
        Some(i) => list.iter().find(|x| x.name == i || x.friendly.eq_ignore_ascii_case(i) || x.label() == i).map(|x| x.name.clone()).unwrap_or_else(|| i.to_owned()),
        None => {
            let pref = sh.prefs().iface.clone();
            if !pref.is_empty() && list.iter().any(|x| x.name == pref) {
                pref
            } else {
                list.iter().find(|x| !x.name.starts_with("utun") && !x.name.starts_with("lo") && !x.name.starts_with("awdl") && !x.name.starts_with("llw") && !x.name.starts_with("anpi")).or(list.first()).map(|x| x.name.clone()).ok_or("Non trovo interfacce di rete.")?
            }
        }
    };
    let opts = Options {
        iface: iface.clone(),
        filter: arg_str(a, "capture_filter").unwrap_or("").to_owned(),
        promisc: arg_bool(a, "promiscuous").unwrap_or(true),
        max_packets: arg_u64(a, "max_packets").filter(|&n| n > 0),
        duration: arg_f64(a, "duration_s").filter(|&d| d > 0.0),
    };
    let desc = format!(
        "Cattura avviata su {iface}{}{}{}. Usa wire_wait per lasciarla raccogliere, poi wire_capture_stop.",
        if opts.filter.is_empty() { String::new() } else { format!(" con filtro «{}»", opts.filter) },
        opts.duration.map(|d| format!(", per {d} s")).unwrap_or_default(),
        opts.max_packets.map(|m| format!(", fino a {m} pacchetti")).unwrap_or_default()
    );
    sh.start_capture(opts)?;
    Ok(desc)
}

fn wait(sh: &Shared, a: &Value) -> Result<String, String> {
    let secs = arg_f64(a, "seconds").unwrap_or(5.0).clamp(0.5, 60.0);
    let until = arg_u64(a, "until_packets");
    let before = sh.st().rows.len();
    if !sh.capture_running() {
        return Ok(format!("Nessuna cattura in corso: {before} pacchetti in memoria."));
    }
    if sh.has_host() {
        let start = std::time::Instant::now();
        while start.elapsed().as_secs_f64() < secs {
            std::thread::sleep(Duration::from_millis(1000));
            sh.sync_from_host();
            if !sh.capture_running() || until.is_some_and(|u| sh.st().rows.len().saturating_sub(before) >= u as usize) {
                break;
            }
        }
    } else {
        capture::sleep_while(|| sh.capture_running() && until.is_none_or(|u| (sh.st().rows.len().saturating_sub(before)) < u as usize), Duration::from_secs_f64(secs));
    }
    let st = sh.st();
    let now = st.rows.len();
    let mut by_proto: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for r in st.rows.iter().skip(before) {
        *by_proto.entry(r.proto.clone()).or_default() += 1;
    }
    let mut top: Vec<(String, usize)> = by_proto.into_iter().collect();
    top.sort_by(|x, y| y.1.cmp(&x.1));
    let top: Vec<String> = top.iter().take(12).map(|(p, n)| format!("{p} {n}")).collect();
    drop(st);
    let running = sh.capture_running();
    Ok(format!("{} nuovi pacchetti ({} in tutto){}. Protocolli: {}", now.saturating_sub(before), now, if running { ", la cattura continua" } else { ", la cattura è ferma" }, if top.is_empty() { "—".into() } else { top.join(", ") }))
}

pub fn rows_text(st: &Store, numbers: &[u32]) -> String {
    let mut s = String::from("No. | Tempo | Origine | Destinazione | Protocollo | Lunghezza | Info\n");
    for &n in numbers {
        let Some(r) = st.row(n) else { continue };
        let mark = if st.is_marked(n) { " *" } else { "" };
        s.push_str(&format!("{}{} | {:.6} | {} | {} | {} | {} | {}\n", r.n, mark, r.t, r.src, r.dst, r.proto, r.len, redact::line(&r.info)));
    }
    s
}

fn packets(sh: &Shared, a: &Value) -> Result<String, String> {
    let offset = arg_u64(a, "offset").unwrap_or(0) as usize;
    let limit = arg_u64(a, "limit").unwrap_or(60).clamp(1, 500) as usize;
    let list: Vec<u32> = match arg_str(a, "filter").map(str::trim).filter(|f| !f.is_empty()) {
        Some(text) => {
            let (file, _) = file_and_filter(sh, false)?;
            sh.tools()?.filter_numbers(&file, text)?
        }
        None => sh.st().displayed.clone(),
    };
    if list.is_empty() {
        return Ok("Nessun pacchetto.".into());
    }
    let page: Vec<u32> = list.iter().skip(offset).take(limit).copied().collect();
    let st = sh.st();
    let mut s = format!("{} pacchetti; mostro da {} a {}.\n", list.len(), offset + 1, offset + page.len());
    s.push_str(&rows_text(&st, &page));
    if offset + page.len() < list.len() {
        s.push_str(&format!("… continua con offset {}.\n", offset + page.len()));
    }
    Ok(s)
}

fn packet(sh: &Shared, a: &Value) -> Result<String, String> {
    let number = arg_u64(a, "number").ok_or("Indica il numero del pacchetto (number).")? as u32;
    let max_depth = arg_u64(a, "max_depth").unwrap_or(32) as usize;
    let with_bytes = arg_bool(a, "bytes").unwrap_or(true);
    if !sh.select(number) {
        return Err(format!("Non c'è un pacchetto {number}."));
    }
    let (file, _) = file_and_filter(sh, false)?;
    let tools = sh.tools()?;
    let (tree, expert) = tools.packet_tree(&file, number)?;
    let mut s = String::new();
    let mut secrets: Vec<(usize, usize)> = Vec::new();
    let mut skip_below: Option<usize> = None;
    for l in &tree {
        if let Some(d) = skip_below {
            if l.depth > d {
                continue;
            }
            skip_below = None;
        }
        if l.hidden || l.depth > max_depth {
            continue;
        }
        let secret = redact::secret_field(&l.abbr, &l.text);
        if secret && l.size > 0 {
            secrets.push((l.pos, l.size));
        }
        let text = if secret { redact::line(&l.text) } else { l.text.clone() };
        let name = if l.abbr.is_empty() { String::new() } else { format!("  [{}]", l.abbr) };
        s.push_str(&format!("{}{}{}\n", "  ".repeat(l.depth), text.trim_end(), name));
        if secret {
            skip_below = Some(l.depth);
        }
    }
    if !expert.is_empty() {
        s.push_str("\nAvvisi esperti:\n");
        for e in &expert {
            s.push_str(&format!("- {} ({}): {}\n", sev_label(e.sev), e.group, redact::line(&e.text)));
        }
    }
    if let Some(c) = sh.st().marks.get(&number).and_then(|m| m.comment.clone()) {
        s.push_str(&format!("\nCommento: {c}\n"));
    }
    if with_bytes {
        match tools.packet_bytes(&file, number) {
            Ok(bytes) => {
                s.push_str("\nByte:\n");
                s.push_str(&redact::hex_dump(&bytes, &secrets, 2048));
            }
            Err(e) => s.push_str(&format!("\n(byte non disponibili: {e})\n")),
        }
    }
    Ok(s)
}

fn follow(sh: &Shared, a: &Value) -> Result<String, String> {
    let tcp = arg_str(a, "protocol").unwrap_or("tcp") != "udp";
    let stream = match (arg_u64(a, "stream"), arg_u64(a, "packet")) {
        (Some(s), _) => s as u32,
        (None, Some(p)) => {
            let st = sh.st();
            let r = st.row(p as u32).ok_or(format!("Non c'è un pacchetto {p}."))?;
            let s = if tcp { r.tcp_stream } else { r.udp_stream };
            s.ok_or(format!("Il pacchetto {p} non fa parte di un flusso {}.", if tcp { "TCP" } else { "UDP" }))?
        }
        _ => return Err("Indica stream oppure packet.".into()),
    };
    let (file, _) = file_and_filter(sh, false)?;
    let tools = sh.tools()?;
    let (client, server, chunks) = tools.follow(&file, tcp, stream)?;
    if arg_bool(a, "show").unwrap_or(false) {
        sh.request(UiRequest::Follow { tcp, stream });
    }
    let max = arg_u64(a, "max_bytes").unwrap_or(16_000).clamp(256, 200_000) as usize;
    let (cb, sb): (usize, usize) = chunks.iter().fold((0, 0), |acc, (c, b)| if *c { (acc.0 + b.len(), acc.1) } else { (acc.0, acc.1 + b.len()) });
    let packets = {
        let st = sh.st();
        st.rows.iter().filter(|r| if tcp { r.tcp_stream == Some(stream) } else { r.udp_stream == Some(stream) }).count()
    };
    let mut s = format!("Flusso {} {stream}: client {client} ↔ server {server}. {packets} pacchetti, client→server {cb} byte, server→client {sb} byte.\n", if tcp { "TCP" } else { "UDP" });
    let mut used = 0usize;
    for (from_client, bytes) in &chunks {
        if used >= max {
            s.push_str("… (flusso tagliato)\n");
            break;
        }
        let take = bytes.len().min(max - used);
        used += take;
        let part = &bytes[..take];
        s.push_str(&format!("\n── {} ({} byte) ──\n", if *from_client { "client → server" } else { "server → client" }, bytes.len()));
        let printable = part.iter().filter(|&&b| (0x20..0x7f).contains(&b) || b == b'\n' || b == b'\r' || b == b'\t').count();
        if part.is_empty() || printable * 10 >= part.len() * 8 {
            let text = String::from_utf8_lossy(part);
            for line in text.split('\n') {
                s.push_str(&redact::line(line.trim_end_matches('\r')));
                s.push('\n');
            }
        } else {
            s.push_str("(dati binari o cifrati)\n");
            s.push_str(&redact::hex_dump(part, &[], 512));
        }
    }
    Ok(s)
}

/// A tool row's title from the tool and its arguments: «Filtro «dns»», «Pacchetto 12».
pub fn tool_title(tool: &str, a: &Value) -> Option<String> {
    let s = |k: &str| a.get(k).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty());
    let n = |k: &str| a.get(k).and_then(Value::as_f64);
    let file = |k: &str| s(k).map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p).to_owned());
    let clip = crate::engine::clip;
    Some(match tool {
        "wire_status" => "Stato della finestra".into(),
        "wire_interfaces" => "Interfacce di rete".into(),
        "wire_capture_start" => match s("interface") {
            Some(i) => format!("Cattura su {i}"),
            None => "Avvia la cattura".into(),
        },
        "wire_capture_stop" => "Ferma la cattura".into(),
        "wire_wait" => format!("Attesa di {} s", n("seconds").or(n("duration_s")).unwrap_or(0.0)),
        "wire_open_file" => format!("Apre {}", file("path")?),
        "wire_save_file" => format!("Salva {}", file("path")?),
        "wire_filter" => match s("filter") {
            Some(f) => format!("Filtro «{}»", clip(f, 60)),
            None => "Toglie il filtro".into(),
        },
        "wire_packets" => match s("filter") {
            Some(f) => format!("Pacchetti «{}»", clip(f, 60)),
            None => "Elenco dei pacchetti".into(),
        },
        "wire_packet" => format!("Pacchetto {}", n("number")? as u64),
        "wire_follow_stream" => format!("Flusso {} {}", s("protocol").unwrap_or("tcp").to_uppercase(), n("stream").map(|v| (v as u64).to_string()).unwrap_or_default()),
        "wire_conversations" => "Conversazioni".into(),
        "wire_endpoints" => "Endpoint".into(),
        "wire_protocol_hierarchy" => "Gerarchia dei protocolli".into(),
        "wire_expert_info" => "Informazioni esperte".into(),
        "wire_names" => "Nomi risolti".into(),
        "wire_io" => "Traffico nel tempo".into(),
        "wire_mark" => {
            let k = a.get("numbers").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
            let verb = if a.get("unmark").and_then(Value::as_bool) == Some(true) { "Toglie il segno a" } else { "Segna" };
            if k == 1 { format!("{verb} 1 pacchetto") } else { format!("{verb} {k} pacchetti") }
        }
        _ => return None,
    })
}

/// A tool's readable name.
pub fn tool_label(name: &str) -> String {
    let short = name.rsplit("__").next().unwrap_or(name);
    let short = if short.starts_with("mcp.") { short.rsplit('.').next().unwrap_or(short) } else { short };
    let it = match short {
        "wire_status" => "Stato della finestra",
        "wire_interfaces" => "Interfacce di rete",
        "wire_capture_start" => "Avvia la cattura",
        "wire_capture_stop" => "Ferma la cattura",
        "wire_wait" => "Aspetta i pacchetti",
        "wire_open_file" => "Apre un file",
        "wire_save_file" => "Salva i pacchetti",
        "wire_filter" => "Filtro",
        "wire_packets" => "Elenco dei pacchetti",
        "wire_packet" => "Studia un pacchetto",
        "wire_follow_stream" => "Segue un flusso",
        "wire_conversations" => "Conversazioni",
        "wire_endpoints" => "Endpoint",
        "wire_protocol_hierarchy" => "Gerarchia dei protocolli",
        "wire_expert_info" => "Informazioni esperte",
        "wire_names" => "Nomi risolti",
        "wire_io" => "Traffico nel tempo",
        "wire_mark" => "Segna pacchetti",
        "Read" => "Legge un file",
        "Grep" | "Glob" => "Cerca nei file",
        "Bash" => "Esegue un comando",
        "Write" | "Edit" | "MultiEdit" => "Scrive un file",
        "WebFetch" | "WebSearch" => "Cerca sul web",
        "TodoWrite" => "Aggiorna il piano",
        "Task" | "Agent" => "Affida una parte a un sotto-agente",
        "ToolSearch" => "Cerca i suoi strumenti",
        other => return other.replace('_', " "),
    };
    it.to_owned()
}

/// The tools that change the window: what «Modifiche: N» counts, and what its undo restores.
pub const CHANGES: [&str; 5] = ["wire_filter", "wire_mark", "wire_open_file", "wire_capture_start", "wire_capture_stop"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_and_labels() {
        assert_eq!(tool_title("wire_packet", &json!({"number": 12})).as_deref(), Some("Pacchetto 12"));
        assert_eq!(tool_title("wire_mark", &json!({"numbers": [2, 41]})).as_deref(), Some("Segna 2 pacchetti"));
        assert_eq!(tool_title("wire_filter", &json!({})).as_deref(), Some("Toglie il filtro"));
        assert_eq!(tool_label("mcp__wire__wire_filter"), "Filtro");
        assert_eq!(tool_list().as_array().unwrap().len(), 18);
        assert_eq!(epoch_text(0.0), "1970-01-01 00:00:00 UTC");
        assert_eq!(epoch_text(1_700_000_000.0), "2023-11-14 22:13:20 UTC");
    }

    /// With Wireshark installed, the tools answer on the sample capture.
    #[test]
    fn tools_answer_on_the_sample() {
        let sh = Shared::new(true);
        if sh.tools().is_err() {
            return;
        }
        let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sample.pcapng");
        if !sample.exists() {
            return;
        }
        let opened = call(&sh, "wire_open_file", &json!({"path": sample})).unwrap();
        assert!(opened.contains("pacchetti"));
        assert!(call(&sh, "wire_filter", &json!({"filter": "dns"})).unwrap().contains("applicato"));
        assert!(call(&sh, "wire_filter", &json!({"filter": "dnz"})).is_err());
        assert!(call(&sh, "wire_packet", &json!({"number": 1})).unwrap().contains("[frame.len]"));
        assert!(call(&sh, "wire_conversations", &json!({"layer": "udp"})).unwrap().contains("conversazioni UDP"));
        assert!(call(&sh, "wire_protocol_hierarchy", &json!({})).unwrap().contains("frame"));
        assert!(call(&sh, "wire_expert_info", &json!({})).is_ok());
        assert!(call(&sh, "wire_names", &json!({})).is_ok());
        assert!(call(&sh, "wire_io", &json!({"interval_s": 5})).unwrap().contains("intervallo 5"));
        assert!(call(&sh, "wire_mark", &json!({"numbers": [1, 2], "comment": "prova"})).unwrap().contains("Segnati 2"));
        assert!(call(&sh, "wire_status", &json!({})).unwrap().contains("Segnati: 1, 2"));
        assert!(call(&sh, "wire_packets", &json!({"limit": 3})).unwrap().contains("mostro da 1 a 3"));
    }
}
