// SPDX-License-Identifier: GPL-2.0-or-later
// The look of the agent's panel inside Wireshark: the chat's palette and type (IBM Plex Sans),
// as listed in MECHANICS.md, as Qt style sheets and fonts.
#pragma once

#include <QColor>
#include <QFont>
#include <QString>

namespace Woa {
// The chat's palette.
constexpr const char *CARD = "#272b34";
constexpr const char *BACK = "#1e2128";
constexpr const char *FOOTER = "#2f343e";
constexpr const char *RULE = "#353b47";
constexpr const char *BORDER = "#3f4552";
constexpr const char *FIELD = "#1c1f26";
constexpr const char *FIELD_LINE = "#4a5262";
constexpr const char *FIELD_HOVER = "#687286";
constexpr const char *INK = "#dee2e8";
constexpr const char *DIM = "#b4bbc8";
constexpr const char *FAINT = "#949ba8";
constexpr const char *ACCENT = "#3a88ee";
constexpr const char *ACCENT_SOFT = "#2a466e";
constexpr const char *SELECTED_INK = "#9cc7f5";
constexpr const char *ON_ACCENT = "#0f1620";
constexpr const char *WARNING = "#ecaa46";
constexpr const char *HOVER = "#363d4a";
constexpr const char *PRESS = "#404858";
constexpr const char *SUCCESS = "#8fdb9a";
constexpr const char *SUCCESS_FILL = "#2c4a33";
constexpr const char *ERROR_ = "#f06460";
constexpr const char *ERROR_FILL = "#6e3236";
constexpr const char *SIDE = "#22262e";
// The command line's palette.
constexpr const char *CMD_CANVAS = "#22282f";
constexpr const char *CMD_BAR = "#363f4d";
constexpr const char *CMD_BAR_LINE = "#555f70";
constexpr const char *CMD_HINT = "#878d96";
constexpr const char *CMD_PROMPT = "#a3aab4";
constexpr const char *CMD_INK = "#d7dbe0";
constexpr const char *CMD_LABEL = "#b4bac3";
constexpr const char *CMD_HOVER = "#4e5a6e";
constexpr const char *CMD_ACCENT = "#3d8bfd";
constexpr const char *CMD_WORKING = "#e8b33a";
constexpr const char *CMD_BAD = "#e05a4e";

constexpr double LABEL = 12.5;
constexpr double CAPTION = 11.5;
constexpr double SMALL = 11.0;
constexpr double MSG = 13.0;

/// Load IBM Plex Sans and Plex Mono from the resources (once).
void installFonts();
/// The chat's face: Plex Sans at a size and weight (400, 500, 600, 700).
QFont plex(double pt, int weight = 400);
QFont plexMono(double pt);
/// The style sheet of the panel (and of its dialogs).
QString panelStyle();
QString lineStyle();
QString prefsStyle();
/// The panel's language: English, or Italian. The core decides (the person's choice, else
/// the language Wireshark runs in) and says it in every state.
bool english();
void setEnglish(bool on);
/// Text with HTML escaped.
QString escape(const QString &s);
/// The agent's prose: headings, bullets and numbers, **bold**, `code`, fenced blocks → HTML.
QString markdownToHtml(const QString &text);
} // namespace Woa

/// A text for the person, in the panel's language.
inline QString WT(const char *it, const char *en)
{
    return QString::fromUtf8(Woa::english() ? en : it);
}
