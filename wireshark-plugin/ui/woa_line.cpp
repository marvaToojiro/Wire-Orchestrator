// SPDX-License-Identifier: GPL-2.0-or-later
#include "woa_line.h"
#include "woa_style.h"

#include <QEvent>
#include <QHBoxLayout>
#include <QJsonArray>
#include <QKeyEvent>
#include <QKeySequence>
#include <QLabel>
#include <QLineEdit>
#include <QMainWindow>
#include <QPainter>
#include <QScrollArea>
#include <QScrollBar>
#include <QTimer>
#include <QToolButton>
#include <QVBoxLayout>

using namespace Woa;

// ---- history ----

WoaHistory::WoaHistory(const WoaSend &send, QWidget *parent) : QFrame(parent), send_(send)
{
    setObjectName("woaHistory");
    setStyleSheet(panelStyle() + lineStyle());
    auto *v = new QVBoxLayout(this);
    v->setContentsMargins(0, 0, 0, 0);
    v->setSpacing(0);
    auto *head = new QWidget;
    head->setFixedHeight(38);
    auto *h = new QHBoxLayout(head);
    h->setContentsMargins(12, 0, 8, 0);
    h->setSpacing(6);
    h->addWidget(WoaItems::label(WT("Cronologia comandi", "Command history"), 13, INK, 600, false));
    h->addStretch();
    auto *nw = new WoaGlyph("newchat");
    nw->setToolTip(WT("Nuova chat (NUOVA)", "New chat (NEW)"));
    connect(nw, &WoaGlyph::clicked, [this] { send_(QJsonObject{{"cmd", "new"}}); });
    h->addWidget(nw);
    auto *hide = new WoaGlyph("restore");
    hide->setToolTip(WT("Nascondi (Esc)", "Hide (Esc)"));
    connect(hide, &WoaGlyph::clicked, [this] { send_(QJsonObject{{"cmd", "history"}, {"on", false}}); });
    h->addWidget(hide);
    v->addWidget(head);
    auto *rule = new QLabel;
    rule->setObjectName("woaRule");
    v->addWidget(rule);
    scroll_ = new QScrollArea;
    scroll_->setWidgetResizable(true);
    scroll_->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    scroll_->setFrameShape(QFrame::NoFrame);
    body_ = new QWidget;
    bodyLayout_ = new QVBoxLayout(body_);
    bodyLayout_->setContentsMargins(12, 12, 12, 12);
    bodyLayout_->setSpacing(10);
    scroll_->setWidget(body_);
    v->addWidget(scroll_, 1);
}

void WoaHistory::apply(const QJsonObject &state)
{
    qint64 rev = static_cast<qint64>(state.value("revision").toDouble());
    const QJsonArray items = state.value("items").toArray();
    if (rev == revision_) {
        for (const auto &p : agoLabels_) {
            if (p.first < items.size()) {
                p.second->setText(items[p.first].toObject().value("ago").toString());
            }
        }
        return;
    }
    revision_ = rev;
    while (bodyLayout_->count() > 0) {
        QLayoutItem *it = bodyLayout_->takeAt(0);
        if (it->widget()) it->widget()->deleteLater();
        delete it;
    }
    agoLabels_.clear();
    if (items.isEmpty()) {
        bodyLayout_->addWidget(WoaItems::label(WT("Qui compare la conversazione con l'agente: le risposte, gli strumenti che usa e i permessi che chiede. Scrivi una domanda nella riga qui sotto, o un comando (AIUTO per l'elenco).", "The conversation with the agent appears here: the answers, the tools it uses and the permissions it asks for. Write a question in the line below, or a command (HELP for the list)."), LABEL, DIM));
    }
    int i = 0;
    while (i < items.size()) {
        QJsonObject it = items[i].toObject();
        if (it.value("kind").toString() == "tool") {
            QList<QPair<int, QJsonObject>> rows;
            while (i < items.size() && items[i].toObject().value("kind").toString() == "tool") {
                rows.append({i, items[i].toObject()});
                ++i;
            }
            bodyLayout_->addWidget(WoaItems::buildToolGroup(rows, send_, agoLabels_));
            continue;
        }
        bodyLayout_->addWidget(WoaItems::build(it, i, send_, agoLabels_));
        ++i;
    }
    if (state.value("busy").toBool()) {
        bodyLayout_->addWidget(WoaItems::label(state.value("busy_text").toString(), CAPTION, DIM, 400, false));
    }
    const QJsonArray queued = state.value("queued").toArray();
    for (int k = 0; k < queued.size(); ++k) {
        bodyLayout_->addWidget(WoaItems::buildQueued(queued[k].toObject(), k, state.value("stopped").toBool(), state.value("editing").toObject(), send_));
    }
    bodyLayout_->addStretch();
    QTimer::singleShot(0, this, [this] { scroll_->verticalScrollBar()->setValue(scroll_->verticalScrollBar()->maximum()); });
}

// ---- the line ----

WoaLine::WoaLine(const WoaSend &send, QMainWindow *window) : QToolBar("Wire Orchestrator Agent", window), send_(send), window_(window)
{
    setObjectName("woaLineBar");
    setMovable(false);
    setFloatable(false);
    setAllowedAreas(Qt::BottomToolBarArea);
    setStyleSheet(lineStyle());
    setContextMenuPolicy(Qt::PreventContextMenu);

    auto *wrap = new QWidget;
    wrap->setObjectName("woaLineWrap");
    auto *wh = new QHBoxLayout(wrap);
    wh->setContentsMargins(12, 0, 12, 0);
    wh->addStretch(1);
    bar_ = new QFrame;
    bar_->setObjectName("woaLine");
    bar_->setFixedHeight(26);
    bar_->setMinimumWidth(360);
    bar_->setMaximumWidth(760);
    bar_->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
    auto *h = new QHBoxLayout(bar_);
    h->setContentsMargins(10, 0, 3, 0);
    h->setSpacing(6);
    auto *prompt = new QLabel(">_");
    prompt->setObjectName("woaPrompt");
    prompt->setFont(plexMono(12.5));
    h->addWidget(prompt);
    input_ = new QLineEdit;
    input_->setObjectName("woaLineEdit");
    input_->setFont(plex(13.0));
    input_->setPlaceholderText(WT("Chiedi all'agente o digita un comando (AIUTO)", "Ask the agent or type a command (HELP)"));
    input_->installEventFilter(this);
    connect(input_, &QLineEdit::textEdited, [this] {
        suggPick_ = -1;
        typedPos_ = -1;
        refreshSuggestions();
    });
    h->addWidget(input_, 1);
    working_ = new QLabel;
    working_->setObjectName("woaWorking");
    working_->setFont(plex(CAPTION));
    working_->hide();
    h->addWidget(working_);
    stop_ = new QToolButton;
    stop_->setObjectName("woaLineButton");
    stop_->setFixedSize(22, 22);
    stop_->setToolTip(WT("Arresta l'agente (Esc). I messaggi in coda restano in coda.", "Stop the agent (Esc). Queued messages stay queued."));
    stop_->setCursor(Qt::PointingHandCursor);
    auto *stopMark = new QLabel;
    stopMark->setFixedSize(9, 9);
    stopMark->setStyleSheet("background:" + QString(CMD_BAD) + "; border-radius: 1.5px;");
    stopMark->setAttribute(Qt::WA_TransparentForMouseEvents);
    auto *sl = new QHBoxLayout(stop_);
    sl->setContentsMargins(0, 0, 0, 0);
    sl->addWidget(stopMark, 0, Qt::AlignCenter);
    connect(stop_, &QToolButton::clicked, [this] { send_(QJsonObject{{"cmd", "stop"}}); });
    stop_->hide();
    h->addWidget(stop_);
    chevron_ = new QToolButton;
    chevron_->setObjectName("woaLineButton");
    chevron_->setFixedSize(22, 22);
    chevron_->setCursor(Qt::PointingHandCursor);
    chevron_->setToolTip(WT("Cronologia comandi: la conversazione con l'agente", "Command history: the conversation with the agent"));
    chevGlyph_ = new WoaGlyph("chevron-up", 20, QColor(CMD_PROMPT));
    chevGlyph_->setAttribute(Qt::WA_TransparentForMouseEvents);
    auto *cl = new QHBoxLayout(chevron_);
    cl->setContentsMargins(0, 0, 0, 0);
    cl->addWidget(chevGlyph_, 0, Qt::AlignCenter);
    dot_ = new QLabel(chevron_);
    dot_->setFixedSize(6, 6);
    dot_->setStyleSheet("background:" + QString(CMD_ACCENT) + "; border-radius: 3px;");
    dot_->move(15, 1);
    dot_->hide();
    connect(chevron_, &QToolButton::clicked, [this] { send_(QJsonObject{{"cmd", "history"}, {"on", !state_.value("history_open").toBool()}}); });
    h->addWidget(chevron_);
    // The way back to a closed panel, always in sight: without it only the shortcut reopens it.
    panel_ = new QToolButton;
    panel_->setObjectName("woaLineButton");
    panel_->setFixedSize(22, 22);
    panel_->setCursor(Qt::PointingHandCursor);
    panelGlyph_ = new WoaGlyph("sparkle", 20, QColor(CMD_PROMPT));
    panelGlyph_->setAttribute(Qt::WA_TransparentForMouseEvents);
    auto *pl = new QHBoxLayout(panel_);
    pl->setContentsMargins(0, 0, 0, 0);
    pl->addWidget(panelGlyph_, 0, Qt::AlignCenter);
    connect(panel_, &QToolButton::clicked, [this] { send_(QJsonObject{{"cmd", "open"}, {"on", !state_.value("open").toBool()}}); });
    h->addWidget(panel_);
    wh->addWidget(bar_, 6);
    wh->addStretch(1);
    addWidget(wrap);

    sugg_ = new QFrame(window);
    sugg_->setObjectName("woaLine");
    sugg_->setStyleSheet(lineStyle());
    suggLayout_ = new QVBoxLayout(sugg_);
    suggLayout_->setContentsMargins(4, 4, 4, 4);
    suggLayout_->setSpacing(0);
    sugg_->hide();
    history_ = new WoaHistory(send, window);
    history_->hide();
    window->installEventFilter(this);
}

QStringList WoaLine::suggestions() const
{
    QString t = input_->text();
    while (t.startsWith(' ')) t = t.mid(1);
    QStringList out;
    if (t.isEmpty() || t.contains(' ')) {
        return out;
    }
    QString up = t.toUpper();
    for (const QJsonObject &c : commands_) {
        QString name = c.value("name").toString();
        if (name.startsWith(up) && name != up) {
            out << name;
        }
    }
    return out;
}

void WoaLine::refreshSuggestions()
{
    const QStringList names = suggestions();
    while (suggLayout_->count() > 0) {
        QLayoutItem *it = suggLayout_->takeAt(0);
        if (it->widget()) it->widget()->deleteLater();
        delete it;
    }
    if (names.isEmpty() || !input_->hasFocus()) {
        sugg_->hide();
        return;
    }
    for (int k = 0; k < names.size(); ++k) {
        QJsonObject c;
        for (const QJsonObject &o : commands_) {
            if (o.value("name").toString() == names[k]) c = o;
        }
        auto *row = new QToolButton;
        row->setObjectName("woaLineButton");
        row->setFixedHeight(22);
        row->setCursor(Qt::PointingHandCursor);
        row->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
        if (k == suggPick_) {
            row->setStyleSheet("QToolButton { background:" + QString(CMD_HOVER) + "; border-radius: 3px; }");
        }
        auto *rh = new QHBoxLayout(row);
        rh->setContentsMargins(8, 0, 8, 0);
        rh->setSpacing(10);
        auto *name = new QLabel(c.value("name").toString() + " " + c.value("args").toString());
        name->setFont(plexMono(12.0));
        name->setStyleSheet("color:" + QString(CMD_INK) + "; background: transparent;");
        name->setFixedWidth(240);
        rh->addWidget(name);
        auto *what = new QLabel(c.value("what").toString());
        what->setFont(plex(CAPTION));
        what->setStyleSheet("color:" + QString(CMD_LABEL) + "; background: transparent;");
        rh->addWidget(what, 1);
        QString n = names[k];
        connect(row, &QToolButton::clicked, [this, n] {
            input_->setText(n + " ");
            suggPick_ = -1;
            input_->setFocus();
            refreshSuggestions();
        });
        suggLayout_->addWidget(row);
    }
    sugg_->show();
    sugg_->raise();
    place();
}

void WoaLine::place()
{
    if (!window_ || !bar_) {
        return;
    }
    QPoint top = bar_->mapTo(window_, QPoint(0, 0));
    if (sugg_->isVisible()) {
        int h = suggLayout_->count() * 22 + 8;
        sugg_->setGeometry(top.x(), top.y() - h - 6, bar_->width(), h);
        sugg_->raise();
    }
    if (history_->isVisible()) {
        int room = top.y();
        int h = qBound(160, int(room * 0.6), 520);
        history_->setGeometry(top.x(), top.y() - h - 6, bar_->width(), h);
        history_->raise();
    }
}

bool WoaLine::eventFilter(QObject *o, QEvent *e)
{
    if (o == window_ && (e->type() == QEvent::Resize || e->type() == QEvent::Move || e->type() == QEvent::LayoutRequest)) {
        QTimer::singleShot(0, this, [this] { place(); });
        return false;
    }
    if (o == input_) {
        if (e->type() == QEvent::FocusOut) {
            QTimer::singleShot(120, this, [this] { if (!input_->hasFocus()) sugg_->hide(); });
        } else if (e->type() == QEvent::FocusIn) {
            refreshSuggestions();
        } else if (e->type() == QEvent::KeyPress) {
            auto *k = static_cast<QKeyEvent *>(e);
            const QStringList names = suggestions();
            if (k->key() == Qt::Key_Return || k->key() == Qt::Key_Enter) {
                if (k->modifiers() & Qt::ControlModifier) {
                    send_(QJsonObject{{"cmd", "send_now"}});
                    return true;
                }
                if (suggPick_ >= 0 && suggPick_ < names.size()) {
                    QString n = names[suggPick_];
                    QJsonObject c;
                    for (const QJsonObject &x : commands_) if (x.value("name").toString() == n) c = x;
                    QString args = c.value("args").toString();
                    suggPick_ = -1;
                    if (args.isEmpty() || args.startsWith('[')) {
                        input_->setText(n);
                        submit();
                    } else {
                        input_->setText(n + " ");
                        refreshSuggestions();
                    }
                    return true;
                }
                submit();
                return true;
            }
            if (k->key() == Qt::Key_Tab && !names.isEmpty()) {
                input_->setText(names[qMax(0, suggPick_)] + " ");
                suggPick_ = -1;
                refreshSuggestions();
                return true;
            }
            if (k->key() == Qt::Key_Up || k->key() == Qt::Key_Down) {
                bool up = k->key() == Qt::Key_Up;
                if (!names.isEmpty()) {
                    if (up) suggPick_ = suggPick_ < 0 ? names.size() - 1 : qMax(0, suggPick_ - 1);
                    else suggPick_ = suggPick_ < 0 ? 0 : qMin(names.size() - 1, suggPick_ + 1);
                    refreshSuggestions();
                } else if (!typed_.isEmpty()) {
                    int n = typed_.size();
                    if (up) typedPos_ = typedPos_ < 0 ? n - 1 : qMax(0, typedPos_ - 1);
                    else typedPos_ = (typedPos_ >= 0 && typedPos_ + 1 < n) ? typedPos_ + 1 : -1;
                    input_->setText(typedPos_ >= 0 ? typed_[typedPos_] : QString());
                }
                return true;
            }
            if (k->key() == Qt::Key_Escape) {
                if (!input_->text().isEmpty()) {
                    input_->clear();
                    refreshSuggestions();
                } else if (state_.value("busy").toBool()) {
                    send_(QJsonObject{{"cmd", "stop"}});
                } else {
                    send_(QJsonObject{{"cmd", "history"}, {"on", false}});
                }
                suggPick_ = -1;
                return true;
            }
        }
    }
    return QToolBar::eventFilter(o, e);
}

void WoaLine::submit()
{
    QString line = input_->text().trimmed();
    if (line.isEmpty()) {
        return;
    }
    typed_.removeAll(line);
    typed_ << line;
    if (typed_.size() > 50) typed_.removeFirst();
    typedPos_ = -1;
    input_->clear();
    sugg_->hide();
    send_(QJsonObject{{"cmd", "line"}, {"text", line}});
    input_->setFocus();
}

void WoaLine::focusInput()
{
    input_->setFocus();
}

void WoaLine::apply(const QJsonObject &state)
{
    state_ = state;
    if (commands_.isEmpty()) {
        for (const QJsonValue &c : state.value("commands").toArray()) {
            commands_.append(c.toObject());
        }
    }
    bool busy = state.value("busy").toBool();
    input_->setPlaceholderText(busy ? WT("Metti in coda un messaggio per quando l'agente avrà terminato", "Queue a message for when the agent has finished") : WT("Chiedi all'agente o digita un comando (AIUTO)", "Ask the agent or type a command (HELP)"));
    stop_->setVisible(busy);
    working_->setVisible(busy);
    if (busy) {
        QString t = state.value("turn_secs").toString();
        working_->setText(t.isEmpty() ? WT("Avvio…", "Starting…") : WT("Sta pensando da ", "Thinking for ") + t);
    }
    bool open = state.value("history_open").toBool();
    bool waiting = state.value("waiting_answer").toBool();
    bool unseen = state.value("unseen").toBool();
    chevGlyph_->setName(open ? "chevron-down" : "chevron-up");
    chevGlyph_->setInk(QColor((waiting || unseen) ? CMD_ACCENT : CMD_PROMPT));
    chevron_->setToolTip(open ? WT("Nascondi la cronologia comandi (Esc)", "Hide the command history (Esc)") : WT("Cronologia comandi: la conversazione con l'agente", "Command history: the conversation with the agent"));
    dot_->setVisible(unseen || waiting);
    bool shown = state.value("open").toBool();
    QString key = QKeySequence("Ctrl+J").toString(QKeySequence::NativeText);
    panel_->setToolTip((shown ? WT("Nascondi il pannello dell'assistente (", "Hide the assistant's panel (") : WT("Mostra il pannello dell'assistente (", "Show the assistant's panel (")) + key + ")");
    panelGlyph_->setInk(QColor(shown ? CMD_PROMPT : CMD_ACCENT));
    if (open != history_->isVisible()) {
        history_->setVisible(open);
        if (open) {
            history_->raise();
        }
    }
    if (open) {
        history_->apply(state);
        place();
    }
}
