// SPDX-License-Identifier: GPL-2.0-or-later
//! The pieces the chat is built from: badges, buttons, dropdowns, glyphs, tool rows, approval
//! cards, banners, section headers and radio cards, in the chat's palette (see style.rs).

use crate::style::*;
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

pub use crate::engine::{Tone, ToolState, ago, clip, span};

/// The ink and the fill of a tone.
pub fn tone_colors(t: Tone) -> (Color32, Color32) {
    match t {
        Tone::Neutral => (DIM, FOOTER),
        Tone::Working => (SELECTED_INK, ACCENT_SOFT),
        Tone::Success => (SUCCESS, SUCCESS_FILL),
        Tone::Warning => (WARNING, WARNING.gamma_multiply(0.12)),
        Tone::Error => (ERROR, ERROR_FILL),
    }
}

/// A compact state pill: caption type, 22 high, round ends.
pub fn badge(ui: &mut Ui, label: &str, tone: Tone) -> Response {
    let (ink, fill) = tone_colors(tone);
    let g = ui.painter().layout_no_wrap(label.to_owned(), plex(CAPTION), ink);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 12.0, 22.0), Sense::hover());
    ui.painter().rect_filled(rect, 10.0, fill);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, ink);
    resp
}

/// The shared button: a dark field with a light border, 26 high.
pub fn button(ui: &mut Ui, label: &str) -> Response {
    let r = ui.add(egui::Button::new(RichText::new(label).font(plex(LABEL))).min_size(vec2(0.0, 26.0)));
    hand(ui, &r);
    r
}

pub fn button_enabled(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    let r = ui.add_enabled(enabled, egui::Button::new(RichText::new(label).font(plex(LABEL))).min_size(vec2(0.0, 26.0)));
    hand(ui, &r);
    r
}

/// The small button (Copia messaggio, Modifica, ×): no padding, the label's own height.
pub fn small_button(ui: &mut Ui, label: &str) -> Response {
    let r = ui.add(egui::Button::new(RichText::new(label).font(plex(LABEL))).small());
    hand(ui, &r);
    r
}

/// The accent action: blue with dark ink.
pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
    primary_enabled(ui, true, label)
}

pub fn primary_enabled(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    let r = ui.scope(|ui| {
        let v = ui.visuals_mut();
        v.widgets.inactive.weak_bg_fill = ACCENT;
        v.widgets.hovered.weak_bg_fill = ACCENT.gamma_multiply(0.9);
        v.widgets.active.weak_bg_fill = ACCENT.gamma_multiply(0.8);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.bg_stroke = Stroke::new(1.0, ACCENT);
        }
        ui.add_enabled(enabled, egui::Button::new(RichText::new(label).font(plex_semibold(LABEL)).color(if enabled { ON_ACCENT } else { FAINT })).min_size(vec2(0.0, 26.0)))
    });
    hand(ui, &r.inner);
    r.inner
}

/// A selected small button (Predefinito on the current agent).
pub fn selected_button(ui: &mut Ui, label: &str) -> Response {
    let r = ui.add(egui::Button::new(RichText::new(label).font(plex(LABEL)).color(SELECTED_INK)).fill(ACCENT_SOFT).stroke(Stroke::new(1.0, ACCENT)).min_size(vec2(0.0, 26.0)));
    hand(ui, &r);
    r
}

pub fn hand(ui: &Ui, r: &Response) {
    if r.hovered() && ui.is_enabled() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

/// The glyphs of the header and the composer, drawn as line icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Close,
    Minimize,
    Restore,
    More,
    NewChat,
    Plus,
    Gear,
    Search,
}

/// A 26 point square icon button with a hover fill.
pub fn glyph_button(ui: &mut Ui, glyph: Glyph, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, HOVER);
    }
    paint_glyph(ui.painter(), rect, glyph, if resp.hovered() { Color32::WHITE } else { INK });
    hand(ui, &resp);
    resp.on_hover_text(tip)
}

pub fn paint_glyph(p: &egui::Painter, rect: Rect, glyph: Glyph, ink: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.5, ink);
    match glyph {
        Glyph::Close => {
            let d = 4.5;
            p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], s);
            p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], s);
        }
        Glyph::Minimize => chevron(p, c, ink, Dir::Up),
        Glyph::Restore => chevron(p, c, ink, Dir::Down),
        Glyph::More => {
            for dx in [-5.5, 0.0, 5.5] {
                p.circle_filled(c + vec2(dx, 0.0), 1.6, ink);
            }
        }
        Glyph::NewChat => {
            let page = Rect::from_center_size(c + vec2(-1.5, -0.5), vec2(10.0, 13.0));
            let fold = 3.5;
            let pts = vec![page.left_top(), pos2(page.right() - fold, page.top()), pos2(page.right(), page.top() + fold), page.right_bottom(), page.left_bottom(), page.left_top()];
            p.add(egui::Shape::line(pts, Stroke::new(1.3, ink)));
            let b = pos2(page.right() + 0.5, page.bottom() - 0.5);
            p.circle_filled(b, 4.2, CARD_BG);
            p.circle_stroke(b, 3.6, Stroke::new(1.2, ink));
            p.line_segment([b + vec2(-1.8, 0.0), b + vec2(1.8, 0.0)], Stroke::new(1.1, ink));
            p.line_segment([b + vec2(0.0, -1.8), b + vec2(0.0, 1.8)], Stroke::new(1.1, ink));
        }
        Glyph::Plus => {
            p.line_segment([c + vec2(-4.5, 0.0), c + vec2(4.5, 0.0)], Stroke::new(1.4, ink));
            p.line_segment([c + vec2(0.0, -4.5), c + vec2(0.0, 4.5)], Stroke::new(1.4, ink));
        }
        Glyph::Gear => {
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * 4.5, c + d * 7.0], Stroke::new(2.2, ink));
            }
            p.circle_stroke(c, 4.8, Stroke::new(1.6, ink));
            p.circle_filled(c, 1.6, ink);
        }
        Glyph::Search => {
            p.circle_stroke(c + vec2(-1.5, -1.5), 4.2, Stroke::new(1.4, ink));
            p.line_segment([c + vec2(1.6, 1.6), c + vec2(5.0, 5.0)], Stroke::new(1.6, ink));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Right,
}

pub fn chevron(p: &egui::Painter, c: Pos2, ink: Color32, dir: Dir) {
    let (a, b, e) = match dir {
        Dir::Up => (vec2(-4.5, 2.2), vec2(0.0, -2.3), vec2(4.5, 2.2)),
        Dir::Down => (vec2(-4.5, -2.2), vec2(0.0, 2.3), vec2(4.5, -2.2)),
        Dir::Right => (vec2(-2.2, -4.5), vec2(2.3, 0.0), vec2(-2.2, 4.5)),
    };
    p.add(egui::Shape::line(vec![c + a, c + b, c + e], Stroke::new(1.4, ink)));
}

pub fn small_chevron(p: &egui::Painter, c: Pos2, ink: Color32, dir: Dir) {
    let (a, b, e) = match dir {
        Dir::Up => (vec2(-3.5, 1.8), vec2(0.0, -1.8), vec2(3.5, 1.8)),
        Dir::Down => (vec2(-3.5, -1.8), vec2(0.0, 1.8), vec2(3.5, -1.8)),
        Dir::Right => (vec2(-1.8, -3.5), vec2(1.8, 0.0), vec2(-1.8, 3.5)),
    };
    p.add(egui::Shape::line(vec![c + a, c + b, c + e], Stroke::new(1.2, ink)));
}

/// The header's grip: two columns of three dots.
pub fn grip(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(10.0, 26.0), Sense::hover());
    for col in [-2.0, 2.0] {
        for row in [-4.5, 0.0, 4.5] {
            ui.painter().circle_filled(rect.center() + vec2(col, row), 1.15, FAINT);
        }
    }
}

/// A field that opens a menu: the text on the left, a chevron on the right, 28 high.
pub fn dropdown(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, text: &str, width: f32) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(width, CONTROL_H), Sense::hover());
    let resp = ui.interact(rect, egui::Id::new(("chat-dropdown", id)), Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    p.rect_filled(rect, 6.0, if resp.hovered() || open { HOVER } else { FIELD });
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, if resp.hovered() || open { FIELD_HOVER } else { FIELD_LINE }), StrokeKind::Inside);
    let text_rect = Rect::from_min_max(pos2(rect.left() + 10.0, rect.top()), pos2(rect.right() - 24.0, rect.bottom()));
    let g = truncated(ui, text, plex(LABEL), INK, text_rect.width());
    ui.painter().galley(pos2(text_rect.left(), rect.center().y - g.size().y / 2.0), g, INK);
    small_chevron(ui.painter(), pos2(rect.right() - 13.0, rect.center().y), INK, Dir::Down);
    hand(ui, &resp);
    resp
}

/// Text on one row, cut with «…» when it doesn't fit.
pub fn truncated(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping { max_width: width.max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    ui.fonts_mut(|f| f.layout_job(job))
}

/// A checkbox: a 14 point box, blue with a dark check when on.
pub fn checkbox(ui: &mut Ui, label: &str, value: &mut bool) -> Response {
    let g = ui.painter().layout_no_wrap(label.to_owned(), plex(LABEL), INK);
    let w = 14.0 + if label.is_empty() { 0.0 } else { 6.0 + g.size().x };
    let (rect, mut resp) = ui.allocate_exact_size(vec2(w, 24.0f32.max(g.size().y)), Sense::click());
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    let b = Rect::from_center_size(pos2(rect.left() + 7.0, rect.center().y), vec2(14.0, 14.0));
    let p = ui.painter();
    if *value {
        p.rect_filled(b, 3.0, if resp.hovered() { ACCENT.gamma_multiply(0.9) } else { ACCENT });
        check_glyph(p, b.shrink(2.5), ON_ACCENT);
    } else {
        p.rect_filled(b, 3.0, if resp.hovered() { HOVER } else { FIELD });
        p.rect_stroke(b, 3.0, Stroke::new(1.0, if resp.hovered() { FIELD_HOVER } else { FIELD_LINE }), StrokeKind::Inside);
    }
    if !label.is_empty() {
        p.galley(pos2(b.right() + 6.0, rect.center().y - g.size().y / 2.0), g, INK);
    }
    hand(ui, &resp);
    resp
}

pub fn check_glyph(p: &egui::Painter, r: Rect, ink: Color32) {
    let pts = vec![pos2(r.left() + r.width() * 0.08, r.top() + r.height() * 0.52), pos2(r.left() + r.width() * 0.4, r.top() + r.height() * 0.82), pos2(r.right() - r.width() * 0.05, r.top() + r.height() * 0.18)];
    p.add(egui::Shape::line(pts, Stroke::new(1.8, ink)));
}

pub fn radio_dot(p: &egui::Painter, c: Pos2, on: bool, hovered: bool) {
    if on {
        p.circle_filled(c, 7.0, ACCENT);
        p.circle_filled(c, 3.0, ON_ACCENT);
    } else {
        p.circle_filled(c, 7.0, if hovered { HOVER } else { FIELD });
        p.circle_stroke(c, 6.5, Stroke::new(1.0, FIELD_LINE));
    }
}

/// The 15 point status mark of a tool row: a hollow circle, a turning arc, a green check, a red ×.
pub fn paint_tool_status(ui: &Ui, rect: Rect, state: ToolState) {
    let p = ui.painter();
    let c = rect.center();
    let radius = (rect.width() - 4.0) / 2.0;
    match state {
        ToolState::Pending => {
            p.circle_stroke(c, radius, Stroke::new(1.0, DIM));
        }
        ToolState::Running => {
            let phase = ui.input(|i| i.time) as f32 * 3.0;
            let pts = (0..=24).map(|k| {
                let a = phase + k as f32 / 24.0 * std::f32::consts::TAU * 0.75;
                c + vec2(a.cos(), a.sin()) * radius
            });
            p.add(egui::Shape::line(pts.collect(), Stroke::new(2.0, ACCENT)));
            ui.ctx().request_repaint();
        }
        ToolState::Done => {
            p.circle_filled(c, rect.width() / 2.0, SUCCESS_FILL);
            check_glyph(p, rect.shrink(3.5), SUCCESS);
        }
        ToolState::Failed => {
            p.circle_filled(c, rect.width() / 2.0, ERROR_FILL);
            let d = 3.0;
            p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], Stroke::new(1.4, ERROR));
            p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], Stroke::new(1.4, ERROR));
        }
    }
}

/// The card around consecutive tool calls.
pub fn tool_group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    egui::Frame::NONE.fill(CARD_BG).stroke(Stroke::new(1.0, RULE)).corner_radius(8).inner_margin(3).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 2.0;
        add(ui)
    })
}

/// The box of a tool's arguments or result.
pub fn tool_detail(ui: &mut Ui, text: &str) {
    egui::Frame::NONE.fill(FIELD).stroke(Stroke::new(1.0, RULE)).corner_radius(6).inner_margin(egui::Margin::symmetric(9, 6)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        egui::ScrollArea::vertical().max_height(180.0).id_salt(ui.next_auto_id()).show(ui, |ui| {
            let shown: String = text.chars().take(8000).collect();
            ui.add(egui::Label::new(RichText::new(shown).font(plex_mono(SMALL)).color(INK)).wrap().selectable(true));
        });
    });
}

fn shield(p: &egui::Painter, r: Rect, ink: Color32) {
    let c = r.center();
    let w = r.width() * 0.36;
    let top = r.top() + r.height() * 0.12;
    let pts = vec![
        pos2(c.x, top),
        pos2(c.x + w, top + r.height() * 0.14),
        pos2(c.x + w, c.y + r.height() * 0.04),
        pos2(c.x, r.bottom() - r.height() * 0.1),
        pos2(c.x - w, c.y + r.height() * 0.04),
        pos2(c.x - w, top + r.height() * 0.14),
        pos2(c.x, top),
    ];
    p.add(egui::Shape::line(pts, Stroke::new(1.4, ink)));
}

/// The approval card: a blue band with a shield and the question, then the body.
pub fn approval<R>(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::NONE
        .fill(CARD_BG)
        .stroke(Stroke::new(1.0, ACCENT))
        .corner_radius(10)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::Frame::NONE.fill(ACCENT_SOFT).corner_radius(CornerRadius { nw: 9, ne: 9, sw: 0, se: 0 }).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (icon, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    shield(ui.painter(), icon, SELECTED_INK);
                    ui.add(egui::Label::new(RichText::new(title).font(plex_semibold(LABEL)).color(INK)).wrap());
                });
            });
            egui::Frame::NONE
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    body(ui)
                })
                .inner
        })
        .inner
}

/// A notice: neutral grey, or the error's red.
pub fn banner<R>(ui: &mut Ui, tone: Tone, add: impl FnOnce(&mut Ui) -> R) -> R {
    let (_, fill) = tone_colors(tone);
    egui::Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0, RULE))
        .corner_radius(8)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            add(ui)
        })
        .inner
}

/// Wrapped text in a font and colour.
pub fn text(ui: &mut Ui, text: &str, font: FontId, color: Color32) -> Response {
    ui.add(egui::Label::new(RichText::new(text).font(font).color(color)).wrap())
}

/// The empty state: a round blue disc with the assistant's sparkle, a title and its text.
pub fn empty(ui: &mut Ui, title: &str, body: &str, add: impl FnOnce(&mut Ui)) {
    let width = ui.available_width().min(300.0);
    ui.vertical_centered(|ui| {
        ui.set_max_width(width);
        ui.spacing_mut().item_spacing.y = 8.0;
        let (disc, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
        ui.painter().circle_filled(disc.center(), 22.0, ACCENT_SOFT);
        sparkle(ui.painter(), disc.shrink(12.0), SELECTED_INK);
        ui.add(egui::Label::new(RichText::new(title).font(plex_semibold(14.0)).color(INK)).wrap());
        ui.add(egui::Label::new(RichText::new(body).font(plex(LABEL)).color(DIM)).wrap());
        add(ui);
    });
}

/// The assistant's sparkle: a four-pointed star and a small one.
pub fn sparkle(p: &egui::Painter, r: Rect, ink: Color32) {
    let star = |c: Pos2, s: f32| {
        let k = s * 0.28;
        vec![c + vec2(0.0, -s), c + vec2(k, -k), c + vec2(s, 0.0), c + vec2(k, k), c + vec2(0.0, s), c + vec2(-k, k), c + vec2(-s, 0.0), c + vec2(-k, -k)]
    };
    p.add(egui::Shape::convex_polygon(star(r.center() + vec2(-1.0, 1.0), r.width() * 0.42), ink, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(star(pos2(r.right() - 1.5, r.top() + 2.0), r.width() * 0.17), ink, Stroke::NONE));
}

/// The ⚠ of the riskiest choice.
pub fn warning_sign(p: &egui::Painter, r: Rect) {
    let pts = vec![pos2(r.center().x, r.top() + 1.0), pos2(r.right() - 0.5, r.bottom() - 1.0), pos2(r.left() + 0.5, r.bottom() - 1.0)];
    p.add(egui::Shape::convex_polygon(pts, WARNING, Stroke::NONE));
    p.text(pos2(r.center().x, r.center().y + 1.5), Align2::CENTER_CENTER, "!", plex_semibold(9.5), ON_ACCENT);
}

/// A section header of the preferences: a chevron, the title in capitals, a count, a rule.
/// Returns whether it was clicked.
pub fn section_header(ui: &mut Ui, title: &str, count: Option<usize>, open: bool) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
    let p = ui.painter();
    small_chevron(p, pos2(rect.left() + 6.0, rect.center().y), if resp.hovered() { INK } else { DIM }, if open { Dir::Down } else { Dir::Right });
    let g = p.layout_no_wrap(title.to_uppercase(), plex_semibold(CAPTION), DIM);
    let x = rect.left() + 20.0;
    let gw = g.size().x;
    p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, DIM);
    let mut end = x + gw + 12.0;
    if let Some(n) = count {
        let cg = p.layout_no_wrap(n.to_string(), plex(SMALL), DIM);
        let pill = Rect::from_center_size(pos2(end + 8.0, rect.center().y), vec2(cg.size().x.max(8.0) + 12.0, 20.0));
        p.rect_filled(pill, 10.0, FOOTER);
        p.galley(pill.center() - cg.size() / 2.0, cg, DIM);
        end = pill.right() + 12.0;
    }
    if end < rect.right() {
        p.hline(end..=rect.right(), rect.center().y, Stroke::new(1.0, RULE));
    }
    hand(ui, &resp);
    resp.clicked()
}

/// A radio card of the permissions: the selected one blue with a 2 point accent border.
pub fn radio_card(ui: &mut Ui, selected: bool, title: &str, note: &str, warn: bool, width: f32) -> Response {
    let inner_w = width - 2.0 * 16.0;
    let title_g = ui.painter().layout(title.to_owned(), plex_semibold(13.0), if selected { SELECTED_INK } else { INK }, inner_w - 22.0 - if warn { 20.0 } else { 0.0 });
    let note_g = ui.painter().layout(note.to_owned(), plex(CAPTION), DIM, inner_w);
    let h = 12.0 + title_g.size().y + 6.0 + note_g.size().y + 12.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, h.max(64.0)), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 8.0, ACCENT_SOFT);
        p.rect_stroke(rect, 8.0, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
    } else {
        p.rect_filled(rect, 8.0, if resp.hovered() { HOVER } else { FIELD });
        p.rect_stroke(rect, 8.0, Stroke::new(1.0, FIELD_LINE), StrokeKind::Inside);
    }
    let top = rect.top() + 12.0;
    radio_dot(p, pos2(rect.left() + 22.0, top + title_g.size().y / 2.0), selected, resp.hovered());
    let mut x = rect.left() + 36.0;
    if warn {
        warning_sign(p, Rect::from_min_size(pos2(x, top + title_g.size().y / 2.0 - 7.5), vec2(15.0, 14.0)));
        x += 20.0;
    }
    let th = title_g.size().y;
    p.galley(pos2(x, top), title_g, INK);
    p.galley(pos2(rect.left() + 16.0, top + th + 6.0), note_g, DIM);
    hand(ui, &resp);
    resp
}

/// A thin line across.
pub fn rule(ui: &mut Ui) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, RULE));
}

/// A menu under a button, in the chat's look. `keep_open` keeps it open while its checkboxes
/// change.
pub fn popup<R>(button: &Response, width: f32, keep_open: bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let frame = egui::Frame::new()
        .fill(CARD_BG)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(8)
        .inner_margin(4)
        .shadow(egui::epaint::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(100) });
    let mut p = egui::Popup::menu(button).width(width).frame(frame);
    if keep_open {
        p = p.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    }
    p.show(|ui| {
        chat_style(ui);
        ui.set_width(width - 8.0);
        ui.spacing_mut().item_spacing.y = 1.0;
        add(ui)
    })
    .map(|r| r.inner)
}

/// A row of a menu, with a check when it's the current one.
pub fn menu_row(ui: &mut Ui, text: &str, checked: bool) -> Response {
    menu_row_key(ui, text, "", checked)
}

pub fn menu_row_key(ui: &mut Ui, text: &str, key: &str, checked: bool) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
    let cy = rect.center().y;
    if resp.hovered() {
        ui.painter().rect_filled(rect, 5.0, HOVER);
    }
    if checked {
        check_glyph(ui.painter(), Rect::from_center_size(pos2(rect.left() + 13.0, cy), vec2(10.0, 10.0)), SELECTED_INK);
    }
    let mut right = rect.right() - 8.0;
    if !key.is_empty() {
        let kg = ui.painter().layout_no_wrap(key.to_owned(), plex(SMALL), FAINT);
        right -= kg.size().x;
        ui.painter().galley(pos2(right, cy - kg.size().y / 2.0), kg, FAINT);
        right -= 10.0;
    }
    let g = truncated(ui, text, plex(LABEL), INK, right - rect.left() - 26.0);
    ui.painter().galley(pos2(rect.left() + 26.0, cy - g.size().y / 2.0), g, INK);
    hand(ui, &resp);
    resp
}

pub fn menu_sep(ui: &mut Ui) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 7.0), Sense::hover());
    ui.painter().hline(r.x_range().shrink(4.0), r.center().y, Stroke::new(1.0, RULE));
}

/// The ⓘ beside a checkbox.
pub fn info(ui: &mut Ui, tip: &str) {
    let (r, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
    let c = r.center();
    ui.painter().circle_stroke(c, 6.5, Stroke::new(1.1, DIM));
    ui.painter().text(c + vec2(0.0, 0.5), Align2::CENTER_CENTER, "i", plex_semibold(9.5), DIM);
    resp.on_hover_text(tip);
}

/// The agent's own icon (a four-point sparkle in a ring), for the toolbar pill.
pub fn agent_icon(p: &egui::Painter, r: Rect, ink: Color32) {
    sparkle(p, r, ink);
}
