// SPDX-License-Identifier: GPL-2.0-or-later
//! The command line under the packets (the helper's preview window): the window's own commands
//! (FILTRO, CATTURA, VAI…) with completions and what was typed before; anything else is a
//! message for the agent. Above it, «Cronologia comandi» shows the conversation with the
//! panel's own transcript. The commands themselves are in commands.rs, shared with the plugin.

use crate::style::*;
use crate::widgets as w;
use crate::window::App;
use egui::{Align2, Key, Modifiers, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

pub use crate::commands::{commands, suggestions};

/// Run what was typed: one of the line's commands, or a message to the agent.
fn run_line(app: &mut App, line: String) {
    let sh = app.sh.clone();
    let mut dock = std::mem::take(&mut app.dock);
    let out = crate::commands::run_line(app, &sh, &mut dock, line);
    app.dock = dock;
    if let Some(t) = out.toast {
        app.toast(&t);
    }
}

/// The command line under the packets, and its history above it.
pub fn command_line(app: &mut App, ui: &mut Ui) {
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, CMD_CANVAS);
    let busy = app.dock.busy();
    let bar_w = (full.width() * 0.6).clamp(360.0, 760.0).min(full.width() - 24.0);
    let bar = Rect::from_center_size(full.center(), vec2(bar_w, 26.0));
    let p = ui.painter().clone();
    p.rect_filled(bar, 4.0, CMD_BAR);
    p.rect_stroke(bar, 4.0, Stroke::new(1.0, CMD_BAR_LINE), egui::StrokeKind::Inside);
    p.text(pos2(bar.left() + 10.0, bar.center().y), Align2::LEFT_CENTER, ">_", mono(12.5), CMD_PROMPT);

    let chev = Rect::from_center_size(pos2(bar.right() - 14.0, bar.center().y), vec2(22.0, 22.0));
    let cr = ui.interact(chev, egui::Id::new("cmd-history"), Sense::click());
    if cr.hovered() {
        p.rect_filled(chev, 3.0, CMD_HOVER);
    }
    let waiting = app.dock.waiting_answer();
    let chev_color = if waiting || app.dock.unseen { CMD_ACCENT } else { CMD_PROMPT };
    w::chevron(&p, chev.center(), chev_color, if app.dock.history_open { w::Dir::Down } else { w::Dir::Up });
    if app.dock.unseen || waiting {
        p.circle_filled(pos2(chev.right() - 3.0, chev.top() + 4.0), 3.0, CMD_ACCENT);
    }
    if cr.on_hover_text(if app.dock.history_open { crate::t!("Nascondi la cronologia comandi (Esc)", "Hide the command history (Esc)") } else { crate::t!("Cronologia comandi: la conversazione con l'agente", "Command history: the conversation with the agent") }).clicked() {
        app.dock.history_open = !app.dock.history_open;
        app.dock.unseen = false;
    }
    let mut right = chev.left() - 4.0;
    if busy {
        let stop = Rect::from_center_size(pos2(right - 11.0, bar.center().y), vec2(22.0, 22.0));
        let sr = ui.interact(stop, egui::Id::new("cmd-stop"), Sense::click());
        if sr.hovered() {
            p.rect_filled(stop, 3.0, CMD_HOVER);
        }
        let stopping = app.dock.stopping.is_some();
        p.rect_filled(Rect::from_center_size(stop.center(), vec2(9.0, 9.0)), 1.5, if stopping { CMD_HINT } else { CMD_BAD });
        if sr.on_hover_text(crate::t!("Arresta l'agente (Esc). I messaggi in coda restano in coda.", "Stop the agent (Esc). Queued messages stay queued.")).clicked() {
            app.dock.request_stop();
        }
        right = stop.left() - 6.0;
        let text = match app.dock.turn {
            Some(s) => crate::tf!("Sta pensando da {}", "Thinking for {}", w::span(s.elapsed().as_secs_f64())),
            None => crate::t!("Avvio…", "Starting…").to_owned(),
        };
        let g = p.layout_no_wrap(text, prop(11.5), CMD_WORKING);
        right -= g.size().x;
        p.galley(pos2(right, bar.center().y - g.size().y / 2.0), g, CMD_WORKING);
        right -= 6.0;
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
    }

    let edit = Rect::from_min_max(pos2(bar.left() + 30.0, bar.top() + 2.0), pos2(right.max(bar.left() + 80.0), bar.bottom() - 2.0));
    let mut fc = ui.new_child(egui::UiBuilder::new().max_rect(edit).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let sugg = suggestions(&app.dock.input);
    let id = egui::Id::new("cmd-input");
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    if focused {
        let (up, down, tab, esc) = ui.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::ArrowDown), i.consume_key(Modifiers::NONE, Key::Tab), i.consume_key(Modifiers::NONE, Key::Escape)));
        if !sugg.is_empty() {
            if up {
                app.dock.sugg = Some(app.dock.sugg.map(|s| s.saturating_sub(1)).unwrap_or(sugg.len() - 1));
            }
            if down {
                app.dock.sugg = Some(app.dock.sugg.map(|s| (s + 1).min(sugg.len() - 1)).unwrap_or(0));
            }
            if tab {
                let i = sugg[app.dock.sugg.unwrap_or(0).min(sugg.len() - 1)];
                app.dock.input = format!("{} ", commands()[i].0);
                app.dock.sugg = None;
                move_cursor_to_end(ui.ctx(), id, &app.dock.input);
            }
        } else if !app.dock.typed.is_empty() && (up || down) {
            let n = app.dock.typed.len();
            let pos = match (app.dock.typed_pos, up) {
                (None, true) => Some(n - 1),
                (Some(p), true) => Some(p.saturating_sub(1)),
                (Some(p), false) if p + 1 < n => Some(p + 1),
                _ => None,
            };
            app.dock.typed_pos = pos;
            app.dock.input = pos.map(|p| app.dock.typed[p].clone()).unwrap_or_default();
            move_cursor_to_end(ui.ctx(), id, &app.dock.input);
        }
        if esc {
            if !app.dock.input.is_empty() {
                app.dock.input.clear();
            } else if busy {
                app.dock.request_stop();
            } else {
                app.dock.history_open = false;
            }
            app.dock.sugg = None;
        }
    }
    let hint = if busy { crate::t!("Metti in coda un messaggio per quando l'agente avrà terminato", "Queue a message for when the agent has finished") } else { crate::t!("Chiedi all'agente o digita un comando (AIUTO)", "Ask the agent or type a command (HELP)") };
    let te = egui::TextEdit::singleline(&mut app.dock.input).id(id).frame(egui::Frame::NONE).desired_width(edit.width()).font(prop(13.0)).text_color(CMD_INK).hint_text(RichText::new(hint).color(CMD_HINT));
    let resp = fc.add(te);
    if std::mem::take(&mut app.dock.focus_input) {
        resp.request_focus();
        move_cursor_to_end(ui.ctx(), id, &app.dock.input);
    }
    if resp.changed() {
        app.dock.sugg = None;
        app.dock.typed_pos = None;
    }
    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    if enter {
        let line = match app.dock.sugg.and_then(|s| sugg.get(s)) {
            Some(&i) if commands()[i].1.is_empty() || commands()[i].1.starts_with('[') => commands()[i].0.to_owned(),
            Some(&i) => {
                app.dock.input = format!("{} ", commands()[i].0);
                app.dock.focus_input = true;
                String::new()
            }
            None => std::mem::take(&mut app.dock.input),
        };
        app.dock.sugg = None;
        if !line.is_empty() {
            app.dock.input.clear();
            run_line(app, line);
        }
        resp.request_focus();
    }

    let sugg = suggestions(&app.dock.input);
    if !sugg.is_empty() && resp.has_focus() {
        let h = sugg.len() as f32 * 22.0 + 8.0;
        let at = pos2(bar.left(), bar.top() - h - 6.0);
        egui::Area::new(egui::Id::new("cmd-sugg")).fixed_pos(at).order(egui::Order::Tooltip).show(ui.ctx(), |ui| {
            egui::Frame::new().fill(CMD_BAR).stroke(Stroke::new(1.0, CMD_BAR_LINE)).corner_radius(4).inner_margin(4).show(ui, |ui| {
                ui.set_width(bar.width() - 10.0);
                for (k, &i) in sugg.iter().enumerate() {
                    let (name, args, what) = commands()[i];
                    let (r, rr) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
                    if app.dock.sugg == Some(k) || rr.hovered() {
                        ui.painter().rect_filled(r, 3.0, CMD_HOVER);
                    }
                    ui.painter().text(pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, format!("{name} {args}"), mono(12.0), CMD_INK);
                    ui.painter().text(pos2(r.left() + 250.0, r.center().y), Align2::LEFT_CENTER, what, prop(11.5), CMD_LABEL);
                    if rr.clicked() {
                        app.dock.input = format!("{name} ");
                        app.dock.focus_input = true;
                    }
                }
            });
        });
    }

    if app.dock.history_open {
        app.dock.unseen = false;
        history(app, ui, bar);
    }
}

fn move_cursor_to_end(ctx: &egui::Context, id: egui::Id, text: &str) {
    if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
        let end = egui::text::CCursor::new(text.chars().count());
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
        state.store(ctx, id);
    }
}

/// «Cronologia comandi»: the conversation above the command line, in a card of its own.
fn history(app: &mut App, ui: &mut Ui, bar: Rect) {
    let ctx = ui.ctx().clone();
    let screen = ctx.content_rect();
    let h = ((bar.top() - screen.top()) * 0.6).clamp(160.0, 520.0);
    let rect = Rect::from_min_max(pos2(bar.left(), bar.top() - h - 6.0), pos2(bar.right(), bar.top() - 6.0));
    let mut close = false;
    let mut clear = false;
    egui::Area::new(egui::Id::new("cmd-history-area")).fixed_pos(rect.min).order(egui::Order::Foreground).show(&ctx, |ui| {
        chat_style(ui);
        egui::Frame::new()
            .fill(CARD_BG)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(10)
            .shadow(egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: egui::Color32::from_black_alpha(110) })
            .show(ui, |ui| {
                ui.set_width(rect.width());
                ui.set_height(rect.height());
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::Frame::NONE.inner_margin(egui::Margin { left: 12, right: 8, top: 6, bottom: 6 }).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_min_height(26.0);
                        ui.label(RichText::new(crate::t!("Cronologia comandi", "Command history")).font(plex_semibold(13.0)).color(INK));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if w::glyph_button(ui, w::Glyph::Restore, crate::t!("Nascondi (Esc)", "Hide (Esc)")).clicked() {
                                close = true;
                            }
                            if w::glyph_button(ui, w::Glyph::NewChat, crate::t!("Nuova chat (NUOVA)", "New chat (NEW)")).clicked() {
                                clear = true;
                            }
                        });
                    });
                });
                w::rule(ui);
                let scroll_down = std::mem::take(&mut app.dock.scroll_down);
                let mut area = egui::ScrollArea::vertical().id_salt("cmd-history-scroll").auto_shrink([false, false]).stick_to_bottom(true);
                if scroll_down {
                    area = area.vertical_scroll_offset(f32::MAX / 4.0);
                }
                area.show(ui, |ui| {
                    egui::Frame::NONE.inner_margin(12).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if app.dock.items.is_empty() {
                            w::text(ui, crate::t!("Qui compare la conversazione con l'agente: le risposte, gli strumenti che usa e i permessi che chiede. Scrivi una domanda nella riga qui sotto, o un comando (AIUTO per l'elenco).", "The conversation with the agent appears here: the answers, the tools it uses and the permissions it asks for. Write a question in the line below, or a command (HELP for the list)."), plex(LABEL), DIM);
                        }
                        crate::chat::transcript(app, ui);
                    });
                });
            });
    });
    if close {
        app.dock.history_open = false;
    }
    if clear {
        app.dock.reset();
    }
}
