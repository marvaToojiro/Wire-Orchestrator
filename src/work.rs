// SPDX-License-Identifier: GPL-2.0-or-later
//! The work area on the left: the welcome page (what Wireshark handed over, the interfaces,
//! tips, where to learn) when nothing is open, else the packet list the agent reads, with the
//! selection, the marks and the expert colours, and a line of details under it.

use crate::window::App;
use crate::style::*;
use crate::widgets as w;
use egui::{Align, Align2, Color32, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

const ROW_H: f32 = 17.0;
const HEADER_ROW_H: f32 = 17.0;

/// The welcome page.
pub fn welcome(app: &mut App, ui: &mut Ui) {
    let sh = app.sh.clone();
    let full = ui.max_rect();
    let ws = sh.st().wireshark.clone();
    egui::ScrollArea::vertical().id_salt("welcome-scroll").auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::NONE.inner_margin(Margin { left: 50, right: 40, top: 28, bottom: 24 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 10.0;
            let (pill, _) = ui.allocate_exact_size(vec2(230.0, 24.0), Sense::hover());
            ui.painter().rect_filled(pill, 4.0, PILL);
            ui.painter().text(pill.center(), Align2::CENTER_CENTER, crate::t!("Benvenuto in Wire Orchestrator Agent", "Welcome to Wire Orchestrator Agent"), prop(13.0), PILL_TEXT);
            ui.add_space(6.0);
            ui.label(RichText::new(crate::tf!("{} ({}). Lavora accanto a Wireshark: Strumenti › Wire Orchestrator Agent › Apri l'agente.", "{} ({}). It works beside Wireshark: Tools › Wire Orchestrator Agent › Open the agent.", crate::state::VERSION, tools_line(app))).font(prop(13.0)).color(TEXT_MAIN));
            if let Some(w) = &ws {
                ui.label(RichText::new(crate::tf!("Da Wireshark: {} — nessun pacchetto esportato{}.", "From Wireshark: {} — no packets exported{}.", w.name, if w.filter.is_empty() { String::new() } else { crate::tf!(" (filtro «{}»)", " (filter «{}»)", w.filter) })).font(prop(12.5)).color(TEXT_DIM));
            }
            ui.add_space(14.0);
            let width = ui.available_width();
            let left_w = (width - 300.0).max(320.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 40.0;
                ui.allocate_ui_with_layout(vec2(left_w, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(left_w);
                    ui.spacing_mut().item_spacing.y = 10.0;
                    ui.label(RichText::new(crate::t!("Cattura", "Capture")).font(prop(26.0)).color(HEAD_GREY));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(crate::t!("…usando questo filtro:", "…using this filter:")).font(prop(13.0)).color(TEXT_MAIN));
                        let (r, _) = ui.allocate_exact_size(vec2((left_w - 300.0).clamp(160.0, 520.0), 24.0), Sense::hover());
                        ui.painter().rect_filled(r, 3.0, FIELD_BG);
                        ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0, Color32::from_rgb(0x48, 0x48, 0x48)), StrokeKind::Inside);
                        let bookmark = Rect::from_min_size(pos2(r.left() + 6.0, r.top() + 5.0), vec2(10.0, 14.0));
                        ui.painter().rect_filled(bookmark, 1.0, GREEN);
                        let cap = app.capture_filter.clone();
                        let r2 = Rect::from_min_max(pos2(r.left() + 24.0, r.top()), pos2(r.right() - 8.0, r.bottom()));
                        let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(r2).layout(Layout::left_to_right(Align::Center)));
                        let te = egui::TextEdit::singleline(&mut app.capture_filter).frame(egui::Frame::NONE).desired_width(r2.width()).font(prop(13.0)).text_color(TEXT_MAIN).hint_text(RichText::new(crate::t!("Scrivi un filtro di cattura …", "Enter a capture filter …")).color(Color32::from_rgb(0x7a, 0x7a, 0x7a)));
                        cui.add(te);
                        let _ = cap;
                        let (c, cr) = ui.allocate_exact_size(vec2(170.0, 24.0), Sense::click());
                        ui.painter().rect_filled(c, 4.0, Color32::from_rgb(0x4a, 0x4a, 0x4a));
                        let name = if app.iface_pick.is_empty() { crate::t!("Tutte le interfacce", "All interfaces").to_owned() } else { app.iface_pick.clone() };
                        let g = w::truncated(ui, &name, prop(13.0), TEXT_MAIN, 130.0);
                        ui.painter().galley(pos2(c.left() + 10.0, c.center().y - g.size().y / 2.0), g, TEXT_MAIN);
                        let box_r = Rect::from_center_size(pos2(c.right() - 14.0, c.center().y), vec2(18.0, 18.0));
                        ui.painter().rect_filled(box_r, 3.0, LINK);
                        w::chevron(ui.painter(), box_r.center(), Color32::WHITE, w::Dir::Down);
                        w::popup(&cr, 220.0, false, |ui| {
                            if w::menu_row(ui, crate::t!("Tutte le interfacce", "All interfaces"), app.iface_pick.is_empty()).clicked() {
                                app.iface_pick.clear();
                            }
                            for i in app.ifaces.clone() {
                                if w::menu_row(ui, &i.label(), app.iface_pick == i.name).clicked() {
                                    app.iface_pick = i.name.clone();
                                }
                            }
                        });
                    });
                    ui.add_space(14.0);
                    egui::Frame::NONE.inner_margin(Margin { left: 60, right: 0, top: 0, bottom: 0 }).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        if app.ifaces.is_empty() {
                            ui.label(RichText::new(if app.ifaces_loaded { crate::t!("Nessuna interfaccia di cattura (serve dumpcap con il permesso di cattura).", "No capture interface (dumpcap with the capture permission is needed).") } else { crate::t!("Cerco le interfacce…", "Looking for interfaces…") }).font(prop(13.0)).color(TEXT_DIM));
                        }
                        for i in app.ifaces.clone() {
                            let label = i.label();
                            let (r, resp) = ui.allocate_exact_size(vec2(left_w - 60.0, 18.0), Sense::click());
                            if resp.hovered() {
                                ui.painter().rect_filled(r, 2.0, Color32::from_rgb(0x24, 0x24, 0x24));
                            }
                            let g = ui.painter().layout_no_wrap(label.clone(), prop(13.0), TEXT_MAIN);
                            ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g.clone(), TEXT_MAIN);
                            let x0 = r.left() + g.size().x + 18.0;
                            ui.painter().hline(x0..=(x0 + 70.0), r.center().y + 5.0, Stroke::new(1.0, Color32::from_rgb(0x50, 0x50, 0x50)));
                            if resp.double_clicked() {
                                app.iface_pick = i.name.clone();
                                app.start_capture_from_welcome();
                            }
                            resp.on_hover_text(crate::t!("Doppio clic: avvia la cattura su questa interfaccia", "Double click: starts the capture on this interface"));
                        }
                    });
                });
                ui.allocate_ui_with_layout(vec2(260.0, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(260.0);
                    tip_card(app, ui);
                    ui.add_space(14.0);
                    learn_card(app, ui);
                });
            });
        });
    });
    let _ = full;
}

fn tools_line(app: &App) -> String {
    match app.sh.tools() {
        Ok(t) => {
            let v = t.version.replace("TShark (Wireshark) ", "Wireshark ");
            v.split(" (").next().unwrap_or(&v).trim_end_matches('.').to_owned()
        }
        Err(_) => crate::t!("tshark non trovato", "tshark not found").into(),
    }
}

fn tips() -> [(&'static str, &'static str, &'static str); 4] {
    [
        (crate::t!("Chiedi all'agente", "Ask the agent"), crate::t!("Scrivi una domanda nella riga di comando in basso (>_): l'agente legge i pacchetti con te.", "Write a question in the command line at the bottom (>_): the agent reads the packets with you."), crate::t!("Filtra, segue i flussi e segna le prove.", "It filters, follows streams and marks the evidence.")),
        (crate::t!("Segui il flusso", "Follow the stream"), crate::t!("Chiedi «segui il flusso TCP del pacchetto selezionato» oppure clic destro in Wireshark › Segui › Flusso TCP…", "Ask «follow the TCP stream of the selected packet» or right click in Wireshark › Follow › TCP Stream…"), crate::t!("Funziona anche con UDP; HTTP si legge dentro il flusso", "It works with UDP too; HTTP is read inside the stream")),
        (crate::t!("Filtri al volo", "Filters on the fly"), crate::t!("FILTRO dns && !mdns applica un filtro qui; in Wireshark lo stesso filtro si applica da Strumenti › Wire Orchestrator Agent.", "FILTER dns && !mdns applies a filter here; in Wireshark the same filter is applied from Tools › Wire Orchestrator Agent."), crate::t!("Il filtro usa la sintassi dei display filter di Wireshark", "The filter uses the syntax of Wireshark's display filters")),
        (crate::t!("Statistiche", "Statistics"), crate::t!("«Conversazioni», «Endpoint», «Gerarchia dei protocolli» e «Traffico nel tempo» sono gli strumenti dell'agente.", "«Conversations», «Endpoints», «Protocol hierarchy» and «Traffic over time» are the agent's tools."), crate::t!("Chiedi «chi parla con chi?»", "Ask «who talks to whom?»")),
    ]
}

fn tip_card(app: &mut App, ui: &mut Ui) {
    let i = app.tip % tips().len();
    let (title, body, note) = tips()[i];
    let width = ui.available_width();
    egui::Frame::NONE.fill(TIP_TOP).corner_radius(8).inner_margin(Margin { left: 14, right: 14, top: 12, bottom: 12 }).show(ui, |ui| {
        ui.set_width(width - 28.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        let (lab, _) = ui.allocate_exact_size(vec2(146.0, 20.0), Sense::hover());
        ui.painter().rect_filled(lab, 3.0, TIP_LABEL);
        ui.painter().text(lab.center(), Align2::CENTER_CENTER, crate::t!("SUGGERIMENTO DEL GIORNO", "TIP OF THE DAY"), prop(10.5), Color32::WHITE);
        ui.label(RichText::new(title).font(prop(15.0)).color(Color32::WHITE));
        egui::Frame::NONE.fill(TIP_BODY).corner_radius(6).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add(egui::Label::new(RichText::new(body).font(prop(12.5)).color(Color32::WHITE)).wrap());
            ui.add(egui::Label::new(RichText::new(note).font(prop(12.0)).color(Color32::from_rgb(0xd8, 0xd0, 0xee))).wrap());
        });
        ui.vertical_centered(|ui| {
            let (b, br) = ui.allocate_exact_size(vec2(76.0, 22.0), Sense::click());
            ui.painter().rect_filled(b, 4.0, TIP_BOTTOM);
            ui.painter().rect_stroke(b, 4.0, Stroke::new(1.0, Color32::from_rgb(0x8a, 0x7c, 0xb0)), StrokeKind::Inside);
            ui.painter().text(b.center(), Align2::CENTER_CENTER, crate::t!("Altri", "More"), prop(12.5), Color32::WHITE);
            if br.clicked() {
                app.tip += 1;
            }
            ui.add_space(4.0);
            let (dots, _) = ui.allocate_exact_size(vec2(60.0, 10.0), Sense::hover());
            for k in 0..tips().len() {
                let x = dots.left() + 8.0 + k as f32 * 15.0;
                ui.painter().circle_filled(pos2(x, dots.center().y), 3.0, if k == i { Color32::WHITE } else { Color32::from_rgb(0x9a, 0x8e, 0xbe) });
            }
        });
    });
}

fn learn_card(app: &mut App, ui: &mut Ui) {
    let width = ui.available_width();
    egui::Frame::NONE.fill(CARD).stroke(Stroke::new(1.0, CARD_LINE)).corner_radius(4).inner_margin(Margin { left: 18, right: 18, top: 18, bottom: 14 }).show(ui, |ui| {
        ui.set_width(width - 36.0);
        ui.spacing_mut().item_spacing.y = 10.0;
        ui.label(RichText::new(crate::t!("Impara", "Learn")).font(prop(24.0)).color(HEAD_GREY));
        ui.add_space(6.0);
        let (r, _) = ui.allocate_exact_size(vec2(width - 36.0, 1.0), Sense::hover());
        ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, CARD_LINE));
        for (label, question) in [(crate::t!("Filtri", "Filters"), crate::t!("Spiegami i filtri di visualizzazione di Wireshark con tre esempi utili per questa cattura.", "Explain Wireshark's display filters with three examples useful for this capture.")), (crate::t!("Cattura", "Capture"), crate::t!("Come avvio una cattura dal vivo e cosa raccogli?", "How do I start a live capture and what do you collect?")), (crate::t!("Agente", "Agent"), crate::t!("Cosa sai fare e quali strumenti usi?", "What can you do and which tools do you use?")), (crate::t!("Tasti", "Keys"), crate::t!("Elenca i comandi della riga di comando (AIUTO).", "List the commands of the command line (HELP)."))] {
            let r = ui.add(egui::Label::new(RichText::new(label).font(prop(14.0)).color(LINK).underline()).sense(Sense::click()));
            w::hand(ui, &r);
            if r.clicked() {
                app.dock.prefill(question);
            }
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (b1, r1) = ui.allocate_exact_size(vec2((width - 60.0) / 2.0, 26.0), Sense::click());
            ui.painter().rect_filled(b1, 4.0, INDIGO);
            ui.painter().text(b1.center(), Align2::CENTER_CENTER, crate::t!("Apri un file…", "Open a file…"), prop(12.5), Color32::WHITE);
            if r1.clicked() {
                app.open_dialog();
            }
            let (b2, r2) = ui.allocate_exact_size(vec2((width - 60.0) / 2.0, 26.0), Sense::click());
            ui.painter().rect_filled(b2, 4.0, RED);
            ui.painter().text(b2.center(), Align2::CENTER_CENTER, crate::t!("Avvia la cattura", "Start the capture"), prop(12.5), Color32::WHITE);
            if r2.clicked() {
                app.start_capture_from_welcome();
            }
        });
    });
}

/// Wireshark's default colouring rules, by what the row says (the first that fits).
fn row_colors(r: &crate::tshark::Row, selected: bool, marked: bool) -> (Color32, Color32) {
    let dark = Color32::from_rgb(0x12, 0x27, 0x2e);
    if selected {
        return (SEL, Color32::WHITE);
    }
    if marked {
        return (Color32::from_rgb(0x1e, 0x1e, 0x1e), Color32::WHITE);
    }
    let p = r.proto.as_str();
    if r.sev == Some(3) || r.info.contains("[Malformed") || r.info.contains("RST") && p == "TCP" {
        return if r.info.contains("RST") && p == "TCP" { (Color32::from_rgb(0xa4, 0x00, 0x00), Color32::from_rgb(0xff, 0xfc, 0x9c)) } else { (dark, Color32::from_rgb(0xf7, 0x87, 0x87)) };
    }
    if r.sev == Some(2) && p == "TCP" || r.info.starts_with("[TCP") {
        return (dark, Color32::from_rgb(0xf7, 0x87, 0x87));
    }
    match p {
        "ARP" => (Color32::from_rgb(0xfa, 0xf0, 0xd7), dark),
        "ICMP" | "ICMPv6" => (Color32::from_rgb(0xfc, 0xe0, 0xff), dark),
        "HTTP" => (Color32::from_rgb(0xe4, 0xff, 0xc7), dark),
        "NBNS" | "SMB" | "SMB2" => (Color32::from_rgb(0xfe, 0xfe, 0xd0), dark),
        "IGMP" | "OSPF" | "RIP" => (Color32::from_rgb(0xff, 0xf3, 0xd6), dark),
        "DNS" | "MDNS" | "UDP" | "QUIC" | "NTP" | "DHCP" | "SSDP" | "LLMNR" => (Color32::from_rgb(0xda, 0xee, 0xff), dark),
        "TCP" | "TLSv1.2" | "TLSv1.3" | "TLSv1" | "TLSv1.1" | "SSL" | "HTTP2" | "SSH" => {
            if r.info.contains("[SYN") || r.info.contains("[FIN") { (Color32::from_rgb(0xa0, 0xa0, 0xa0), dark) } else { (Color32::from_rgb(0xe7, 0xe6, 0xff), dark) }
        }
        _ => (Color32::from_rgb(0xff, 0xff, 0xff), Color32::from_rgb(0x2a, 0x2a, 0x2a)),
    }
}

fn cols() -> [(&'static str, f32); 7] {
    [("No.", 62.0), (crate::t!("Tempo", "Time"), 96.0), (crate::t!("Origine", "Source"), 160.0), (crate::t!("Destinazione", "Destination"), 160.0), (crate::t!("Protocollo", "Protocol"), 72.0), (crate::t!("Lunghezza", "Length"), 66.0), ("Info", 0.0)]
}

/// The packet list and the details line.
pub fn packets(app: &mut App, ui: &mut Ui) {
    let sh = app.sh.clone();
    let full = ui.max_rect();
    let details_h = 92.0;
    let list = Rect::from_min_max(full.min, pos2(full.right(), full.bottom() - details_h));
    let details = Rect::from_min_max(pos2(full.left(), list.bottom()), full.max);
    ui.advance_cursor_after_rect(full);
    {
        let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(list).layout(Layout::top_down(Align::Min)).id_salt("packet-list"));
        lui.set_clip_rect(list);
        packet_list(app, &mut lui, list);
    }
    let p = ui.painter();
    p.rect_filled(details, 0.0, CHROME);
    p.hline(details.x_range(), details.top(), Stroke::new(1.0, Color32::from_rgb(0x40, 0x40, 0x40)));
    let st = sh.st();
    let mut y = details.top() + 10.0;
    let x = details.left() + 12.0;
    match st.selected.and_then(|n| st.row(n)) {
        Some(r) => {
            p.text(pos2(x, y), Align2::LEFT_TOP, crate::tf!("Pacchetto {}  ·  {}  →  {}  ·  {}  ·  {} byte  ·  t = {:.6} s", "Packet {}  ·  {}  →  {}  ·  {}  ·  {} bytes  ·  t = {:.6} s", r.n, r.src, r.dst, r.proto, r.len, r.t), prop(13.0), TEXT_MAIN);
            y += 20.0;
            p.text(pos2(x, y), Align2::LEFT_TOP, w::clip(&crate::redact::line(&r.info), 160), mono(12.0), TEXT_DIM);
            y += 20.0;
            let m = st.marks.get(&r.n);
            let mark = match m {
                Some(m) if m.marked => format!("Segnato{}", m.comment.as_deref().map(|c| format!(" — {c}")).unwrap_or_default()),
                Some(m) if m.comment.is_some() => format!("Commento: {}", m.comment.clone().unwrap_or_default()),
                _ => crate::t!("Non segnato (SEGNA per segnarlo; l'agente lo studia con wire_packet)", "Not marked (MARK to mark it; the agent studies it with wire_packet)").to_owned(),
            };
            p.text(pos2(x, y), Align2::LEFT_TOP, mark, prop(12.0), if m.is_some_and(|m| m.marked) { GREEN } else { TEXT_FAINT });
            if let Some(s) = r.tcp_stream.map(|s| crate::tf!("flusso TCP {s}", "TCP stream {s}")).or(r.udp_stream.map(|s| crate::tf!("flusso UDP {s}", "UDP stream {s}"))) {
                p.text(pos2(details.right() - 12.0, details.top() + 10.0), Align2::RIGHT_TOP, s, prop(12.0), TEXT_DIM);
            }
        }
        None => {
            p.text(pos2(x, y), Align2::LEFT_TOP, crate::t!("Nessun pacchetto selezionato: clic su una riga, oppure VAI <numero>.", "No packet selected: click a row, or GOTO <number>."), prop(13.0), TEXT_DIM);
        }
    }
}

fn packet_list(app: &mut App, ui: &mut Ui, list: Rect) {
    let sh = app.sh.clone();
    let (displayed, selected, generation, reveal) = {
        let mut st = sh.st();
        let reveal = st.reveal.take();
        (st.displayed.clone(), st.selected, st.generation, reveal)
    };
    let _ = generation;
    let width = list.width();
    let header = Rect::from_min_size(list.min, vec2(width, HEADER_ROW_H));
    ui.painter().rect_filled(header, 0.0, Color32::from_rgb(0x32, 0x32, 0x32));
    let mut x = header.left() + 6.0;
    for (name, cw) in cols() {
        let cw = if cw == 0.0 { (header.right() - x).max(40.0) } else { cw };
        ui.painter().text(pos2(x, header.center().y), Align2::LEFT_CENTER, name, prop(12.0), TEXT_MAIN);
        x += cw;
        ui.painter().vline(x - 4.0, header.y_range(), Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44)));
    }
    ui.allocate_exact_size(vec2(width, HEADER_ROW_H), Sense::hover());
    let n = displayed.len();
    let mut area = egui::ScrollArea::vertical().id_salt("packet-rows").auto_shrink([false, false]);
    if let Some(r) = reveal {
        if let Some(pos) = displayed.iter().position(|&d| d == r) {
            area = area.vertical_scroll_offset((pos as f32 * ROW_H - list.height() / 2.0).max(0.0));
        }
    }
    let mut click: Option<u32> = None;
    area.show_rows(ui, ROW_H, n, |ui, range| {
        let st = sh.st();
        for i in range {
            let num = displayed[i];
            let Some(r) = st.row(num) else { continue };
            let (rect, resp) = ui.allocate_exact_size(vec2(width, ROW_H), Sense::click());
            let marked = st.is_marked(num);
            let (bg, fg) = row_colors(r, selected == Some(num), marked);
            ui.painter().rect_filled(rect, 0.0, bg);
            let mut x = rect.left() + 6.0;
            let cells = [r.n.to_string(), format!("{:.6}", r.t), r.src.clone(), r.dst.clone(), r.proto.clone(), r.len.to_string(), crate::redact::line(&r.info)];
            for (k, (_, cw)) in cols().iter().enumerate() {
                let cw = if *cw == 0.0 { (rect.right() - x).max(40.0) } else { *cw };
                let text = if marked && k == 0 { format!("● {}", cells[k]) } else { cells[k].clone() };
                let g = w::truncated(ui, &text, mono(12.0), fg, cw - 8.0);
                ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
                x += cw;
            }
            if resp.clicked() {
                click = Some(num);
            }
        }
    });
    if let Some(num) = click {
        sh.select(num);
    }
}
