// SPDX-License-Identifier: GPL-2.0-or-later
//! The look of Wire Orchestrator Agent: the dark desktop chrome around the work area, and the
//! agent chat's own palette and type (IBM Plex Sans); the values are listed in
//! MECHANICS.md.

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke};
use std::sync::Arc;

static FIGTREE: &[u8] = include_bytes!("../assets/fonts/Figtree-Variable.ttf");
static MONO: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
static PLEX_SANS: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-Variable.ttf");
static PLEX_MONO: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf");
const PLEX_WEIGHTS: [(&str, f32); 4] = [("plex", 400.0), ("plex-medium", 500.0), ("plex-semibold", 600.0), ("plex-bold", 700.0)];

// ---- the window's chrome (the dark analyser look) ----
pub const TOOLBAR_H: f32 = 36.0;
pub const STATUS_H: f32 = 24.0;
pub const COMMAND_H: f32 = 40.0;
pub const TEXT: f32 = 13.0;

pub const CHROME: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2a);
pub const PANE: Color32 = Color32::from_rgb(0x17, 0x17, 0x17);
pub const STATUS: Color32 = Color32::from_rgb(0x32, 0x32, 0x32);
pub const FIELD_BG: Color32 = Color32::from_rgb(0x17, 0x17, 0x17);
pub const TEXT_MAIN: Color32 = Color32::from_rgb(0xdc, 0xdc, 0xdc);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x9b, 0x9b, 0x9b);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0x6e, 0x6e, 0x6e);
pub const SEL: Color32 = Color32::from_rgb(0x06, 0x40, 0xc6);
pub const LINK: Color32 = Color32::from_rgb(0x35, 0x86, 0xff);
pub const PILL: Color32 = Color32::from_rgb(0x97, 0xc4, 0xf0);
pub const PILL_TEXT: Color32 = Color32::from_rgb(0x2e, 0x34, 0x36);
pub const TIP_TOP: Color32 = Color32::from_rgb(0x5d, 0x50, 0x7e);
pub const TIP_BOTTOM: Color32 = Color32::from_rgb(0x46, 0x3a, 0x6a);
pub const TIP_LABEL: Color32 = Color32::from_rgb(0x39, 0x2f, 0x54);
pub const TIP_BODY: Color32 = Color32::from_rgb(0x6a, 0x5e, 0x8a);
pub const CARD: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1b);
pub const CARD_LINE: Color32 = Color32::from_rgb(0x2c, 0x2c, 0x2c);
pub const INDIGO: Color32 = Color32::from_rgb(0x58, 0x65, 0xf2);
pub const RED: Color32 = Color32::from_rgb(0xc0, 0x39, 0x2b);
pub const GREEN: Color32 = Color32::from_rgb(0x8a, 0xe2, 0x34);
pub const HEAD_GREY: Color32 = Color32::from_rgb(0x8c, 0x8c, 0x8c);
/// The agent pill in the toolbar: open, hovered, idle and its border.
pub const AGENT_ON: Color32 = Color32::from_rgb(0x4b, 0x3f, 0x9e);
pub const AGENT_HOVER: Color32 = Color32::from_rgb(0x40, 0x3a, 0x66);
pub const AGENT_OFF: Color32 = Color32::from_rgb(0x36, 0x32, 0x52);
pub const AGENT_LINE: Color32 = Color32::from_rgb(0x7d, 0x6f, 0xe6);
/// Expert severities (error, warning, note, chat).
pub const SEV_ERROR: Color32 = Color32::from_rgb(0xe0, 0x4a, 0x3c);
pub const SEV_WARN: Color32 = Color32::from_rgb(0xe1, 0xdf, 0x75);
pub const SEV_NOTE: Color32 = Color32::from_rgb(0x7f, 0xb4, 0xe8);
pub const SEV_CHAT: Color32 = Color32::from_rgb(0x8f, 0xc1, 0xf0);

// ---- the chat's palette (the Assistente card) ----
pub const CARD_BG: Color32 = Color32::from_rgb(39, 43, 52);
pub const BACK: Color32 = Color32::from_rgb(30, 33, 40);
pub const FOOTER: Color32 = Color32::from_rgb(47, 52, 62);
pub const RULE: Color32 = Color32::from_rgb(53, 59, 71);
pub const BORDER: Color32 = Color32::from_rgb(63, 69, 82);
pub const FIELD: Color32 = Color32::from_rgb(28, 31, 38);
pub const FIELD_LINE: Color32 = Color32::from_rgb(74, 82, 98);
pub const FIELD_HOVER: Color32 = Color32::from_rgb(104, 114, 134);
pub const INK: Color32 = Color32::from_rgb(222, 226, 232);
pub const DIM: Color32 = Color32::from_rgb(180, 187, 200);
pub const FAINT: Color32 = Color32::from_rgb(148, 155, 168);
pub const ACCENT: Color32 = Color32::from_rgb(58, 136, 238);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(42, 70, 110);
pub const SELECTED_INK: Color32 = Color32::from_rgb(156, 199, 245);
pub const ON_ACCENT: Color32 = Color32::from_rgb(15, 22, 32);
pub const WARNING: Color32 = Color32::from_rgb(236, 170, 70);
pub const HOVER: Color32 = Color32::from_rgb(54, 61, 74);
pub const PRESS: Color32 = Color32::from_rgb(64, 72, 88);
pub const SUCCESS: Color32 = Color32::from_rgb(143, 219, 154);
pub const SUCCESS_FILL: Color32 = Color32::from_rgb(44, 74, 51);
pub const ERROR: Color32 = Color32::from_rgb(240, 100, 96);
pub const ERROR_FILL: Color32 = Color32::from_rgb(110, 50, 54);
pub const SIDE: Color32 = Color32::from_rgb(34, 38, 46);

pub const LABEL: f32 = 12.5;
pub const CAPTION: f32 = 11.5;
pub const SMALL: f32 = 11.0;
pub const MSG: f32 = 13.0;
pub const CONTROL_H: f32 = 28.0;
pub const HEADER_H: f32 = 36.0;

// ---- the command line's palette ----
pub const CMD_CANVAS: Color32 = Color32::from_rgb(0x22, 0x28, 0x2f);
pub const CMD_BAR: Color32 = Color32::from_rgb(0x36, 0x3f, 0x4d);
pub const CMD_BAR_LINE: Color32 = Color32::from_rgb(0x55, 0x5f, 0x70);
pub const CMD_HINT: Color32 = Color32::from_rgb(0x87, 0x8d, 0x96);
pub const CMD_PROMPT: Color32 = Color32::from_rgb(0xa3, 0xaa, 0xb4);
pub const CMD_INK: Color32 = Color32::from_rgb(0xd7, 0xdb, 0xe0);
pub const CMD_LABEL: Color32 = Color32::from_rgb(0xb4, 0xba, 0xc3);
pub const CMD_HOVER: Color32 = Color32::from_rgb(0x4e, 0x5a, 0x6e);
pub const CMD_ACCENT: Color32 = Color32::from_rgb(0x3d, 0x8b, 0xfd);
pub const CMD_WORKING: Color32 = Color32::from_rgb(0xe8, 0xb3, 0x3a);
pub const CMD_BAD: Color32 = Color32::from_rgb(0xe0, 0x5a, 0x4e);

fn system_font(path: &str) -> Option<&'static [u8]> {
    let bytes = std::fs::read(path).ok()?;
    let tag = bytes.get(..4)?;
    if tag != [0, 1, 0, 0] && tag != b"OTTO" && tag != b"true" {
        return None;
    }
    Some(Box::leak(bytes.into_boxed_slice()))
}

/// The system's interface and monospaced fonts when present (macOS), else the bundled ones; the
/// chat always uses IBM Plex Sans (400/500/600/700) and Plex Mono.
pub fn install_fonts(ctx: &egui::Context) {
    static LOADED: std::sync::OnceLock<(Option<&'static [u8]>, Option<&'static [u8]>)> = std::sync::OnceLock::new();
    let (ui, mono) = *LOADED.get_or_init(|| {
        if cfg!(target_os = "macos") {
            (system_font("/System/Library/Fonts/SFNS.ttf"), system_font("/System/Library/Fonts/SFNSMono.ttf"))
        } else {
            (None, None)
        }
    });
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("Figtree".into(), Arc::new(FontData::from_static(FIGTREE)));
    fonts.font_data.insert("Mono".into(), Arc::new(FontData::from_static(MONO)));
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "Figtree".into());
    if let Some(b) = ui {
        fonts.font_data.insert("SystemUI".into(), Arc::new(FontData::from_static(b)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "SystemUI".into());
    }
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "Mono".into());
    if let Some(b) = mono {
        fonts.font_data.insert("SystemMono".into(), Arc::new(FontData::from_static(b)));
        fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "SystemMono".into());
    }
    let fallbacks = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (name, weight) in PLEX_WEIGHTS {
        let mut data = FontData::from_static(PLEX_SANS);
        data.tweak.coords = egui::epaint::text::VariationCoords::new([(b"wght", weight)]);
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
        fonts.families.insert(FontFamily::Name(name.into()), std::iter::once(name.to_owned()).chain(fallbacks.iter().cloned()).collect());
    }
    fonts.font_data.insert("plex-mono".into(), Arc::new(FontData::from_static(PLEX_MONO)));
    let mono_fallbacks = fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    fonts.families.insert(FontFamily::Name("plex-mono".into()), std::iter::once("plex-mono".to_owned()).chain(mono_fallbacks).collect());
    ctx.set_fonts(fonts);
}

pub fn plex(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("plex".into()))
}
pub fn plex_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("plex-semibold".into()))
}
pub fn plex_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("plex-bold".into()))
}
pub fn plex_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("plex-mono".into()))
}
pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}
pub fn prop(size: f32) -> FontId {
    FontId::proportional(size)
}

/// The window's global style: dark, grey chrome, near-black panes.
pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANE;
    v.window_fill = Color32::from_rgb(0x24, 0x24, 0x24);
    v.window_stroke = Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44));
    v.extreme_bg_color = FIELD_BG;
    v.faint_bg_color = Color32::from_rgb(0x1e, 0x1e, 0x1e);
    v.code_bg_color = Color32::from_rgb(0x22, 0x22, 0x22);
    v.hyperlink_color = LINK;
    v.selection.bg_fill = SEL;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.override_text_color = Some(TEXT_MAIN);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x3a, 0x3a, 0x3a));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_MAIN);
    v.widgets.inactive.bg_fill = Color32::from_rgb(0x4a, 0x4a, 0x4a);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x46, 0x46, 0x46);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_MAIN);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x55, 0x55, 0x55);
    v.widgets.hovered.bg_fill = Color32::from_rgb(0x55, 0x55, 0x55);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(0x60, 0x60, 0x60);
    v.window_corner_radius = egui::CornerRadius::same(8);
    v.menu_corner_radius = egui::CornerRadius::same(6);
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(120) };
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
        s.spacing.interact_size.y = 20.0;
        s.text_styles.insert(egui::TextStyle::Body, prop(TEXT));
        s.text_styles.insert(egui::TextStyle::Button, prop(TEXT));
        s.text_styles.insert(egui::TextStyle::Small, prop(11.0));
        s.text_styles.insert(egui::TextStyle::Monospace, mono(TEXT));
        s.text_styles.insert(egui::TextStyle::Heading, prop(18.0));
    });
}

/// The chat's widget style, inside the panel and its menus.
pub fn chat_style(ui: &mut egui::Ui) {
    let v = ui.visuals_mut();
    v.override_text_color = Some(INK);
    v.extreme_bg_color = FIELD;
    v.text_edit_bg_color = Some(FIELD);
    v.code_bg_color = FIELD;
    v.hyperlink_color = SELECTED_INK;
    v.selection.bg_fill = ACCENT_SOFT;
    v.selection.stroke = Stroke::new(1.0, SELECTED_INK);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, RULE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, INK);
    v.widgets.noninteractive.bg_fill = CARD_BG;
    for (w, fill, line) in [(&mut v.widgets.inactive, FIELD, FIELD_LINE), (&mut v.widgets.hovered, HOVER, FIELD_HOVER), (&mut v.widgets.active, PRESS, FIELD_HOVER), (&mut v.widgets.open, HOVER, FIELD_HOVER)] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0, line);
        w.fg_stroke = Stroke::new(1.0, INK);
        w.corner_radius = egui::CornerRadius::same(6);
        w.expansion = 0.0;
    }
    let s = ui.style_mut();
    s.spacing.button_padding = egui::vec2(8.0, 3.0);
    s.spacing.interact_size.y = 26.0;
    s.spacing.item_spacing = egui::vec2(6.0, 6.0);
    s.text_styles.insert(egui::TextStyle::Body, plex(LABEL));
    s.text_styles.insert(egui::TextStyle::Button, plex(LABEL));
    s.text_styles.insert(egui::TextStyle::Small, plex(SMALL));
    s.text_styles.insert(egui::TextStyle::Monospace, plex_mono(CAPTION));
    s.text_styles.insert(egui::TextStyle::Heading, plex_semibold(14.0));
}
