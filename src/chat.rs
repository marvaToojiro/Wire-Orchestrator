// SPDX-License-Identifier: GPL-2.0-or-later
//! The side panel: the agent's chat as it looks and as it works. A card on the window's
//! background with its header (grip, «Assistente», new chat, «…», minimise, close), the agent
//! and model dropdowns with Connetti/Arresta/Riprova, then the conversation (or, in a new chat,
//! the agent picker and the intro at the bottom), then the composer at the bottom.

use crate::window::App;
use crate::dock::{Decision, Item, Perms, Phase, Pick};
use crate::style::*;
use crate::widgets::{self as w, Glyph, ToolState};
use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, CornerRadius, Key, KeyboardShortcut, Layout, Margin, Modifiers, Popup, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

const INTRO: &str = "L'agente lavora sulla cattura aperta nella finestra (quella esportata da Wireshark, un file o una cattura dal vivo). Vedi quello che cambia mentre lo fa (filtri, segni, pacchetti aperti), e ogni messaggio si annulla in un solo passo. Cosa può fare senza chiedere si imposta in Preferenze › Assistente.";

#[derive(Default)]
struct Acts {
    answers: Vec<(usize, Decision)>,
    undo: Option<usize>,
    toggle_tool: Option<usize>,
    copy: Option<String>,
    remove_queued: Option<usize>,
    edit_queued: Option<usize>,
    save_edit: bool,
    cancel_edit: bool,
    send_queue_now: bool,
}

/// The panel.
pub fn show(app: &mut App, ui: &mut Ui) {
    let sh = app.sh.clone();
    let ctx = ui.ctx().clone();
    let full = ui.max_rect();
    ui.advance_cursor_after_rect(full);
    let painter = ui.painter().clone();
    painter.rect_filled(full, 0.0, BACK);
    let minimized = app.dock.minimized;
    let mut card = Rect::from_min_max(pos2(full.left() + 4.0, full.top() + 6.0), pos2(full.right() - 6.0, full.bottom() - 6.0));
    if minimized {
        card.max.y = card.top() + HEADER_H;
    }
    painter.rect_filled(card, 10.0, CARD_BG);
    let mut cui = ui.new_child(UiBuilder::new().max_rect(card).layout(Layout::top_down(Align::Min)).id_salt("chat-card"));
    chat_style(&mut cui);
    cui.spacing_mut().item_spacing.y = 0.0;
    header(app, &mut cui);
    if !app.dock.minimized && !minimized {
        controls(app, &mut cui);
        let top = cui.min_rect().bottom();
        let comp_id = egui::Id::new("chat-composer-h");
        let comp_h: f32 = ctx.data(|d| d.get_temp(comp_id)).unwrap_or(112.0);
        let comp_top = (card.bottom() - comp_h).max(top + 80.0);
        let comp_rect = Rect::from_min_max(pos2(card.left(), comp_top), card.max);
        let body = Rect::from_min_max(pos2(card.left(), top), pos2(card.right(), comp_top));
        {
            let mut bui = cui.new_child(UiBuilder::new().max_rect(body).layout(Layout::top_down(Align::Min)).id_salt("chat-body"));
            bui.set_clip_rect(body.intersect(cui.clip_rect()));
            body_view(app, &mut bui);
        }
        painter.rect_filled(comp_rect, CornerRadius { nw: 0, ne: 0, sw: 10, se: 10 }, FIELD);
        painter.hline(comp_rect.x_range(), comp_rect.top(), Stroke::new(1.0, BORDER));
        let mut kui = cui.new_child(UiBuilder::new().max_rect(comp_rect).layout(Layout::top_down(Align::Min)).id_salt("chat-composer"));
        let used = composer(app, &mut kui);
        if (used - comp_h).abs() > 0.5 {
            ctx.data_mut(|d| d.insert_temp(comp_id, used));
            ctx.request_repaint();
        }
    }
    painter.rect_stroke(card, 10.0, Stroke::new(1.0, BORDER), StrokeKind::Inside);
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::L)) {
        if app.dock.items.is_empty() {
            app.dock.reset();
        } else {
            app.dock.confirm_new = true;
        }
    }
    new_chat_modal(app, &ctx);
    if !app.quiet && !app.dock.items.is_empty() {
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
    let _ = sh;
}

/// The header: grip, «Assistente», and on the right new chat, «…», minimise and close.
fn header(app: &mut App, ui: &mut Ui) {
    let sh = app.sh.clone();
    let waiting = app.dock.waiting_answer();
    let ink = if waiting { ACCENT } else { INK };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEADER_H), Sense::hover());
    let mut hui = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(rect.left() + 6.0, rect.top()), pos2(rect.right() - 6.0, rect.bottom()))).layout(Layout::left_to_right(Align::Center)));
    hui.spacing_mut().item_spacing.x = 6.0;
    w::grip(&mut hui);
    hui.label(RichText::new("Assistente").font(plex_semibold(14.0)).color(ink));
    hui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        if icon(ui, Glyph::Close, "Chiudi l'assistente", ink).clicked() {
            app.dock.open = false;
            app.dock.save(&sh);
        }
        let min = app.dock.minimized;
        if icon(ui, if min { Glyph::Restore } else { Glyph::Minimize }, if min { "Espandi l'assistente" } else { "Riduci a una striscia" }, ink).clicked() {
            app.dock.minimized = !min;
        }
        let more = icon(ui, Glyph::More, "Altre azioni", ink);
        w::popup(&more, 260.0, false, |ui| {
            if w::menu_row_key(ui, "Nuova chat", "Cmd+Maiusc+L", false).clicked() {
                if app.dock.items.is_empty() {
                    app.dock.reset();
                } else {
                    app.dock.confirm_new = true;
                }
            }
            if w::menu_row(ui, "Copia la conversazione", false).clicked() {
                ui.ctx().copy_text(app.dock.transcript_text());
            }
            if w::menu_row(ui, "Mostra la cronologia comandi", false).clicked() {
                app.dock.history_open = true;
                app.dock.unseen = false;
            }
            w::menu_sep(ui);
            if w::menu_row(ui, "Impostazioni IA…", false).clicked() {
                app.dock.settings_open = true;
            }
            if w::menu_row(ui, "Mostra il registro dell'agente", false).clicked() {
                reveal_log();
            }
        });
        let (sep, _) = ui.allocate_exact_size(vec2(7.0, 20.0), Sense::hover());
        ui.painter().vline(sep.center().x, sep.y_range(), Stroke::new(1.0, BORDER));
        if icon(ui, Glyph::NewChat, "Nuova chat (Cmd+Maiusc+L)", ink).clicked() {
            if app.dock.items.is_empty() {
                app.dock.reset();
            } else {
                app.dock.confirm_new = true;
            }
        }
    });
    if !app.dock.minimized {
        w::rule(ui);
    }
}

/// The agent's log folder, in the system's file manager.
pub fn reveal_log() {
    let d = crate::api::log_path().parent().map(std::path::Path::to_path_buf).unwrap_or_else(crate::state::support_dir);
    let _ = std::fs::create_dir_all(&d);
    crate::reveal(&d);
}

/// The agent and model dropdowns, then Connetti, Arresta or Riprova on a row of their own.
fn controls(app: &mut App, ui: &mut Ui) {
    let sh = app.sh.clone();
    egui::Frame::NONE.inner_margin(Margin { left: 9, right: 9, top: 9, bottom: 4 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let choices = app.dock.choices();
        let current = app.dock.choice();
        let cur_id = current.as_ref().map(|c| c.id());
        let show_model = app.dock.phase == Phase::Ready || !app.dock.models.is_empty();
        ui.horizontal(|ui| {
            let avail = ui.available_width();
            let agent_w = if show_model { (avail - 76.0).min(260.0) } else { avail.min(260.0) }.max(100.0);
            let title = current.as_ref().map(|c| c.title()).unwrap_or_else(|| "Nessun agente".into());
            let r = w::dropdown(ui, "agent", &title, agent_w);
            w::popup(&r, agent_w.max(220.0), false, |ui| {
                for c in &choices {
                    let id = c.id();
                    if w::menu_row(ui, &c.title(), cur_id.as_deref() == Some(id.as_str())).clicked() {
                        app.dock.set_agent(&sh, &id);
                    }
                }
                if !choices.is_empty() {
                    w::menu_sep(ui);
                }
                if w::menu_row(ui, "Aggiungi agente…", false).clicked() {
                    app.dock.settings_open = true;
                    app.dock.form.open = true;
                }
                if w::menu_row(ui, "Impostazioni IA…", false).clicked() {
                    app.dock.settings_open = true;
                }
            });
            if show_model {
                let name = app.dock.model_name();
                let r = w::dropdown(ui, "model", &name, 70.0);
                let models = app.dock.models.clone();
                let cur = app.dock.model_current.clone();
                w::popup(&r, 250.0, false, |ui| {
                    if models.is_empty() {
                        egui::Frame::NONE.inner_margin(Margin::symmetric(8, 6)).show(ui, |ui| {
                            w::text(ui, &format!("Modello: {name}. L'agente non elenca altri modelli: si cambia in Preferenze › Assistente."), plex(CAPTION), DIM);
                        });
                        if w::menu_row(ui, "Impostazioni IA…", false).clicked() {
                            app.dock.settings_open = true;
                        }
                    }
                    for (v, n) in &models {
                        if w::menu_row(ui, if n.is_empty() { v } else { n }, *v == cur).clicked() {
                            app.dock.set_model(&sh, v);
                        }
                    }
                });
            }
        });
        ui.horizontal(|ui| {
            match app.dock.phase {
                Phase::Off => {
                    if w::button(ui, "Connetti").on_hover_text("Avvia l'agente ora; anche il primo messaggio lo avvia").clicked() {
                        app.dock.connect(&sh);
                    }
                }
                Phase::Starting | Phase::Ready => {
                    if w::button(ui, "Arresta").on_hover_text("Chiude la sessione con l'agente; la conversazione resta").clicked() {
                        app.dock.disconnect();
                    }
                }
                Phase::Failed => {
                    if w::button(ui, "Riprova").clicked() {
                        app.dock.connect(&sh);
                    }
                }
            }
            if app.dock.phase == Phase::Starting {
                let (_, s) = app.dock.status();
                ui.label(RichText::new(s).font(plex(CAPTION)).color(DIM));
            }
        });
    });
}

/// Between the controls and the composer: the conversation, or a new chat's picker and intro.
fn body_view(app: &mut App, ui: &mut Ui) {
    if app.dock.items.is_empty() && !app.dock.busy() && app.dock.queued.is_empty() {
        let rect = ui.max_rect();
        egui::Frame::NONE.inner_margin(Margin { left: 9, right: 9, top: 10, bottom: 0 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            picker(app, ui);
        });
        let used = ui.min_rect().bottom();
        let rest = Rect::from_min_max(pos2(rect.left() + 9.0, used + 8.0), pos2(rect.right() - 9.0, rect.bottom() - 12.0));
        if rest.height() > 90.0 {
            let mut iui = ui.new_child(UiBuilder::new().max_rect(rest).layout(Layout::bottom_up(Align::Min)));
            iui.spacing_mut().item_spacing.y = 8.0;
            w::text(&mut iui, "Scrivi la tua richiesta nella casella del messaggio.", plex(MSG), INK);
            w::text(&mut iui, "I dati vengono inviati solo all'agente che esegui, con il tuo account.", plex(CAPTION), DIM);
            w::text(&mut iui, INTRO, plex(MSG), DIM);
        }
        return;
    }
    let scroll_down = std::mem::take(&mut app.dock.scroll_down);
    ScrollArea::vertical().id_salt("chat-scroll").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
        egui::Frame::NONE.inner_margin(Margin { left: 9, right: 9, top: 10, bottom: 12 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 10.0;
            transcript(app, ui);
        });
        if scroll_down {
            ui.scroll_to_cursor(Some(Align::BOTTOM));
        }
    });
}

/// A new chat's agent picker.
fn picker(app: &mut App, ui: &mut Ui) {
    let sh = app.sh.clone();
    let choices = app.dock.choices();
    ui.spacing_mut().item_spacing.y = 6.0;
    if choices.is_empty() {
        ui.add_space(18.0);
        w::empty(ui, "Configura un assistente", "Aggiungi un servizio con la tua chiave (Anthropic, OpenAI, OpenRouter, Mistral, Gemini, DeepSeek), un modello su questo computer (LM Studio, Ollama) o installa un agente (Claude Code, Codex, OpenCode, Gemini CLI).", |ui| {
            if w::primary_button(ui, "Aggiungi agente…").clicked() {
                app.dock.settings_open = true;
                app.dock.form.open = true;
            }
        });
        return;
    }
    let current = app.dock.choice().map(|c| c.id());
    ui.horizontal(|ui| {
        ui.set_min_height(CONTROL_H);
        ui.label(RichText::new("Agente").font(plex(MSG)).color(INK));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if w::button(ui, "Aggiorna").on_hover_text("Cerca di nuovo gli agenti installati su questo computer").clicked() {
                app.dock.checked = None;
                app.dock.refresh_agents();
            }
            if w::button(ui, "Aggiungi agente…").clicked() {
                app.dock.settings_open = true;
                app.dock.form.open = true;
            }
        });
    });
    for c in &choices {
        let id = c.id();
        if pick_row(ui, &c.title(), current.as_deref() == Some(id.as_str())).clicked() {
            app.dock.set_agent(&sh, &id);
        }
    }
    let missing: Vec<crate::acp::AgentKind> = crate::acp::AGENTS.iter().filter(|a| !app.dock.available.contains(&a.id)).copied().collect();
    if !missing.is_empty() {
        ui.add_space(2.0);
        if w::section_header(ui, "Non installato", None, app.dock.show_missing) {
            app.dock.show_missing = !app.dock.show_missing;
        }
        if app.dock.show_missing {
            for k in missing {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(20.0);
                    ui.label(RichText::new(k.title).font(plex(LABEL)).color(DIM));
                    ui.label(RichText::new(format!("installalo e accedi: {}", k.login)).font(plex(SMALL)).color(FAINT));
                });
            }
        }
    }
}

fn pick_row(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, CONTROL_H), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 6.0, ACCENT_SOFT);
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, ACCENT), StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(rect, 6.0, HOVER);
    }
    let g = w::truncated(ui, text, plex(MSG), INK, width - 16.0);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, INK);
    w::hand(ui, &resp);
    resp
}

/// The conversation: bubbles, prose, tool groups, plan, approvals, the end of each turn; then
/// what is happening now and the queue. Shared by the panel and the command history.
pub fn transcript(app: &mut App, ui: &mut Ui) {
    let mut acts = Acts::default();
    {
        let d = &mut app.dock;
        d.sync_times();
        let busy = d.busy();
        let folded = d.thinking_folded;
        let n = d.items.len();
        let mut i = 0;
        while i < n {
            if is_row(&d.items[i]) {
                let start = i;
                while i < n && is_row(&d.items[i]) {
                    i += 1;
                }
                w::tool_group(ui, |ui| {
                    for k in start..i {
                        tool_item(ui, k, &d.items[k], d.times[k].elapsed().as_secs_f64(), d.open_tools.contains(&k), &mut acts);
                    }
                });
                continue;
            }
            let secs = d.times[i].elapsed().as_secs_f64();
            let last = i + 1 == n;
            match &d.items[i] {
                Item::User { text, chips } => user_bubble(ui, text, chips, secs, &mut acts),
                Item::Text(t) => {
                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing.y = 5.0;
                        markdown(ui, t);
                        if !(busy && last) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if w::small_button(ui, "Copia messaggio").clicked() {
                                    acts.copy = Some(t.clone());
                                }
                                ui.label(RichText::new(w::ago(secs)).font(plex(SMALL)).color(FAINT));
                            });
                        }
                    });
                }
                Item::Thought(t) => thought(ui, i, t, folded, busy && last),
                Item::Plan(p) => plan_card(ui, p),
                Item::Note(t) => {
                    w::text(ui, t, plex(CAPTION), DIM);
                }
                Item::Error(t) => {
                    w::banner(ui, w::Tone::Error, |ui| w::text(ui, t, plex(LABEL), INK));
                }
                Item::Done { cost, secs, answered, changes, snapshot, undone } => {
                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        if *changes > 0 {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.add(egui::Label::new(RichText::new(format!("Modifiche: {changes}, un solo passo di annullamento")).font(plex(CAPTION)).color(DIM)).truncate());
                                if *undone {
                                    ui.label(RichText::new("(annullate)").font(plex(CAPTION)).color(FAINT));
                                } else {
                                    let b = egui::Button::new(RichText::new("Annulla queste modifiche").font(plex(LABEL))).truncate().min_size(vec2(0.0, 26.0));
                                    let r = ui.add_enabled(snapshot.is_some() && !busy, b).on_hover_text("Annulla queste modifiche: rimette la finestra com'era prima di questo messaggio (file o cattura, filtro, segni e commenti, selezione)");
                                    w::hand(ui, &r);
                                    if r.clicked() {
                                        acts.undo = Some(i);
                                    }
                                }
                            });
                        }
                        let mut line = if *answered { format!("Risposto in {}", w::span(*secs)) } else { format!("Terminato dopo {}", w::span(*secs)) };
                        if *cost > 0.0 {
                            line.push_str(&format!(" · {cost:.4} $"));
                        }
                        ui.label(RichText::new(line).font(plex(SMALL)).color(DIM));
                    });
                }
                Item::Perm { tool, title, detail, answered, .. } => perm_card(ui, i, tool, title, detail, answered, &mut acts),
                Item::Tool { .. } | Item::Did { .. } | Item::Cmd { .. } => {}
            }
            i += 1;
        }
        if busy {
            let text = if d.waiting_answer() {
                "In attesa della tua risposta".to_owned()
            } else if d.stopping.is_some() {
                "Arresto…".to_owned()
            } else if d.phase == Phase::Starting {
                if d.status_note.is_empty() { "Avvio dell'agente…".to_owned() } else { w::clip(&d.status_note, 80) }
            } else {
                format!("Sta pensando da {}", w::span(d.turn.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0)))
            };
            ui.label(RichText::new(text).font(plex(CAPTION)).color(DIM));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        let stopped = d.stopped;
        for (k, q) in d.queued.iter().enumerate() {
            egui::Frame::NONE.fill(CARD_BG).stroke(Stroke::new(1.0, ACCENT)).corner_radius(6).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                let editing = d.editing.as_ref().is_some_and(|(e, _)| *e == k);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("In coda").font(plex_semibold(CAPTION)).color(ACCENT));
                    if stopped {
                        ui.label(RichText::new("arrestato, non inviato").font(plex(SMALL)).color(FAINT));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if w::small_button(ui, "×").on_hover_text("Togli dalla coda").clicked() {
                            acts.remove_queued = Some(k);
                        }
                        if !editing && w::small_button(ui, "Modifica").clicked() {
                            acts.edit_queued = Some(k);
                        }
                    });
                });
                match &mut d.editing {
                    Some((e, t)) if *e == k => {
                        ui.add(egui::TextEdit::multiline(t).desired_rows(2).desired_width(f32::INFINITY).font(plex(MSG)).text_color(INK));
                        ui.horizontal(|ui| {
                            if w::primary_button(ui, "Salva").clicked() {
                                acts.save_edit = true;
                            }
                            if w::button(ui, "Annulla").clicked() {
                                acts.cancel_edit = true;
                            }
                        });
                    }
                    _ => {
                        ui.add(egui::Label::new(RichText::new(&q.text).font(plex(MSG)).color(INK)).wrap());
                        if !q.chips.is_empty() {
                            ui.label(RichText::new(q.chips.join(" · ")).font(plex(SMALL)).color(FAINT));
                        }
                    }
                }
            });
        }
        if !d.queued.is_empty() && (busy || stopped) {
            let tip = if busy { "Arresta il lavoro in corso e invia subito il primo messaggio in coda (Cmd+Invio)" } else { "Invia il primo messaggio in coda" };
            if w::button(ui, "Invia subito").on_hover_text(tip).clicked() {
                acts.send_queue_now = true;
            }
        }
    }
    let ctx = ui.ctx().clone();
    apply(app, &ctx, acts);
}

fn is_row(it: &Item) -> bool {
    matches!(it, Item::Tool { .. } | Item::Did { .. } | Item::Cmd { .. })
}

/// The person's message: a blue bubble on the right with what went with it.
fn user_bubble(ui: &mut Ui, text: &str, chips: &[String], secs: f64, acts: &mut Acts) {
    let avail = ui.available_width();
    let max_inner = (avail * 0.86 - 22.0).max(80.0);
    let when = w::ago(secs);
    let (tw, foot_w, chips_w) = {
        let p = ui.painter();
        let tw = p.layout(text.to_owned(), plex(MSG), INK, max_inner).size().x;
        let foot = p.layout_no_wrap(when.clone(), plex(SMALL), FAINT).size().x + 6.0 + p.layout_no_wrap("Copia messaggio".into(), plex(LABEL), INK).size().x + 12.0;
        let chips: f32 = chips.iter().map(|c| p.layout_no_wrap(c.clone(), plex(SMALL), INK).size().x + 18.0).sum();
        (tw, foot, chips)
    };
    let inner = tw.max(foot_w).max(chips_w).min(max_inner).ceil() + 1.0;
    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
        egui::Frame::NONE.fill(ACCENT_SOFT).corner_radius(CornerRadius { nw: 10, ne: 10, sw: 10, se: 3 }).inner_margin(Margin::symmetric(11, 8)).show(ui, |ui| {
            ui.set_width(inner);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                if !chips.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                        for c in chips {
                            egui::Frame::NONE.fill(Color32::from_rgba_unmultiplied(15, 22, 32, 110)).corner_radius(9).inner_margin(Margin::symmetric(7, 1)).show(ui, |ui| {
                                ui.label(RichText::new(c).font(plex(SMALL)).color(SELECTED_INK));
                            });
                        }
                    });
                }
                ui.add(egui::Label::new(RichText::new(text).font(plex(MSG)).color(INK)).wrap().selectable(true));
                ui.allocate_ui_with_layout(vec2(inner, 22.0), Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if w::small_button(ui, "Copia messaggio").clicked() {
                        acts.copy = Some(text.to_owned());
                    }
                    ui.label(RichText::new(when).font(plex(SMALL)).color(FAINT));
                });
            });
        });
    });
}

fn tool_item(ui: &mut Ui, k: usize, item: &Item, secs: f64, open: bool, acts: &mut Acts) {
    let (state, summary, args, result) = match item {
        Item::Tool { name, summary, state, args, result, .. } => (*state, if summary.is_empty() { crate::tools::tool_label(name) } else { summary.clone() }, args.as_str(), result.as_str()),
        Item::Did { tool, text, ok, outside, args, result } => {
            let what = if text.is_empty() { crate::tools::tool_label(tool) } else { w::clip(text, 120) };
            let what = if *outside { format!("Da un altro agente: {what}") } else { what };
            (if *ok { ToolState::Done } else { ToolState::Failed }, what, args.as_str(), result.as_str())
        }
        Item::Cmd { text, result, ok } => (if *ok { ToolState::Done } else { ToolState::Failed }, format!(">_ {text}"), "", result.as_str()),
        _ => return,
    };
    let raw = !summary.contains(' ') && summary.contains('_');
    if tool_row(ui, state, &summary, raw, secs, open).clicked() {
        acts.toggle_tool = Some(k);
    }
    if open {
        egui::Frame::NONE.inner_margin(Margin { left: 8, right: 8, top: 2, bottom: 6 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            if !args.trim().is_empty() {
                ui.label(RichText::new("Argomenti").font(plex_semibold(SMALL)).color(DIM));
                w::tool_detail(ui, args);
            }
            if !result.trim().is_empty() {
                ui.label(RichText::new("Risultato").font(plex_semibold(SMALL)).color(DIM));
                w::tool_detail(ui, result);
            } else if matches!(state, ToolState::Pending | ToolState::Running) {
                ui.label(RichText::new("In attesa del risultato…").font(plex(SMALL)).color(FAINT));
            }
        });
    }
}

/// A tool row: the status mark, what it does, «24 s fa», the state, «Dettagli» and a chevron.
fn tool_row(ui: &mut Ui, state: ToolState, summary: &str, raw: bool, secs: f64, open: bool) -> Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    let p = ui.painter().clone();
    let cy = rect.center().y;
    if state == ToolState::Failed {
        p.rect_filled(rect, 5.0, if resp.hovered() { Color32::from_rgb(124, 56, 60) } else { ERROR_FILL });
    } else if resp.hovered() {
        p.rect_filled(rect, 5.0, HOVER);
    }
    w::paint_tool_status(ui, Rect::from_center_size(pos2(rect.left() + 14.0, cy), vec2(15.0, 15.0)), state);
    let mut x = rect.right() - 10.0;
    w::small_chevron(&p, pos2(x, cy), DIM, if open { w::Dir::Down } else { w::Dir::Right });
    x -= 12.0;
    let (word, color) = match state {
        ToolState::Pending => ("in attesa", DIM),
        ToolState::Running => ("in esecuzione", ACCENT),
        ToolState::Done => ("completato", SUCCESS),
        ToolState::Failed => ("non riuscito", ERROR),
    };
    let details = p.layout_no_wrap("Dettagli".into(), plex(CAPTION), DIM);
    let wg = p.layout_no_wrap(word.into(), plex(CAPTION), color);
    let tg = p.layout_no_wrap(w::ago(secs), plex(CAPTION), FAINT);
    let left = rect.left() + 28.0;
    let fixed = details.size().x + 10.0 + wg.size().x + 10.0 + tg.size().x + 10.0;
    let show_time = x - fixed - left > 70.0;
    let show_details = x - (fixed - tg.size().x - 10.0) - left > 70.0;
    if show_details {
        x -= details.size().x;
        p.galley(pos2(x, cy - details.size().y / 2.0), details, DIM);
        x -= 10.0;
    }
    x -= wg.size().x;
    p.galley(pos2(x, cy - wg.size().y / 2.0), wg, color);
    x -= 10.0;
    if show_time {
        x -= tg.size().x;
        p.galley(pos2(x, cy - tg.size().y / 2.0), tg, FAINT);
        x -= 10.0;
    }
    let font = if raw { plex_mono(LABEL) } else { plex(LABEL) };
    let g = w::truncated(ui, summary, font, INK, x - left);
    p.galley(pos2(left, cy - g.size().y / 2.0), g, INK);
    w::hand(ui, &resp);
    resp
}

/// The model's reasoning: «Ragionamento», folded or not as the preferences say.
fn thought(ui: &mut Ui, i: usize, text: &str, folded: bool, live: bool) {
    let id = egui::Id::new(("chat-thought", i));
    let open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(!folded);
    let label = if live { "Sta ragionando…" } else { "Ragionamento" };
    let g = ui.painter().layout_no_wrap(label.into(), plex(CAPTION), DIM);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 18.0, 20.0), Sense::click());
    let ink = if resp.hovered() { INK } else { DIM };
    w::small_chevron(ui.painter(), pos2(rect.left() + 5.0, rect.center().y), ink, if open { w::Dir::Down } else { w::Dir::Right });
    ui.painter().galley(pos2(rect.left() + 16.0, rect.center().y - g.size().y / 2.0), g, ink);
    w::hand(ui, &resp);
    if resp.clicked() {
        ui.data_mut(|d| d.insert_temp(id, !open));
    }
    if open {
        let r = egui::Frame::NONE.inner_margin(Margin { left: 12, right: 0, top: 0, bottom: 0 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(text.trim()).font(plex(CAPTION)).color(DIM)).wrap().selectable(true));
        });
        let r = r.response.rect;
        ui.painter().vline(r.left() + 4.0, r.y_range(), Stroke::new(2.0, RULE));
    }
}

/// The plan: its steps, each with its mark.
fn plan_card(ui: &mut Ui, plan: &[(String, String)]) {
    let done = plan.iter().filter(|(_, s)| matches!(s.as_str(), "done" | "completed")).count();
    egui::Frame::NONE.fill(CARD_BG).stroke(Stroke::new(1.0, RULE)).corner_radius(8).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Piano").font(plex_semibold(LABEL)).color(INK));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{done} di {}", plan.len())).font(plex(SMALL)).color(DIM));
            });
        });
        for (text, status) in plan {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let (r, _) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::hover());
                let c = pos2(r.center().x, r.top() + 9.0);
                let p = ui.painter();
                let finished = matches!(status.as_str(), "done" | "completed");
                match status.as_str() {
                    "done" | "completed" => {
                        p.circle_filled(c, 6.5, SUCCESS_FILL);
                        w::check_glyph(p, Rect::from_center_size(c, vec2(7.5, 7.5)), SUCCESS);
                    }
                    "doing" | "in_progress" => {
                        p.circle_stroke(c, 5.5, Stroke::new(1.5, ACCENT));
                        p.circle_filled(c, 2.5, ACCENT);
                    }
                    "stopped" | "cancelled" => {
                        p.circle_stroke(c, 5.5, Stroke::new(1.0, FAINT));
                        p.line_segment([c + vec2(-2.5, 0.0), c + vec2(2.5, 0.0)], Stroke::new(1.4, FAINT));
                    }
                    _ => {
                        p.circle_stroke(c, 5.5, Stroke::new(1.0, DIM));
                    }
                }
                ui.add(egui::Label::new(RichText::new(text).font(plex(LABEL)).color(if finished { DIM } else { INK })).wrap());
            });
        }
    });
}

/// The approval card: what the agent wants to do, then Nega, Consenti sempre, Consenti una volta.
fn perm_card(ui: &mut Ui, i: usize, tool: &str, title: &str, detail: &str, answered: &Option<String>, acts: &mut Acts) {
    w::approval(ui, "Consentire questa azione all'agente?", |ui| {
        let what = if title.is_empty() { crate::tools::tool_label(tool) } else { title.to_owned() };
        egui::Frame::NONE.fill(FIELD).stroke(Stroke::new(1.0, FIELD_LINE)).corner_radius(6).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(&what).font(plex(LABEL)).color(INK)).wrap());
        });
        let detail = detail.trim();
        if !detail.is_empty() && detail != what && answered.is_none() {
            w::text(ui, &w::clip(detail, 300), plex_mono(SMALL), DIM);
        }
        match answered {
            Some(a) => {
                w::text(ui, a, plex(LABEL), FAINT);
            }
            None => {
                ui.horizontal(|ui| {
                    if w::button(ui, "Nega").clicked() {
                        acts.answers.push((i, Decision::Deny));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if w::primary_button(ui, "Consenti una volta").clicked() {
                            acts.answers.push((i, Decision::Once));
                        }
                        if w::button(ui, "Consenti sempre").on_hover_text("Non chiede più per questo strumento (Preferenze › Assistente › Sempre consentito)").clicked() {
                            acts.answers.push((i, Decision::Always));
                        }
                    });
                });
            }
        }
    });
}

fn apply(app: &mut App, ctx: &egui::Context, acts: Acts) {
    let sh = app.sh.clone();
    let mut save = false;
    for (i, d) in acts.answers {
        save |= app.dock.answer(i, d);
    }
    if save {
        app.dock.save(&sh);
    }
    if let Some(i) = acts.undo {
        if app.dock.undo_changes(&sh, i) {
            app.toast("Modifiche dell'agente annullate");
        }
    }
    if let Some(k) = acts.toggle_tool {
        if !app.dock.open_tools.remove(&k) {
            app.dock.open_tools.insert(k);
        }
    }
    if let Some(t) = acts.copy {
        ctx.copy_text(t);
        app.toast("Messaggio copiato");
    }
    let d = &mut app.dock;
    if let Some(k) = acts.edit_queued {
        if let Some(q) = d.queued.get(k) {
            d.editing = Some((k, q.text.clone()));
        }
    }
    if acts.save_edit {
        if let Some((k, t)) = d.editing.take() {
            if let Some(q) = d.queued.get_mut(k) {
                if !t.trim().is_empty() {
                    q.text = t.trim().to_owned();
                }
            }
        }
    }
    if acts.cancel_edit {
        d.editing = None;
    }
    if let Some(k) = acts.remove_queued {
        if k < d.queued.len() {
            d.queued.remove(k);
            d.editing = match d.editing.take() {
                Some((e, _)) if e == k => None,
                Some((e, t)) if e > k => Some((e - 1, t)),
                other => other,
            };
            if d.queued.is_empty() {
                d.stopped = false;
            }
        }
    }
    if acts.send_queue_now {
        d.send_queue_now();
    }
}

/// The composer: the message, then «+», the permissions and send (or stop with «Metti in
/// coda»), then «Allega vista», «Allega selezione» and «Scegli il contesto». Returns its height.
fn composer(app: &mut App, ui: &mut Ui) -> f32 {
    let busy = app.dock.busy();
    let sh = app.sh.clone();
    let r = egui::Frame::NONE.inner_margin(Margin { left: 8, right: 8, top: 6, bottom: 9 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(6.0, 7.0);
        attached(app, ui);
        let id = egui::Id::new("chat-composer-text");
        let focused = ui.ctx().memory(|m| m.has_focus(id));
        let (enter, now, esc) = if focused {
            let shift = ui.input(|i| i.modifiers.shift);
            ui.input_mut(|i| {
                let now = i.consume_key(Modifiers::COMMAND, Key::Enter);
                let enter = !shift && i.consume_key(Modifiers::NONE, Key::Enter);
                let esc = busy && i.consume_key(Modifiers::NONE, Key::Escape);
                (enter, now, esc)
            })
        } else {
            (false, false, false)
        };
        let hint = if busy { "Metti in coda un messaggio per quando l'agente avrà terminato…" } else { "Chiedi all'agente di analizzare la cattura…" };
        let hint = fit(ui, hint, plex(MSG), (ui.available_width() - 16.0).max(40.0));
        let hint = RichText::new(hint).font(plex(MSG)).color(FAINT);
        let resp = ScrollArea::vertical()
            .id_salt("chat-composer-scroll")
            .max_height(160.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut app.dock.chat_input)
                        .id(id)
                        .frame(egui::Frame::NONE)
                        .margin(Margin::symmetric(6, 8))
                        .desired_rows(1)
                        .desired_width(f32::INFINITY)
                        .font(plex(MSG))
                        .text_color(INK)
                        .hint_text(hint)
                        .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter)),
                )
            })
            .inner;
        if std::mem::take(&mut app.dock.focus_chat) {
            resp.request_focus();
        }
        let mut send: Option<bool> = if now {
            Some(true)
        } else if enter {
            Some(false)
        } else {
            None
        };
        if esc {
            app.dock.request_stop();
        }
        ui.horizontal(|ui| {
            ui.set_min_height(30.0);
            let plus = framed_icon(ui, Glyph::Plus, "Allega un file");
            w::popup(&plus, 240.0, false, |ui| {
                if w::menu_row(ui, "Scegli un file…", false).clicked() && app.dock.file_pick.is_none() {
                    app.dock.file_pick = Some(crate::pick_file("Allega un file al messaggio"));
                }
                if !app.dock.files.is_empty() && w::menu_row(ui, "Togli i file allegati", false).clicked() {
                    app.dock.files.clear();
                }
            });
            let pr = w::dropdown(ui, "perms", app.dock.perms.label(), 96.0).on_hover_text(app.dock.perms.title());
            let cur = app.dock.perms;
            w::popup(&pr, 300.0, false, |ui| {
                for p in Perms::ALL {
                    if perm_row(ui, p, p == cur).clicked() {
                        app.dock.set_perms(&sh, p);
                    }
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if busy {
                    if round_button(ui, true).on_hover_text("Arresta (Esc). I messaggi in coda restano in coda.").clicked() {
                        app.dock.request_stop();
                    }
                    if w::button_enabled(ui, !app.dock.chat_input.trim().is_empty(), "Metti in coda").on_hover_text("Invia quando l'agente avrà terminato (Invio)").clicked() {
                        send = Some(false);
                    }
                } else if round_button(ui, false).on_hover_text("Invia (Invio; Maiusc+Invio va a capo)").clicked() {
                    send = Some(false);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            w::checkbox(ui, "Allega vista", &mut app.dock.attach_view).on_hover_text("Manda con il messaggio le righe dell'elenco dei pacchetti intorno alla selezione");
            w::checkbox(ui, "Allega selezione", &mut app.dock.attach_sel).on_hover_text("Manda con il messaggio il pacchetto selezionato");
            let cr = w::button(ui, "Scegli il contesto");
            w::popup(&cr, 300.0, true, |ui| context_menu(app, ui));
        });
        if busy {
            let n = app.dock.turn_changes;
            ui.label(RichText::new(if n == 1 { "1 modifica".to_owned() } else { format!("{n} modifiche") }).font(plex(CAPTION)).color(DIM));
        }
        if let Some(now) = send {
            let text = std::mem::take(&mut app.dock.chat_input);
            if text.trim().is_empty() && !now {
                app.dock.chat_input = text;
            } else {
                submit(app, text, now);
            }
            app.dock.focus_chat = true;
        }
    });
    r.response.rect.height()
}

/// Text cut with «…» to fit one line of a width.
fn fit(ui: &Ui, text: &str, font: egui::FontId, width: f32) -> String {
    let wide = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), font.clone(), INK).size().x;
    if wide(text) <= width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = chars[..mid].iter().collect::<String>() + "…";
        if wide(&s) <= width { lo = mid } else { hi = mid - 1 }
    }
    chars[..lo].iter().collect::<String>().trim_end().to_owned() + "…"
}

/// What goes with the next message, each with its ×.
fn attached(app: &mut App, ui: &mut Ui) {
    if app.dock.picked.is_empty() && app.dock.files.is_empty() {
        return;
    }
    let mut drop_pick = None;
    let mut drop_file = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (k, p) in app.dock.picked.iter().enumerate() {
            if chip(ui, pick_label(*p)).clicked() {
                drop_pick = Some(k);
            }
        }
        for (k, f) in app.dock.files.iter().enumerate() {
            let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if chip(ui, &format!("File: {name}")).clicked() {
                drop_file = Some(k);
            }
        }
    });
    if let Some(k) = drop_pick {
        app.dock.picked.remove(k);
    }
    if let Some(k) = drop_file {
        app.dock.files.remove(k);
    }
}

fn pick_label(p: Pick) -> &'static str {
    match p {
        Pick::Marked => "Pacchetti segnati",
        Pick::Filter => "Filtro applicato",
        Pick::Stream => "Flusso selezionato",
    }
}

fn chip(ui: &mut Ui, text: &str) -> Response {
    egui::Frame::NONE
        .fill(ACCENT_SOFT)
        .corner_radius(10)
        .inner_margin(Margin { left: 8, right: 3, top: 1, bottom: 1 })
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.label(RichText::new(text).font(plex(SMALL)).color(SELECTED_INK));
            let (r, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
            let ink = if resp.hovered() { INK } else { SELECTED_INK };
            let c = r.center();
            ui.painter().line_segment([c + vec2(-3.0, -3.0), c + vec2(3.0, 3.0)], Stroke::new(1.2, ink));
            ui.painter().line_segment([c + vec2(-3.0, 3.0), c + vec2(3.0, -3.0)], Stroke::new(1.2, ink));
            w::hand(ui, &resp);
            resp.on_hover_text("Togli")
        })
        .inner
}

/// «Scegli il contesto»: the marked packets, the filter applied, the selected packet's stream.
fn context_menu(app: &mut App, ui: &mut Ui) {
    let (marked, filter, stream) = {
        let st = app.sh.st();
        (st.marked().len(), st.filter.clone(), crate::dock::selected_stream(&st).map(|(p, s, _)| format!("{} {s}", p.to_uppercase())))
    };
    egui::Frame::NONE.inner_margin(Margin::symmetric(8, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new("Cosa mandare all'agente con il messaggio").font(plex(CAPTION)).color(DIM));
        let rows = [
            (Pick::Marked, format!("Pacchetti segnati ({marked})"), marked > 0),
            (Pick::Filter, filter.as_ref().map(|f| format!("Filtro «{}»", w::clip(f, 28))).unwrap_or_else(|| "Filtro applicato (nessuno)".into()), filter.is_some()),
            (Pick::Stream, stream.as_ref().map(|s| format!("Flusso {s} del pacchetto selezionato")).unwrap_or_else(|| "Flusso del pacchetto selezionato (nessuno)".into()), stream.is_some()),
        ];
        for (pick, label, enabled) in rows {
            let mut on = app.dock.picked.contains(&pick);
            let r = ui.add_enabled_ui(enabled, |ui| w::checkbox(ui, &label, &mut on)).inner;
            if r.changed() {
                if on {
                    app.dock.picked.push(pick);
                } else {
                    app.dock.picked.retain(|p| *p != pick);
                }
            }
        }
    });
}

/// A row of the permissions menu: the choice and what it means.
fn perm_row(ui: &mut Ui, p: Perms, on: bool) -> Response {
    let width = ui.available_width();
    let (tg, ng) = {
        let painter = ui.painter();
        (painter.layout(p.label().to_owned(), plex_semibold(LABEL), INK, width - 34.0), painter.layout(p.note().to_owned(), plex(SMALL), DIM, width - 34.0))
    };
    let h = 7.0 + tg.size().y + 2.0 + ng.size().y + 7.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, h), Sense::click());
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(rect, 5.0, HOVER);
    }
    if on {
        w::check_glyph(painter, Rect::from_center_size(pos2(rect.left() + 13.0, rect.top() + 7.0 + tg.size().y / 2.0), vec2(10.0, 10.0)), SELECTED_INK);
    }
    let th = tg.size().y;
    painter.galley(pos2(rect.left() + 26.0, rect.top() + 7.0), tg, INK);
    painter.galley(pos2(rect.left() + 26.0, rect.top() + 9.0 + th), ng, DIM);
    w::hand(ui, &resp);
    resp
}

/// The send button (a blue disc with ↑) or, while working, stop (■).
fn round_button(ui: &mut Ui, stop: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    let c = rect.center();
    let p = ui.painter();
    p.circle_filled(c, 15.0, if resp.hovered() { Color32::from_rgb(82, 154, 245) } else { ACCENT });
    if stop {
        p.rect_filled(Rect::from_center_size(c, vec2(9.0, 9.0)), 1.5, ON_ACCENT);
    } else {
        let s = Stroke::new(1.8, ON_ACCENT);
        p.line_segment([c + vec2(0.0, 6.0), c + vec2(0.0, -6.0)], s);
        p.add(egui::Shape::line(vec![c + vec2(-4.8, -1.2), c + vec2(0.0, -6.0), c + vec2(4.8, -1.2)], s));
    }
    w::hand(ui, &resp);
    resp
}

/// The composer's «+»: a small framed button.
fn framed_icon(ui: &mut Ui, glyph: Glyph, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, CONTROL_H), Sense::click());
    let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&resp));
    let p = ui.painter();
    p.rect_filled(rect, 6.0, if resp.hovered() || open { HOVER } else { FIELD });
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, if resp.hovered() || open { FIELD_HOVER } else { FIELD_LINE }), StrokeKind::Inside);
    w::paint_glyph(p, rect, glyph, INK);
    w::hand(ui, &resp);
    resp.on_hover_text(tip)
}

/// A header icon in a given ink.
fn icon(ui: &mut Ui, glyph: Glyph, tip: &str, ink: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&resp));
    if resp.hovered() || open {
        ui.painter().rect_filled(rect, 6.0, HOVER);
    }
    w::paint_glyph(ui.painter(), rect, glyph, if resp.hovered() && ink == INK { Color32::WHITE } else { ink });
    w::hand(ui, &resp);
    resp.on_hover_text(tip)
}

/// «Avviare una nuova chat?»
fn new_chat_modal(app: &mut App, ctx: &egui::Context) {
    if !app.dock.confirm_new {
        return;
    }
    let mut go = false;
    let mut cancel = false;
    let m = egui::Modal::new(egui::Id::new("chat-new-confirm")).frame(egui::Frame::new().fill(CARD_BG).stroke(Stroke::new(1.0, BORDER)).corner_radius(10).inner_margin(16)).show(ctx, |ui| {
        chat_style(ui);
        ui.set_width(330.0);
        ui.spacing_mut().item_spacing.y = 10.0;
        w::text(ui, "Nuova chat", plex_semibold(14.0), INK);
        w::text(ui, "Avviare una nuova chat? Quella corrente verrà cancellata.", plex(LABEL), DIM);
        ui.allocate_ui_with_layout(vec2(330.0, 28.0), Layout::right_to_left(Align::Center), |ui| {
            if w::primary_button(ui, "Nuova chat").clicked() {
                go = true;
            }
            if w::button(ui, "Annulla").clicked() {
                cancel = true;
            }
        });
    });
    if go {
        app.dock.reset();
        app.dock.confirm_new = false;
    } else if cancel || m.should_close() {
        app.dock.confirm_new = false;
    }
}

/// The agent's prose: headings, bullets and numbers, **bold**, `code` and fenced blocks.
pub fn markdown(ui: &mut Ui, text: &str) {
    let mut in_code = false;
    let mut code = String::new();
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            if in_code {
                w::tool_detail(ui, code.trim_end());
                code.clear();
            }
            in_code = !in_code;
            continue;
        }
        if in_code {
            code.push_str(line);
            code.push('\n');
            continue;
        }
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            ui.add_space(2.0);
            continue;
        }
        let (size, bold, body, bullet) = if let Some(h) = trimmed.strip_prefix("### ") {
            (13.5, true, h, None)
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            (14.0, true, h, None)
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            (15.0, true, h, None)
        } else if let Some(b) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            (MSG, false, b, Some(String::from("•  ")))
        } else if let Some((num, rest)) = trimmed.split_once(". ").filter(|(num, _)| !num.is_empty() && num.len() <= 2 && num.chars().all(|c| c.is_ascii_digit())) {
            (MSG, false, rest, Some(format!("{num}. ")))
        } else {
            (MSG, false, trimmed, None)
        };
        let mut job = LayoutJob::default();
        let indent = (line.len() - trimmed.len()) as f32 * 4.0;
        if let Some(mark) = bullet {
            job.append(&mark, indent, TextFormat { font_id: plex(size), color: DIM, ..Default::default() });
        }
        inline(&mut job, body, size, bold);
        job.wrap.max_width = ui.available_width();
        ui.add(egui::Label::new(job).selectable(true));
    }
    if in_code && !code.is_empty() {
        w::tool_detail(ui, code.trim_end());
    }
}

fn inline(job: &mut LayoutJob, text: &str, size: f32, bold: bool) {
    let mut rest = text;
    let mut strong = bold;
    while !rest.is_empty() {
        let cut = match (rest.find("**"), rest.find('`')) {
            (Some(b), Some(c)) => b.min(c),
            (Some(b), None) => b,
            (None, Some(c)) => c,
            (None, None) => rest.len(),
        };
        let font = if strong { plex_semibold(size) } else { plex(size) };
        if cut > 0 {
            job.append(&rest[..cut], 0.0, TextFormat { font_id: font, color: if strong { Color32::WHITE } else { INK }, ..Default::default() });
        }
        rest = &rest[cut..];
        if let Some(r) = rest.strip_prefix("**") {
            strong = !strong;
            rest = r;
        } else if let Some(r) = rest.strip_prefix('`') {
            let end = r.find('`').unwrap_or(r.len());
            job.append(&r[..end], 0.0, TextFormat { font_id: plex_mono(size - 1.0), color: SELECTED_INK, background: FIELD, ..Default::default() });
            rest = if end < r.len() { &r[end + 1..] } else { "" };
        }
    }
}

/// A message from the composer: a kit command (`/riassunto …`) becomes its whole request; what
/// is attached goes with it. `now` (Cmd+Enter) sends it before what waits, stopping the turn.
pub fn submit(app: &mut App, text: String, now: bool) {
    let sh = app.sh.clone();
    let text = text.trim().to_owned();
    if text.is_empty() {
        if now && !app.dock.queued.is_empty() {
            app.dock.send_queue_now();
        }
        return;
    }
    let message = crate::kit::expand_command(&text).unwrap_or(text);
    let picked = app.dock.picked.clone();
    let files = app.dock.files.clone();
    let (context, chips) = crate::dock::compose(&sh, app.dock.attach_view, app.dock.attach_sel, &picked, &files);
    app.dock.picked.clear();
    app.dock.files.clear();
    if now && app.dock.busy() {
        app.dock.queued.insert(0, crate::dock::Queued { text: message, context, chips });
        app.dock.send_queue_now();
    } else {
        app.dock.ask(&sh, message, context, chips);
    }
}
