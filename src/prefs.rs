// SPDX-License-Identifier: GPL-2.0-or-later
//! «Preferenze › Assistente»: a dialog with its header (Preferenze, the search, ×), the sidebar
//! (Estendi › Assistente), the page (Controlli dell'assistente, Autorizzazioni, Sempre
//! consentito, Agenti, Wireshark, Avanzate) and the footer (Ripristina i valori predefiniti
//! della pagina, Annulla, Applica, OK). The page's choices wait in a draft until «Applica» or
//! «OK»; what is done to the agents (add, test, remove, key, model, default) happens at once.

use crate::window::App;
use crate::acp::AgentKind;
use crate::api;
use crate::dock::{Draft, Perms};
use crate::style::*;
use crate::widgets::{self as w, Glyph};
use egui::{Align, Color32, Layout, Margin, Rect, RichText, ScrollArea, Sense, Stroke, Ui, UiBuilder, pos2, vec2};

#[derive(Default)]
struct Asked {
    use_id: Option<String>,
    remove: Option<String>,
    add: Option<api::ApiAgent>,
    pick_model: Option<(String, String)>,
    save_key: Option<(String, String)>,
    check: Option<api::ApiAgent>,
    refresh: bool,
    close: bool,
    apply: bool,
    ok: bool,
    reset: bool,
}

/// The dialog, when open.
pub fn settings_window(app: &mut App, ctx: &egui::Context) {
    if !app.dock.settings_open {
        app.dock.form.keys.clear();
        app.dock.draft = None;
        return;
    }
    let sh = app.sh.clone();
    if app.dock.draft.is_none() {
        let (tp, lang) = { let p = sh.prefs(); (p.tshark_path.clone(), p.language.clone()) };
        app.dock.draft = Some(Draft::of(&app.dock, &tp, &lang));
    }
    if app.dock.form.keys.len() != app.dock.api_agents.len() {
        let agents = app.dock.api_agents.clone();
        app.dock.form.refresh_keys(&agents);
    }
    if !app.quiet {
        app.dock.form.look_local();
    }
    poll_checks(app, ctx);

    let screen = ctx.content_rect();
    let size = vec2((screen.width() - 80.0).clamp(560.0, 1060.0), (screen.height() - 80.0).clamp(420.0, 760.0));
    let mut asked = Asked::default();
    let frame = egui::Frame::new().fill(CARD_BG).stroke(Stroke::new(1.0, BORDER)).corner_radius(10).shadow(egui::epaint::Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(120) });
    let m = egui::Modal::new(egui::Id::new("agent-prefs")).frame(frame).backdrop_color(Color32::from_black_alpha(60)).show(ctx, |ui| {
        chat_style(ui);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter().clone();
        let head = Rect::from_min_size(rect.min, vec2(size.x, 46.0));
        let foot = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 54.0), rect.max);
        let side = Rect::from_min_max(pos2(rect.left(), head.bottom()), pos2(rect.left() + 236.0, foot.top()));
        let body = Rect::from_min_max(pos2(side.right(), head.bottom()), pos2(rect.right(), foot.top()));
        p.rect_filled(side, 0.0, SIDE);
        p.hline(rect.x_range(), head.bottom(), Stroke::new(1.0, RULE));
        p.hline(rect.x_range(), foot.top(), Stroke::new(1.0, RULE));
        p.vline(side.right(), side.y_range(), Stroke::new(1.0, RULE));

        let search_id = egui::Id::new("agent-prefs-search");
        let mut search: String = ui.data(|d| d.get_temp(search_id)).unwrap_or_default();
        {
            let mut hui = ui.new_child(UiBuilder::new().max_rect(head.shrink2(vec2(14.0, 0.0))).layout(Layout::left_to_right(Align::Center)));
            hui.spacing_mut().item_spacing.x = 8.0;
            let (g, _) = hui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            w::paint_glyph(hui.painter(), g, Glyph::Gear, ACCENT);
            hui.label(RichText::new(crate::t!("Preferenze", "Preferences")).font(plex_semibold(15.0)).color(INK));
            hui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if w::glyph_button(ui, Glyph::Close, crate::t!("Chiudi (Esc)", "Close (Esc)")).clicked() {
                    asked.close = true;
                }
                egui::Frame::NONE.fill(FIELD).stroke(Stroke::new(1.0, FIELD_LINE)).corner_radius(6).inner_margin(Margin { left: 6, right: 8, top: 1, bottom: 1 }).show(ui, |ui| {
                    ui.allocate_ui_with_layout(vec2(226.0, 26.0), Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let (g, _) = ui.allocate_exact_size(vec2(18.0, 24.0), Sense::hover());
                        w::paint_glyph(ui.painter(), g, Glyph::Search, DIM);
                        ui.add(egui::TextEdit::singleline(&mut search).frame(egui::Frame::NONE).desired_width(200.0).font(plex(LABEL)).hint_text(RichText::new(crate::t!("Cerca nelle impostazioni", "Search the settings")).color(FAINT)));
                    });
                });
            });
        }
        ui.data_mut(|d| d.insert_temp(search_id, search.clone()));
        let query = search.trim().to_lowercase();

        {
            let mut sui = ui.new_child(UiBuilder::new().max_rect(side.shrink2(vec2(12.0, 14.0))).layout(Layout::top_down(Align::Min)));
            sui.label(RichText::new(crate::t!("ESTENDI", "EXTEND")).font(plex_semibold(CAPTION)).color(DIM));
            sui.add_space(6.0);
            let width = sui.available_width();
            let (r, _) = sui.allocate_exact_size(vec2(width, 32.0), Sense::hover());
            let sp = sui.painter();
            sp.rect_filled(r, 6.0, ACCENT_SOFT);
            w::sparkle(sp, Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), vec2(16.0, 16.0)), SELECTED_INK);
            sp.text(pos2(r.left() + 36.0, r.center().y), egui::Align2::LEFT_CENTER, crate::t!("Assistente", "Assistant"), plex_semibold(13.0), SELECTED_INK);
        }

        {
            let mut bui = ui.new_child(UiBuilder::new().max_rect(body).layout(Layout::top_down(Align::Min)));
            bui.set_clip_rect(body.intersect(ui.clip_rect()));
            ScrollArea::vertical().id_salt("agent-prefs-page").auto_shrink([false, false]).show(&mut bui, |ui| {
                egui::Frame::NONE.inner_margin(Margin { left: 28, right: 28, top: 18, bottom: 24 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 6.0;
                    page(app, ui, &query, &mut asked);
                });
            });
        }

        {
            let mut fui = ui.new_child(UiBuilder::new().max_rect(foot.shrink2(vec2(14.0, 0.0))).layout(Layout::left_to_right(Align::Center)));
            if w::button(&mut fui, crate::t!("Ripristina i valori predefiniti della pagina", "Restore the page's default values")).clicked() {
                asked.reset = true;
            }
            let (tp, lang) = { let p = app.sh.prefs(); (p.tshark_path.clone(), p.language.clone()) };
            let changed = app.dock.draft.as_ref().is_some_and(|d| *d != Draft::of(&app.dock, &tp, &lang));
            fui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if w::primary_button(ui, "  OK  ").clicked() {
                    asked.ok = true;
                }
                if w::button_enabled(ui, changed, crate::t!("Applica", "Apply")).clicked() {
                    asked.apply = true;
                }
                if w::button(ui, crate::t!("Annulla", "Cancel")).clicked() {
                    asked.close = true;
                }
            });
        }
    });
    if m.should_close() {
        asked.close = true;
    }
    act(app, asked);
}

fn poll_checks(app: &mut App, ctx: &egui::Context) {
    if let Some((who, rx)) = app.dock.form.checking.take() {
        match rx.try_recv() {
            Ok(Ok(models)) => {
                let n = models.len();
                app.dock.form.note = Some((true, if n == 0 { crate::t!("Il servizio risponde, ma non elenca modelli da chat.", "The service answers, but lists no chat models.").into() } else { if n == 1 { crate::t!("Il servizio risponde: 1 modello.", "The service answers: 1 model.").into() } else { crate::tf!("Il servizio risponde: {n} modelli.", "The service answers: {n} models.") } }));
                if who.is_none() && app.dock.form.model.trim().is_empty() {
                    app.dock.form.model = models.first().map(|m| m.0.clone()).unwrap_or_default();
                }
                app.dock.form.models = models;
                app.dock.form.models_for = who;
            }
            Ok(Err(e)) => app.dock.form.note = Some((false, e)),
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                app.dock.form.checking = Some((who, rx));
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
            Err(_) => app.dock.form.note = Some((false, crate::t!("Verifica non riuscita.", "Check failed.").into())),
        }
    }
    if let Some(rx) = app.dock.form.local.take() {
        match rx.try_recv() {
            Ok(found) => app.dock.form.found = found,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                app.dock.form.local = Some(rx);
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            }
            Err(_) => {}
        }
    }
}

fn section(ui: &mut Ui, key: &str, title: &str, count: Option<usize>, default_open: bool, query: &str, words: &str, add: impl FnOnce(&mut Ui)) {
    if !query.is_empty() && !format!("{title} {words}").to_lowercase().contains(query) {
        return;
    }
    let id = egui::Id::new(("agent-prefs-section", key));
    let open = query.len() > 1 || ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(default_open);
    ui.add_space(16.0);
    if w::section_header(ui, title, count, open) {
        ui.data_mut(|d| d.insert_temp(id, !open));
    }
    if open {
        ui.add_space(10.0);
        add(ui);
    }
}

/// The «Assistente» page.
fn page(app: &mut App, ui: &mut Ui, query: &str, asked: &mut Asked) {
    ui.label(RichText::new(crate::t!("Assistente", "Assistant")).font(plex_semibold(22.0)).color(INK));
    ui.label(RichText::new(crate::t!("Agenti, permessi e modo in cui appare il loro lavoro.", "Agents, permissions and how their work is shown.")).font(plex(LABEL)).color(DIM));
    ui.add_space(8.0);
    let Some(mut draft) = app.dock.draft.clone() else { return };

    section(ui, "controls", crate::t!("Controlli dell'assistente", "Assistant controls"), None, true, query, "mostra assistente pannello ragionamento pensiero show assistant panel reasoning thinking language lingua", |ui| {
        ui.spacing_mut().item_spacing.y = 12.0;
        ui.horizontal(|ui| {
            w::checkbox(ui, crate::t!("Mostra l'assistente", "Show the assistant"), &mut draft.show);
            w::info(ui, crate::t!("Il pannello della chat a destra dei pacchetti. Si apre anche con Cmd+J.", "The chat panel to the right of the packets. It also opens with Cmd+J."));
        });
        ui.horizontal(|ui| {
            w::checkbox(ui, crate::t!("Ripiega il ragionamento del modello", "Collapse the model's reasoning"), &mut draft.folded);
            w::info(ui, crate::t!("Il ragionamento del modello resta chiuso sotto «Ragionamento»; un clic lo apre.", "The model's reasoning stays closed under «Reasoning»; a click opens it."));
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::t!("Lingua", "Language")).font(plex(LABEL)));
            let system = crate::t!("Come il sistema", "Same as the system");
            let names = [("", system), ("it", "Italiano"), ("en", "English")];
            let now = names.iter().find(|(id, _)| *id == draft.language).map(|(_, n)| *n).unwrap_or(system);
            let r = w::dropdown(ui, "language", now, 200.0);
            w::popup(&r, 200.0, false, |ui| {
                for (id, name) in names {
                    if w::menu_row(ui, name, draft.language == id).clicked() {
                        draft.language = id.to_owned();
                    }
                }
            });
        });
    });

    section(ui, "perms", crate::t!("Autorizzazioni", "Permissions"), None, true, query, "chiedi consenti modifiche tutto permessi ask allow changes all permissions", |ui| {
        let width = ui.available_width();
        let col = ((width - 12.0) / 2.0).max(200.0);
        let two = width >= 2.0 * 200.0 + 12.0;
        let mut pick = None;
        if two {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for p in [Perms::Ask, Perms::Wire] {
                    if w::radio_card(ui, draft.perms == p, p.title(), p.note(), false, col).clicked() {
                        pick = Some(p);
                    }
                }
            });
            ui.add_space(6.0);
            if w::radio_card(ui, draft.perms == Perms::All, Perms::All.title(), Perms::All.note(), true, col).clicked() {
                pick = Some(Perms::All);
            }
        } else {
            for p in Perms::ALL {
                if w::radio_card(ui, draft.perms == p, p.title(), p.note(), p == Perms::All, width).clicked() {
                    pick = Some(p);
                }
            }
        }
        if let Some(p) = pick {
            draft.perms = p;
        }
        ui.add_space(6.0);
        w::text(ui, crate::t!("Queste impostazioni riguardano gli strumenti di Wire Orchestrator Agent (filtri, catture, file, segni). Gli strumenti propri di un agente installato (comandi, modifiche ai file) chiedono conferma a meno di «Consenti tutto»; la scelta si cambia anche dal compositore della chat.", "These settings are about Wire Orchestrator Agent's own tools (filters, captures, files, marks). An installed agent's own tools (commands, file edits) ask for confirmation unless «Allow all» is chosen; the choice can also be changed from the chat composer."), plex(LABEL), DIM);
    });

    let always_n = draft.always.len();
    section(ui, "always", crate::t!("Sempre consentito", "Always allowed"), Some(always_n), false, query, "consenti sempre strumenti always allow tools", |ui| {
        if draft.always.is_empty() {
            w::text(ui, crate::t!("Nessuna azione è ancora sempre consentita. Le risposte «Consenti sempre» date nella chat sono elencate qui.", "No action is always allowed yet. The «Always allow» answers given in the chat are listed here."), plex(LABEL), DIM);
        }
        let mut drop = None;
        for (k, t) in draft.always.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.set_min_height(28.0);
                ui.label(RichText::new(crate::tools::tool_label(t)).font(plex(LABEL)).color(INK));
                ui.label(RichText::new(t).font(plex_mono(SMALL)).color(FAINT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if w::button(ui, crate::t!("Rimuovi", "Remove")).clicked() {
                        drop = Some(k);
                    }
                });
            });
        }
        if let Some(k) = drop {
            draft.always.remove(k);
        }
    });

    let current = app.dock.choice().map(|c| c.id());
    let installed: Vec<AgentKind> = crate::acp::AGENTS.iter().filter(|a| app.dock.available.contains(&a.id)).copied().collect();
    let agents_n = app.dock.api_agents.len() + installed.len();
    section(ui, "agents", crate::t!("Agenti", "Agents"), Some(agents_n), true, query, "agente servizio chiave modello anthropic openai lm studio ollama claude codex opencode gemini portachiavi agent service key model keychain", |ui| {
        ui.spacing_mut().item_spacing.y = 10.0;
        agents(app, ui, current.as_deref(), &installed, asked);
    });

    section(ui, "wireshark", "Wireshark", None, false, query, "tshark wireshark percorso dumpcap editcap path", |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        let found = app.sh.tools();
        match &found {
            Ok(t) => {
                w::text(ui, &format!("Trovato: {} — {}", t.version, t.tshark.display()), plex(LABEL), SUCCESS);
                w::text(ui, &format!("dumpcap: {} · editcap: {} · dftest: {}", t.dumpcap.as_ref().map(|_| crate::t!("sì", "yes")).unwrap_or("no"), t.editcap.as_ref().map(|_| crate::t!("sì", "yes")).unwrap_or("no"), t.dftest.as_ref().map(|_| crate::t!("sì", "yes")).unwrap_or("no")), plex(CAPTION), DIM);
            }
            Err(e) => {
                w::text(ui, e, plex(LABEL), ERROR);
            }
        }
        ui.label(RichText::new(crate::t!("Percorso di tshark (vuoto: cerca da solo)", "Path of tshark (empty: looks for it)")).font(plex(LABEL)).color(INK));
        ui.add(egui::TextEdit::singleline(&mut draft.tshark_path).desired_width(f32::INFINITY).font(plex(LABEL)).hint_text(RichText::new("/Applications/Wireshark.app/Contents/MacOS/tshark").color(FAINT)));
        w::text(ui, crate::t!("L'agente legge le catture con il motore di Wireshark (tshark, dumpcap, editcap). Il ponte per Wireshark (menu Strumenti › Wire Orchestrator Agent) si installa con install.sh o install.ps1.", "The agent reads captures with Wireshark's engine (tshark, dumpcap, editcap). The bridge for Wireshark (menu Tools › Wire Orchestrator Agent) is installed with install.sh or install.ps1."), plex(CAPTION), DIM);
    });

    section(ui, "advanced", crate::t!("Avanzate", "Advanced"), None, false, query, "passi per turno istruzioni registro steps per turn instructions log", |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::t!("Passi per turno", "Steps per turn")).font(plex(LABEL)).color(INK));
            ui.add(egui::DragValue::new(&mut draft.turn_limit).range(0..=200)).on_hover_text(crate::t!("Ogni passo è una risposta del modello. 0 = predefinito.", "Each step is one answer from the model. 0 = default."));
            ui.label(RichText::new(format!("0 = predefinito ({})", api::DEFAULT_STEPS)).font(plex(SMALL)).color(FAINT));
        });
        ui.label(RichText::new(crate::t!("Istruzioni in più per l'orchestratore", "Extra instructions for the orchestrator")).font(plex(LABEL)).color(INK));
        ui.add(egui::TextEdit::multiline(&mut draft.instructions).desired_rows(3).desired_width(f32::INFINITY).font(plex(LABEL)).hint_text(RichText::new(crate::t!("Per esempio: rispondi sempre con una tabella degli host.", "For example: always answer with a table of the hosts.")).color(FAINT)));
        ui.label(RichText::new(crate::t!("Valgono dalla prossima conversazione.", "They apply from the next conversation.")).font(plex(SMALL)).color(FAINT));
        if w::button(ui, crate::t!("Mostra il registro dell'agente", "Show the agent's log")).clicked() {
            crate::chat::reveal_log();
        }
    });

    app.dock.draft = Some(draft);
}

fn agents(app: &mut App, ui: &mut Ui, current: Option<&str>, installed: &[AgentKind], asked: &mut Asked) {
    let agents = app.dock.api_agents.clone();
    if agents.is_empty() && installed.is_empty() {
        w::text(ui, crate::t!("Nessun agente ancora: aggiungi un servizio con la tua chiave, un modello su questo computer, o installa un agente e premi «Aggiorna».", "No agent yet: add a service with your own key, a model on this computer, or install an agent and press «Refresh»."), plex(LABEL), DIM);
    }
    for a in &agents {
        let id = format!("api:{}", a.id);
        let on = current == Some(id.as_str());
        card(ui, |ui| {
            ui.label(RichText::new(&a.name).font(plex(13.5)).color(INK));
            let protocol = if a.protocol == "anthropic" { "Anthropic" } else { crate::t!("compatibile OpenAI", "OpenAI compatible") };
            ui.label(RichText::new(crate::tf!("Dentro Wire Orchestrator Agent · {protocol} · {} · modello {}", "Inside Wire Orchestrator Agent · {protocol} · {} · model {}", a.url, if a.model.is_empty() { crate::t!("da scegliere", "to be chosen") } else { &a.model })).font(plex(CAPTION)).color(DIM));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if on {
                    w::selected_button(ui, crate::t!("Predefinito", "Default")).on_hover_text(crate::t!("È l'agente che lavora nella chat", "It is the agent that works in the chat"));
                } else if w::button(ui, crate::t!("Predefinito", "Default")).on_hover_text(crate::t!("Fa lavorare questo agente nella chat", "Makes this agent work in the chat")).clicked() {
                    asked.use_id = Some(id.clone());
                }
                if w::button(ui, crate::t!("Prova", "Check")).on_hover_text(crate::t!("Chiede al servizio i modelli che ha", "Asks the service which models it has")).clicked() {
                    asked.check = Some(a.clone());
                }
                if w::button(ui, crate::t!("Rimuovi", "Remove")).clicked() {
                    asked.remove = Some(a.id.clone());
                }
                let key = app.dock.form.keys.get(&a.id).cloned().unwrap_or_default();
                let tone = if key == crate::t!("manca la chiave", "the key is missing") {
                    w::Tone::Warning
                } else if key.starts_with(crate::t!("chiave nel", "key in the")) {
                    w::Tone::Success
                } else {
                    w::Tone::Neutral
                };
                if !key.is_empty() {
                    w::badge(ui, &key, tone);
                }
            });
            if app.dock.form.models_for.as_deref() == Some(a.id.as_str()) {
                if let Some((ok, text)) = &app.dock.form.note {
                    ui.label(RichText::new(text).font(plex(CAPTION)).color(if *ok { SUCCESS } else { ERROR }));
                }
                if !app.dock.form.models.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(crate::t!("Modello", "Model")).font(plex(LABEL)).color(INK));
                        let r = w::dropdown(ui, ("model", &a.id), if a.model.is_empty() { crate::t!("Scegli il modello", "Choose the model") } else { &a.model }, 300.0);
                        let models = app.dock.form.models.clone();
                        w::popup(&r, 300.0, false, |ui| {
                            ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                                for (m, name) in &models {
                                    if w::menu_row(ui, if name.is_empty() { m } else { name }, *m == a.model).clicked() {
                                        asked.pick_model = Some((a.id.clone(), m.clone()));
                                    }
                                }
                            });
                        });
                    });
                }
            }
            if a.needs_key {
                if app.dock.form.key_for.as_deref() == Some(a.id.as_str()) {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut app.dock.form.row_key).password(true).hint_text(RichText::new(crate::t!("Chiave", "Key")).color(FAINT)).desired_width(240.0));
                        if w::primary_button(ui, &crate::tf!("Salva nel {}", "Save in the {}", crate::keys::place())).clicked() {
                            asked.save_key = Some((a.id.clone(), std::mem::take(&mut app.dock.form.row_key)));
                        }
                        if w::button(ui, crate::t!("Annulla", "Cancel")).clicked() {
                            app.dock.form.key_for = None;
                            app.dock.form.row_key.clear();
                        }
                    });
                } else {
                    let missing = app.dock.form.keys.get(&a.id).is_some_and(|k| k == crate::t!("manca la chiave", "the key is missing"));
                    if w::small_button(ui, if missing { crate::t!("Aggiungi la chiave", "Add the key") } else { crate::t!("Cambia la chiave", "Change the key") }).clicked() {
                        app.dock.form.key_for = Some(a.id.clone());
                        app.dock.form.row_key.clear();
                    }
                }
            }
        });
    }
    for k in installed {
        let id = format!("acp:{}", k.id);
        let on = current == Some(id.as_str());
        card(ui, |ui| {
            ui.label(RichText::new(k.title).font(plex(13.5)).color(INK));
            ui.label(RichText::new(crate::tf!("Installato su questo computer · accede con il tuo account ({}) · gli strumenti dell'agente arrivano come server MCP «wire»", "Installed on this computer · signs in with your account ({}) · the agent's tools arrive as the MCP server «wire»", k.login)).font(plex(CAPTION)).color(DIM));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if on {
                    w::selected_button(ui, crate::t!("Predefinito", "Default"));
                } else if w::button(ui, crate::t!("Predefinito", "Default")).clicked() {
                    asked.use_id = Some(id.clone());
                }
                w::badge(ui, "installato", w::Tone::Success);
            });
        });
    }
    let missing: Vec<&str> = crate::acp::AGENTS.iter().filter(|a| !installed.iter().any(|i| i.id == a.id)).map(|a| a.title).collect();
    if !missing.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(crate::tf!("Non installati: {}.", "Not installed: {}.", missing.join(", "))).font(plex(CAPTION)).color(FAINT));
            if w::small_button(ui, crate::t!("Aggiorna", "Refresh")).on_hover_text(crate::t!("Cerca di nuovo gli agenti installati", "Look again for the installed agents")).clicked() {
                asked.refresh = true;
            }
        });
    }
    for (i, models) in app.dock.form.found.clone() {
        struct Found {
            name: &'static str,
            url: &'static str,
            protocol: &'static str,
        }
        let (name, url) = api::LOCAL_SERVERS[i.min(api::LOCAL_SERVERS.len() - 1)];
        let p = &Found { name, url, protocol: "openai" };
        if agents.iter().any(|a| a.url.trim_end_matches('/') == p.url) {
            continue;
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::tf!("Trovato su questo computer: {} ({})", "Found on this computer: {} ({})", p.name, if models.len() == 1 { "1 modello".to_owned() } else { format!("{} modelli", models.len()) })).font(plex(LABEL)).color(SUCCESS));
            if w::button(ui, crate::t!("Aggiungi", "Add")).clicked() {
                let name = p.name.split(" (").next().unwrap_or(p.name).to_owned();
                asked.add = Some(api::ApiAgent { id: api::new_id(&name, &agents), name, protocol: p.protocol.into(), url: p.url.into(), model: models[0].0.clone(), needs_key: false });
            }
        });
    }
    if !app.dock.form.open {
        if w::button(ui, crate::t!("Aggiungi agente…", "Add agent…")).clicked() {
            app.dock.form.open = true;
        }
        if app.dock.form.models_for.is_none() {
            if let Some((ok, text)) = &app.dock.form.note {
                if *ok {
                    ui.label(RichText::new(text).font(plex(CAPTION)).color(SUCCESS));
                }
            }
        }
        return;
    }
    card(ui, |ui| add_form(app, ui, &agents, asked));
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE.fill(FOOTER).stroke(Stroke::new(1.0, BORDER)).corner_radius(8).inner_margin(Margin::symmetric(14, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 8.0;
        add(ui);
    });
}

fn add_form(app: &mut App, ui: &mut Ui, agents: &[api::ApiAgent], asked: &mut Asked) {
    ui.label(RichText::new(crate::t!("Aggiungi agente", "Add agent")).font(plex_semibold(13.5)).color(INK));
    w::text(ui, &crate::tf!("L'orchestratore lavora dentro Wire Orchestrator Agent e parla direttamente con il servizio del modello. La chiave resta nel {}, mai nelle preferenze.", "The orchestrator works inside Wire Orchestrator Agent and talks directly to the model's service. The key stays in the {}, never in the preferences.", crate::keys::place()), plex(CAPTION), DIM);
    let f = &mut app.dock.form;
    let field_w = (ui.available_width() - 110.0).clamp(180.0, 360.0);
    egui::Grid::new("agent-form").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
        let label = |ui: &mut Ui, t: &str| {
            ui.label(RichText::new(t).font(plex(LABEL)).color(DIM));
        };
        label(ui, crate::t!("Servizio", "Service"));
        let r = w::dropdown(ui, "preset", api::PRESETS[f.preset.min(api::PRESETS.len() - 1)].name, field_w);
        let mut preset = None;
        w::popup(&r, field_w, false, |ui| {
            for (i, p) in api::PRESETS.iter().enumerate() {
                if w::menu_row(ui, p.name, i == f.preset).clicked() {
                    preset = Some(i);
                }
            }
        });
        if let Some(i) = preset {
            f.use_preset(i);
        }
        ui.end_row();
        label(ui, crate::t!("Nome", "Name"));
        ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(field_w).font(plex(LABEL)));
        ui.end_row();
        label(ui, crate::t!("Indirizzo", "Address"));
        ui.add(egui::TextEdit::singleline(&mut f.url).desired_width(field_w).font(plex(LABEL)).hint_text(RichText::new("https://…/v1").color(FAINT)));
        ui.end_row();
        label(ui, crate::t!("Protocollo", "Protocol"));
        let r = w::dropdown(ui, "protocol", if f.protocol == "anthropic" { "Anthropic (Messages)" } else { crate::t!("Compatibile OpenAI (chat)", "OpenAI compatible (chat)") }, field_w);
        let mut proto = None;
        w::popup(&r, field_w, false, |ui| {
            if w::menu_row(ui, "Anthropic (Messages)", f.protocol == "anthropic").clicked() {
                proto = Some("anthropic");
            }
            if w::menu_row(ui, crate::t!("Compatibile OpenAI (chat)", "OpenAI compatible (chat)"), f.protocol != "anthropic").clicked() {
                proto = Some("openai");
            }
        });
        if let Some(p) = proto {
            f.protocol = p.to_owned();
        }
        ui.end_row();
        label(ui, crate::t!("Chiave", "Key"));
        ui.horizontal(|ui| {
            w::checkbox(ui, "serve", &mut f.needs_key);
            if f.needs_key {
                ui.add(egui::TextEdit::singleline(&mut f.key).password(true).desired_width((field_w - 70.0).max(100.0)).hint_text(RichText::new(crate::tf!("va nel {}", "goes in the {}", crate::keys::place())).color(FAINT)));
            }
        });
        ui.end_row();
        label(ui, crate::t!("Modello", "Model"));
        ui.horizontal(|ui| {
            let list = f.models_for.is_none() && !f.models.is_empty();
            ui.add(egui::TextEdit::singleline(&mut f.model).desired_width(if list { field_w - 96.0 } else { field_w }).font(plex(LABEL)).hint_text(RichText::new(crate::t!("«Prova» li elenca", "«Check» lists them")).color(FAINT)));
            if list {
                let r = w::dropdown(ui, "form-models", crate::t!("Scegli", "Choose"), 90.0);
                let models = f.models.clone();
                let mut pick = None;
                w::popup(&r, 300.0, false, |ui| {
                    ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                        for (m, name) in &models {
                            if w::menu_row(ui, if name.is_empty() { m } else { name }, *m == f.model).clicked() {
                                pick = Some(m.clone());
                            }
                        }
                    });
                });
                if let Some(m) = pick {
                    f.model = m;
                }
            }
        });
        ui.end_row();
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if w::button(ui, crate::t!("Prova", "Check")).on_hover_text(crate::t!("Prova il servizio e ne elenca i modelli", "Checks the service and lists its models")).clicked() {
            let agent = f.agent(agents);
            let key = (!f.key.trim().is_empty()).then(|| f.key.clone());
            f.check(agent, key, None);
        }
        if w::primary_button(ui, crate::t!("Aggiungi", "Add")).clicked() {
            let agent = f.agent(agents);
            if agent.name.is_empty() || agent.url.is_empty() {
                f.note = Some((false, crate::t!("Servono un nome e l'indirizzo del servizio.", "A name and the service's address are needed.").into()));
            } else if agent.model.is_empty() {
                f.note = Some((false, crate::t!("Scegli il modello: «Prova» li elenca.", "Choose the model: «Check» lists them.").into()));
            } else {
                if agent.needs_key && !f.key.trim().is_empty() {
                    if let Err(e) = crate::keys::set(&agent.id, &f.key) {
                        f.note = Some((false, e));
                    }
                    f.key.clear();
                }
                asked.add = Some(agent);
            }
        }
        if w::button(ui, crate::t!("Annulla", "Cancel")).clicked() {
            f.open = false;
            f.key.clear();
            f.note = None;
        }
    });
    if f.models_for.is_none() {
        if let Some((ok, text)) = &f.note {
            ui.add(egui::Label::new(RichText::new(text).font(plex(CAPTION)).color(if *ok { SUCCESS } else { ERROR })).wrap());
        }
    }
}

fn act(app: &mut App, asked: Asked) {
    let sh = app.sh.clone();
    let current = app.dock.choice().map(|c| c.id());
    let mut save = false;
    if let Some(a) = asked.check {
        let id = a.id.clone();
        app.dock.form.check(a, None, Some(id));
    }
    if asked.refresh {
        app.dock.checked = None;
        app.dock.refresh_agents();
    }
    if let Some(a) = asked.add {
        let id = format!("api:{}", a.id);
        let first = app.dock.api_agents.is_empty();
        app.dock.form.note = Some((true, crate::tf!("Aggiunto «{}».", "Added «{}».", a.name)));
        app.dock.form.models_for = None;
        app.dock.form.open = false;
        app.dock.api_agents.push(a);
        let agents = app.dock.api_agents.clone();
        app.dock.form.refresh_keys(&agents);
        if first || app.dock.choice().is_none() {
            app.dock.set_agent(&sh, &id);
        }
        save = true;
    }
    if let Some((id, model)) = asked.pick_model {
        if current.as_deref() == Some(format!("api:{id}").as_str()) {
            app.dock.set_model(&sh, &model);
        } else if let Some(x) = app.dock.api_agents.iter_mut().find(|x| x.id == id) {
            x.model = model;
            save = true;
        }
    }
    if let Some((id, key)) = asked.save_key {
        match crate::keys::set(&id, &key) {
            Ok(()) => app.dock.form.note = Some((true, crate::tf!("Chiave salvata nel {}.", "Key saved in the {}.", crate::keys::place()))),
            Err(e) => app.dock.form.note = Some((false, e)),
        }
        app.dock.form.models_for = Some(id);
        app.dock.form.key_for = None;
        let agents = app.dock.api_agents.clone();
        app.dock.form.refresh_keys(&agents);
    }
    if let Some(id) = asked.remove {
        let was = current.as_deref() == Some(format!("api:{id}").as_str());
        app.dock.api_agents.retain(|a| a.id != id);
        crate::keys::delete(&id);
        if was {
            app.dock.disconnect();
            app.dock.agent.clear();
        }
        app.dock.form.keys.remove(&id);
        save = true;
    }
    if let Some(id) = asked.use_id {
        app.dock.set_agent(&sh, &id);
    }
    if asked.reset {
        app.dock.draft = Some(Draft::defaults());
    }
    if asked.apply || asked.ok {
        if let Some(d) = app.dock.draft.clone() {
            d.commit(&mut app.dock);
            let mut p = sh.prefs();
            if p.language != d.language {
                p.language = d.language.clone();
                crate::lang::set(&p.language);
            }
            if p.tshark_path != d.tshark_path {
                p.tshark_path = d.tshark_path.clone();
                drop(p);
                sh.relocate_tools();
            }
        }
        save = true;
    }
    if asked.ok || asked.close {
        app.dock.settings_open = false;
        app.dock.draft = None;
        app.dock.form.open = false;
    }
    if save {
        app.dock.save(&sh);
    }
}
