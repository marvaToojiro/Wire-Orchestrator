// SPDX-License-Identifier: GPL-2.0-or-later
#include "woa_style.h"

#include <QFile>
#include <QFontDatabase>
#include <QRegularExpression>
#include <QStringList>

namespace Woa {
static bool g_english = false;

bool english()
{
    return g_english;
}

void setEnglish(bool on)
{
    g_english = on;
}


static QString g_sans;
static QString g_mono;

void installFonts()
{
    static bool done = false;
    if (done) {
        return;
    }
    done = true;
    auto load = [](const QString &path) -> QString {
        QFile f(path);
        if (!f.open(QIODevice::ReadOnly)) {
            return QString();
        }
        int id = QFontDatabase::addApplicationFontFromData(f.readAll());
        if (id < 0) {
            return QString();
        }
        const QStringList fams = QFontDatabase::applicationFontFamilies(id);
        return fams.isEmpty() ? QString() : fams.first();
    };
    g_sans = load(":/fonts/IBMPlexSans-Variable.ttf");
    g_mono = load(":/fonts/IBMPlexMono-Regular.ttf");
    if (g_sans.isEmpty()) {
        g_sans = "IBM Plex Sans";
    }
    if (g_mono.isEmpty()) {
        g_mono = "IBM Plex Mono";
    }
}

QFont plex(double pt, int weight)
{
    installFonts();
    QFont f(g_sans);
    f.setPointSizeF(pt);
    f.setWeight(static_cast<QFont::Weight>(weight));
    return f;
}

QFont plexMono(double pt)
{
    installFonts();
    QFont f(g_mono);
    f.setPointSizeF(pt);
    return f;
}

QString panelStyle()
{
    installFonts();
    return QString(R"(
QWidget#woaPanel { background: %BACK%; }
QWidget#woaCard { background: %CARD%; border: 1px solid %BORDER%; border-radius: 10px; }
QWidget#woaComposer { background: %FIELD%; border-top: 1px solid %BORDER%; border-bottom-left-radius: 10px; border-bottom-right-radius: 10px; }
QLabel { color: %INK%; background: transparent; }
QLabel#woaTitle { font-weight: 600; }
QLabel#woaDim { color: %DIM%; }
QLabel#woaFaint { color: %FAINT%; }
QLabel#woaRule { background: %RULE%; min-height: 1px; max-height: 1px; }
QComboBox { background: %FIELD%; color: %INK%; border: 1px solid %FIELD_LINE%; border-radius: 6px; padding: 3px 24px 3px 10px; min-height: 22px; }
QComboBox:hover { background: %HOVER%; border-color: %FIELD_HOVER%; }
QComboBox::drop-down { border: none; width: 22px; }
QComboBox::down-arrow { image: url(:/icons/chevron-down.svg); width: 10px; height: 10px; }
QComboBox QAbstractItemView { background: %CARD%; color: %INK%; border: 1px solid %BORDER%; selection-background-color: %HOVER%; outline: none; }
QPushButton { background: %FIELD%; color: %INK%; border: 1px solid %FIELD_LINE%; border-radius: 6px; padding: 3px 8px; min-height: 20px; }
QPushButton:hover { background: %HOVER%; border-color: %FIELD_HOVER%; }
QPushButton:pressed { background: %PRESS%; }
QPushButton:disabled { color: %FAINT%; }
QPushButton#woaPrimary { background: %ACCENT%; color: %ON_ACCENT%; border: 1px solid %ACCENT%; font-weight: 600; }
QPushButton#woaPrimary:hover { background: #3479d6; }
QPushButton#woaPrimary:disabled { background: %ACCENT_SOFT%; color: %FAINT%; }
QPushButton#woaSelected { background: %ACCENT_SOFT%; color: %SELECTED_INK%; border: 1px solid %ACCENT%; }
QPushButton#woaSmall { background: transparent; border: none; padding: 0 2px; color: %INK%; }
QPushButton#woaSmall:hover { text-decoration: underline; }
QToolButton { background: transparent; border: none; border-radius: 6px; color: %INK%; padding: 2px; }
QToolButton:hover { background: %HOVER%; }
QToolButton#woaRound { background: %ACCENT%; border-radius: 15px; min-width: 30px; max-width: 30px; min-height: 30px; max-height: 30px; }
QToolButton#woaRound:hover { background: #529af5; }
QToolButton#woaFramed { background: %FIELD%; border: 1px solid %FIELD_LINE%; border-radius: 6px; min-width: 24px; min-height: 26px; }
QToolButton#woaFramed:hover { background: %HOVER%; border-color: %FIELD_HOVER%; }
QPlainTextEdit { background: transparent; color: %INK%; border: none; selection-background-color: %ACCENT_SOFT%; }
QScrollArea { background: transparent; border: none; }
QScrollArea > QWidget > QWidget { background: transparent; }
QScrollBar:vertical { background: transparent; width: 8px; margin: 0; }
QScrollBar::handle:vertical { background: %FIELD_LINE%; border-radius: 4px; min-height: 24px; }
QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical { height: 0; }
QCheckBox { color: %INK%; spacing: 6px; }
QCheckBox::indicator { width: 14px; height: 14px; border-radius: 3px; background: %FIELD%; border: 1px solid %FIELD_LINE%; }
QCheckBox::indicator:checked { background: %ACCENT%; border-color: %ACCENT%; image: url(:/icons/check.svg); }
QCheckBox::indicator:hover { border-color: %FIELD_HOVER%; }
QMenu { background: %CARD%; color: %INK%; border: 1px solid %BORDER%; border-radius: 8px; padding: 4px; }
QMenu::item { padding: 5px 10px 5px 26px; border-radius: 5px; }
QMenu::item:selected { background: %HOVER%; }
QMenu::separator { height: 1px; background: %RULE%; margin: 4px 6px; }
QFrame#woaToolGroup { background: %CARD%; border: 1px solid %RULE%; border-radius: 8px; }
QFrame#woaToolDetail { background: %FIELD%; border: 1px solid %RULE%; border-radius: 6px; }
QFrame#woaPlan { background: %CARD%; border: 1px solid %RULE%; border-radius: 8px; }
QFrame#woaApproval { background: %CARD%; border: 1px solid %ACCENT%; border-radius: 10px; }
QFrame#woaApprovalHead { background: %ACCENT_SOFT%; border-top-left-radius: 9px; border-top-right-radius: 9px; }
QFrame#woaErrorBanner { background: %ERROR_FILL%; border: 1px solid %RULE%; border-radius: 8px; }
QFrame#woaQueued { background: %CARD%; border: 1px solid %ACCENT%; border-radius: 6px; }
QFrame#woaBubble { background: %ACCENT_SOFT%; border-radius: 10px; }
QFrame#woaPermWhat { background: %FIELD%; border: 1px solid %FIELD_LINE%; border-radius: 6px; }
QFrame#woaPickRow { border-radius: 6px; }
QFrame#woaPickRowOn { background: %ACCENT_SOFT%; border: 1px solid %ACCENT%; border-radius: 6px; }
QToolTip { background: %CARD%; color: %INK%; border: 1px solid %BORDER%; }
)")
        .replace("%BACK%", BACK).replace("%CARD%", CARD).replace("%BORDER%", BORDER).replace("%FIELD_LINE%", FIELD_LINE).replace("%FIELD_HOVER%", FIELD_HOVER)
        .replace("%FIELD%", FIELD).replace("%INK%", INK).replace("%DIM%", DIM).replace("%FAINT%", FAINT).replace("%RULE%", RULE).replace("%HOVER%", HOVER).replace("%PRESS%", PRESS)
        .replace("%ACCENT_SOFT%", ACCENT_SOFT).replace("%ACCENT%", ACCENT).replace("%ON_ACCENT%", ON_ACCENT).replace("%SELECTED_INK%", SELECTED_INK).replace("%ERROR_FILL%", ERROR_FILL);
}

QString lineStyle()
{
    return QString(R"(
QToolBar#woaLineBar { background: %CANVAS%; border: none; padding: 7px 0; spacing: 0; }
QWidget#woaLineWrap { background: %CANVAS%; }
QFrame#woaLine { background: %BAR%; border: 1px solid %BAR_LINE%; border-radius: 4px; }
QLineEdit#woaLineEdit { background: transparent; border: none; color: %INK%; padding: 0; selection-background-color: %HOVER%; }
QLabel#woaPrompt { color: %PROMPT%; }
QLabel#woaWorking { color: %WORKING%; }
QToolButton#woaLineButton { background: transparent; border: none; border-radius: 3px; }
QToolButton#woaLineButton:hover { background: %HOVER%; }
QFrame#woaHistory { background: %CARD%; border: 1px solid %BORDER%; border-radius: 10px; }
)")
        .replace("%CANVAS%", CMD_CANVAS).replace("%BAR_LINE%", CMD_BAR_LINE).replace("%BAR%", CMD_BAR).replace("%INK%", CMD_INK).replace("%HOVER%", CMD_HOVER).replace("%PROMPT%", CMD_PROMPT).replace("%WORKING%", CMD_WORKING).replace("%CARD%", CARD).replace("%BORDER%", BORDER);
}

QString prefsStyle()
{
    return panelStyle() + QString(R"(
QDialog#woaPrefs { background: %CARD%; }
QWidget#woaSide { background: %SIDE%; border-right: 1px solid %RULE%; }
QFrame#woaSideItem { background: %ACCENT_SOFT%; border-radius: 6px; }
QFrame#woaAgentCard { background: %FOOTER%; border: 1px solid %BORDER%; border-radius: 8px; }
QFrame#woaRadioCard { background: %FIELD%; border: 1px solid %FIELD_LINE%; border-radius: 8px; }
QFrame#woaRadioCardOn { background: %ACCENT_SOFT%; border: 2px solid %ACCENT%; border-radius: 8px; }
QLineEdit { background: %FIELD%; color: %INK%; border: 1px solid %FIELD_LINE%; border-radius: 6px; padding: 3px 8px; min-height: 20px; selection-background-color: %ACCENT_SOFT%; }
QLineEdit:focus { border-color: %FIELD_HOVER%; }
QLineEdit#woaSearch { border: none; background: transparent; }
QFrame#woaSearchBox { background: %FIELD%; border: 1px solid %FIELD_LINE%; border-radius: 6px; }
QTextEdit { background: %FIELD%; color: %INK%; border: 1px solid %FIELD_LINE%; border-radius: 6px; padding: 4px; }
QSpinBox { background: %FIELD%; color: %INK%; border: 1px solid %FIELD_LINE%; border-radius: 6px; padding: 2px 6px; }
QFrame#woaHead { border-bottom: 1px solid %RULE%; }
QFrame#woaFoot { border-top: 1px solid %RULE%; }
QLabel#woaSection { color: %DIM%; font-weight: 600; }
QLabel#woaBadgeSuccess { color: %SUCCESS%; background: %SUCCESS_FILL%; border-radius: 10px; padding: 2px 6px; }
QLabel#woaBadgeWarning { color: %WARNING%; background: #3b3224; border-radius: 10px; padding: 2px 6px; }
QLabel#woaBadgeNeutral { color: %DIM%; background: %FOOTER%; border-radius: 10px; padding: 2px 6px; }
)")
        .replace("%CARD%", CARD).replace("%SIDE%", SIDE).replace("%RULE%", RULE).replace("%ACCENT_SOFT%", ACCENT_SOFT).replace("%FOOTER%", FOOTER).replace("%BORDER%", BORDER)
        .replace("%FIELD_LINE%", FIELD_LINE).replace("%FIELD_HOVER%", FIELD_HOVER).replace("%FIELD%", FIELD).replace("%INK%", INK).replace("%ACCENT%", ACCENT).replace("%DIM%", DIM)
        .replace("%SUCCESS_FILL%", SUCCESS_FILL).replace("%SUCCESS%", SUCCESS).replace("%WARNING%", WARNING);
}

QString escape(const QString &s)
{
    return s.toHtmlEscaped();
}

static QString inlineHtml(const QString &text, bool bold)
{
    QString out;
    QString rest = text;
    bool strong = bold;
    while (!rest.isEmpty()) {
        int b = rest.indexOf("**");
        int c = rest.indexOf('`');
        int cut = rest.size();
        if (b >= 0 && c >= 0) cut = qMin(b, c);
        else if (b >= 0) cut = b;
        else if (c >= 0) cut = c;
        if (cut > 0) {
            QString part = escape(rest.left(cut));
            out += strong ? "<b style=\"color:#ffffff\">" + part + "</b>" : part;
        }
        rest = rest.mid(cut);
        if (rest.startsWith("**")) {
            strong = !strong;
            rest = rest.mid(2);
        } else if (rest.startsWith('`')) {
            QString r = rest.mid(1);
            int end = r.indexOf('`');
            if (end < 0) end = r.size();
            out += "<code style=\"color:" + QString(SELECTED_INK) + ";background:" + QString(FIELD) + "\">" + escape(r.left(end)) + "</code>";
            rest = end < r.size() ? r.mid(end + 1) : QString();
        }
    }
    return out;
}

QString markdownToHtml(const QString &text)
{
    QString html;
    bool inCode = false;
    QString code;
    const QStringList lines = text.split('\n');
    for (const QString &line : lines) {
        if (line.trimmed().startsWith("```")) {
            if (inCode) {
                html += "<pre style=\"background:" + QString(FIELD) + ";color:" + QString(INK) + ";border-radius:6px;padding:6px;font-family:'" + g_mono + "';font-size:" + QString::number(SMALL) + "pt\">" + escape(code.trimmed()) + "</pre>";
                code.clear();
            }
            inCode = !inCode;
            continue;
        }
        if (inCode) {
            code += line + "\n";
            continue;
        }
        QString t = line.trimmed();
        if (t.isEmpty()) {
            html += "<div style=\"height:4px\"></div>";
            continue;
        }
        static const QRegularExpression numbered("^(\\d{1,2})\\. (.*)$");
        QRegularExpressionMatch m = numbered.match(t);
        if (t.startsWith("### ")) {
            html += "<div style=\"font-size:13.5pt\"><b>" + inlineHtml(t.mid(4), true) + "</b></div>";
        } else if (t.startsWith("## ")) {
            html += "<div style=\"font-size:14pt\"><b>" + inlineHtml(t.mid(3), true) + "</b></div>";
        } else if (t.startsWith("# ")) {
            html += "<div style=\"font-size:15pt\"><b>" + inlineHtml(t.mid(2), true) + "</b></div>";
        } else if (t.startsWith("- ") || t.startsWith("* ")) {
            html += "<div style=\"margin-left:4px\"><span style=\"color:" + QString(DIM) + "\">&bull;&nbsp;&nbsp;</span>" + inlineHtml(t.mid(2), false) + "</div>";
        } else if (m.hasMatch()) {
            html += "<div style=\"margin-left:4px\"><span style=\"color:" + QString(DIM) + "\">" + m.captured(1) + ".&nbsp;</span>" + inlineHtml(m.captured(2), false) + "</div>";
        } else {
            html += "<div>" + inlineHtml(t, false) + "</div>";
        }
    }
    if (inCode && !code.isEmpty()) {
        html += "<pre style=\"background:" + QString(FIELD) + ";color:" + QString(INK) + ";border-radius:6px;padding:6px\">" + escape(code.trimmed()) + "</pre>";
    }
    return html;
}

} // namespace Woa
