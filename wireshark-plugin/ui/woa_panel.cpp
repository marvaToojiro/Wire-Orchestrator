// SPDX-License-Identifier: GPL-2.0-or-later
#include "woa_panel.h"
#include "woa_style.h"

#include <QApplication>
#include <QCheckBox>
#include <QFontMetrics>
#include <QClipboard>
#include <QFileDialog>
#include <QFrame>
#include <QHBoxLayout>
#include <QJsonArray>
#include <QKeyEvent>
#include <QMenu>
#include <QPlainTextEdit>
#include <QScrollBar>
#include <QTimer>
#include <QToolButton>
#include <QVBoxLayout>
#include <QWidgetAction>

using namespace Woa;

static QString introText()
{
    return WT("L'agente lavora sulla cattura aperta in Wireshark. Vedi quello che cambia mentre lo fa (filtri, segni, pacchetti aperti), e ogni messaggio si annulla in un solo passo. Cosa può fare senza chiedere si imposta in Preferenze › Assistente.", "The agent works on the capture open in Wireshark. You see what changes while it does it (filters, marks, opened packets), and every message is undone in a single step. What it may do without asking is set in Preferences › Assistant.");
}

WoaPanel::WoaPanel(const WoaSend &send, QWidget *parent) : QWidget(parent), send_(send)
{
    setObjectName("woaPanel");
    setStyleSheet(panelStyle());
    setMinimumWidth(330);
    auto *outer = new QVBoxLayout(this);
    outer->setContentsMargins(4, 6, 6, 6);
    card_ = new QWidget;
    card_->setObjectName("woaCard");
    auto *v = new QVBoxLayout(card_);
    v->setContentsMargins(0, 0, 0, 0);
    v->setSpacing(0);
    buildHeader(v);
    below_ = new QWidget;
    auto *bv = new QVBoxLayout(below_);
    bv->setContentsMargins(0, 0, 0, 0);
    bv->setSpacing(0);
    buildControls(bv);
    scroll_ = new QScrollArea;
    scroll_->setWidgetResizable(true);
    scroll_->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    scroll_->setFrameShape(QFrame::NoFrame);
    body_ = new QWidget;
    bodyLayout_ = new QVBoxLayout(body_);
    bodyLayout_->setContentsMargins(9, 10, 9, 12);
    bodyLayout_->setSpacing(10);
    bodyLayout_->addStretch();
    scroll_->setWidget(body_);
    bv->addWidget(scroll_, 1);
    buildComposer(bv);
    v->addWidget(below_, 1);
    outer->addWidget(card_);
}

void WoaPanel::buildHeader(QVBoxLayout *v)
{
    auto *head = new QWidget;
    head->setFixedHeight(36);
    auto *h = new QHBoxLayout(head);
    h->setContentsMargins(6, 0, 6, 0);
    h->setSpacing(6);
    h->addWidget(new WoaGlyph("grip", 26, QColor(FAINT)));
    title_ = WoaItems::label(WT("Assistente", "Assistant"), 14, INK, 600, false);
    title_->setObjectName("woaTitle");
    h->addWidget(title_);
    h->addStretch();
    newG_ = new WoaGlyph("newchat");
    newG_->setToolTip(WT("Nuova chat (Cmd+Maiusc+L)", "New chat (Cmd+Shift+L)"));
    connect(newG_, &WoaGlyph::clicked, [this] { send_(QJsonObject{{"cmd", "new"}}); });
    h->addWidget(newG_);
    auto *sep = new QFrame;
    sep->setFixedSize(1, 20);
    sep->setStyleSheet("background:" + QString(BORDER) + ";");
    h->addWidget(sep);
    moreG_ = new WoaGlyph("more");
    moreG_->setToolTip(WT("Altre azioni", "More actions"));
    connect(moreG_, &WoaGlyph::clicked, [this] {
        QMenu m(this);
        m.setFont(plex(LABEL));
        QAction *nw = m.addAction(WT("Nuova chat\tCmd+Maiusc+L", "New chat\tCmd+Shift+L"));
        QAction *copy = m.addAction(WT("Copia la conversazione", "Copy the conversation"));
        QAction *hist = m.addAction(WT("Mostra la cronologia comandi", "Show the command history"));
        m.addSeparator();
        QAction *settings = m.addAction(WT("Impostazioni IA…", "AI settings…"));
        QAction *log = m.addAction(WT("Mostra il registro dell'agente", "Show the agent's log"));
        QAction *chosen = m.exec(moreG_->mapToGlobal(QPoint(0, moreG_->height() + 2)));
        if (chosen == nw) send_(QJsonObject{{"cmd", "new"}});
        else if (chosen == copy) QApplication::clipboard()->setText(send_(QJsonObject{{"cmd", "transcript"}}).value("text").toString());
        else if (chosen == hist) send_(QJsonObject{{"cmd", "history"}, {"on", true}});
        else if (chosen == settings) send_(QJsonObject{{"cmd", "settings"}, {"on", true}});
        else if (chosen == log) send_(QJsonObject{{"cmd", "reveal_log"}});
    });
    h->addWidget(moreG_);
    minG_ = new WoaGlyph("minimize");
    minG_->setToolTip(WT("Riduci a una striscia", "Collapse to a strip"));
    connect(minG_, &WoaGlyph::clicked, [this] { send_(QJsonObject{{"cmd", "minimized"}, {"on", !state_.value("minimized").toBool()}}); });
    h->addWidget(minG_);
    closeG_ = new WoaGlyph("close");
    closeG_->setToolTip(WT("Chiudi l'assistente", "Close the assistant"));
    connect(closeG_, &WoaGlyph::clicked, [this] { send_(QJsonObject{{"cmd", "open"}, {"on", false}}); });
    h->addWidget(closeG_);
    v->addWidget(head);
    auto *rule = new QLabel;
    rule->setObjectName("woaRule");
    v->addWidget(rule);
}

void WoaPanel::buildControls(QVBoxLayout *v)
{
    auto *w = new QWidget;
    auto *cv = new QVBoxLayout(w);
    cv->setContentsMargins(9, 9, 9, 4);
    cv->setSpacing(6);
    auto *row = new QWidget;
    auto *h = new QHBoxLayout(row);
    h->setContentsMargins(0, 0, 0, 0);
    h->setSpacing(6);
    agent_ = new QComboBox;
    agent_->setFont(plex(LABEL));
    agent_->setCursor(Qt::PointingHandCursor);
    agent_->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
    agent_->setMaximumWidth(260);
    connect(agent_, &QComboBox::activated, [this](int i) {
        if (applying_) return;
        QString id = agent_->itemData(i).toString();
        if (id == "__add") send_(QJsonObject{{"cmd", "settings"}, {"on", true}, {"add", true}});
        else if (id == "__settings") send_(QJsonObject{{"cmd", "settings"}, {"on", true}});
        else send_(QJsonObject{{"cmd", "set_agent"}, {"id", id}});
    });
    h->addWidget(agent_, 1);
    model_ = new QComboBox;
    model_->setFont(plex(LABEL));
    model_->setCursor(Qt::PointingHandCursor);
    model_->setFixedWidth(70);
    connect(model_, &QComboBox::activated, [this](int i) {
        if (applying_) return;
        QString v = model_->itemData(i).toString();
        if (!v.isEmpty()) send_(QJsonObject{{"cmd", "set_model"}, {"value", v}});
    });
    h->addWidget(model_);
    cv->addWidget(row);
    auto *row2 = new QWidget;
    auto *h2 = new QHBoxLayout(row2);
    h2->setContentsMargins(0, 0, 0, 0);
    h2->setSpacing(6);
    connect_ = new QPushButton(WT("Connetti", "Connect"));
    connect_->setFont(plex(LABEL));
    connect_->setCursor(Qt::PointingHandCursor);
    connect(connect_, &QPushButton::clicked, [this] {
        QString phase = state_.value("phase").toString();
        send_(QJsonObject{{"cmd", (phase == "starting" || phase == "ready") ? "disconnect" : "connect"}});
    });
    h2->addWidget(connect_);
    startNote_ = WoaItems::label("", CAPTION, DIM, 400, false);
    h2->addWidget(startNote_);
    h2->addStretch();
    cv->addWidget(row2);
    v->addWidget(w);
}

void WoaPanel::buildComposer(QVBoxLayout *v)
{
    composer_ = new QWidget;
    composer_->setObjectName("woaComposer");
    auto *cv = new QVBoxLayout(composer_);
    cv->setContentsMargins(8, 6, 8, 9);
    cv->setSpacing(7);
    attached_ = new QWidget;
    auto *ah = new QHBoxLayout(attached_);
    ah->setContentsMargins(0, 0, 0, 0);
    ah->setSpacing(4);
    attached_->hide();
    cv->addWidget(attached_);
    input_ = new QPlainTextEdit;
    input_->setFont(plex(MSG));
    input_->setPlaceholderText(WT("Chiedi all'agente di analizzare la cattura…", "Ask the agent to analyse the capture…"));
    input_->setFrameShape(QFrame::NoFrame);
    input_->setVerticalScrollBarPolicy(Qt::ScrollBarAsNeeded);
    input_->setFixedHeight(34);
    input_->installEventFilter(this);
    connect(input_->document(), &QTextDocument::contentsChanged, this, &WoaPanel::growComposer);
    cv->addWidget(input_);
    auto *row = new QWidget;
    auto *h = new QHBoxLayout(row);
    h->setContentsMargins(0, 0, 0, 0);
    h->setSpacing(6);
    plus_ = new QToolButton;
    plus_->setObjectName("woaFramed");
    plus_->setToolTip(WT("Allega un file", "Attach a file"));
    plus_->setFixedSize(26, 28);
    auto *plusGlyph = new WoaGlyph("plus", 24);
    plusGlyph->setAttribute(Qt::WA_TransparentForMouseEvents);
    auto *pl = new QHBoxLayout(plus_);
    pl->setContentsMargins(0, 0, 0, 0);
    pl->addWidget(plusGlyph);
    connect(plus_, &QToolButton::clicked, [this] {
        QMenu m(this);
        m.setFont(plex(LABEL));
        QAction *pick = m.addAction(WT("Scegli un file…", "Choose a file…"));
        QAction *clear = nullptr;
        if (!state_.value("files").toArray().isEmpty()) clear = m.addAction(WT("Togli i file allegati", "Remove the attached files"));
        QAction *chosen = m.exec(plus_->mapToGlobal(QPoint(0, -8)));
        if (chosen == pick) {
            QString p = QFileDialog::getOpenFileName(this, WT("Allega un file al messaggio", "Attach a file to the message"));
            if (!p.isEmpty()) send_(QJsonObject{{"cmd", "add_file"}, {"path", p}});
        } else if (clear && chosen == clear) {
            send_(QJsonObject{{"cmd", "clear_files"}});
        }
    });
    h->addWidget(plus_);
    perms_ = new QComboBox;
    perms_->setFont(plex(LABEL));
    perms_->setCursor(Qt::PointingHandCursor);
    perms_->setFixedWidth(112);
    perms_->addItem(WT("Chiedi", "Ask"), "ask");
    perms_->addItem(WT("Modifiche", "Changes"), "wire");
    perms_->addItem(WT("Tutto", "All"), "all");
    connect(perms_, &QComboBox::activated, [this](int i) {
        if (applying_) return;
        send_(QJsonObject{{"cmd", "set_perms"}, {"id", perms_->itemData(i).toString()}});
    });
    h->addWidget(perms_);
    h->addStretch();
    queue_ = new QPushButton(WT("Metti in coda", "Queue"));
    queue_->setFont(plex(LABEL));
    queue_->setToolTip(WT("Invia quando l'agente avrà terminato (Invio)", "Send when the agent has finished (Enter)"));
    queue_->setCursor(Qt::PointingHandCursor);
    connect(queue_, &QPushButton::clicked, [this] { submit(false); });
    queue_->hide();
    h->addWidget(queue_);
    sendG_ = new WoaGlyph("send", 30, QColor(ON_ACCENT));
    sendG_->setToolTip("Invia (Invio; Maiusc+Invio va a capo)");
    connect(sendG_, &WoaGlyph::clicked, [this] {
        if (state_.value("busy").toBool()) send_(QJsonObject{{"cmd", "stop"}});
        else submit(false);
    });
    h->addWidget(sendG_);
    cv->addWidget(row);
    auto *row2 = new QWidget;
    auto *h2 = new QHBoxLayout(row2);
    h2->setContentsMargins(0, 0, 0, 0);
    h2->setSpacing(6);
    attachView_ = new QCheckBox(WT("Allega vista", "Attach view"));
    attachView_->setFont(plex(LABEL));
    attachView_->setToolTip(WT("Manda con il messaggio le righe dell'elenco dei pacchetti intorno alla selezione", "Send with the message the rows of the packet list around the selection"));
    attachView_->setCursor(Qt::PointingHandCursor);
    connect(attachView_, &QCheckBox::toggled, [this](bool on) { if (!applying_) send_(QJsonObject{{"cmd", "attach"}, {"view", on}}); });
    attachSel_ = new QCheckBox(WT("Allega selezione", "Attach selection"));
    attachSel_->setFont(plex(LABEL));
    attachSel_->setToolTip(WT("Manda con il messaggio il pacchetto selezionato", "Send the selected packet with the message"));
    attachSel_->setCursor(Qt::PointingHandCursor);
    connect(attachSel_, &QCheckBox::toggled, [this](bool on) { if (!applying_) send_(QJsonObject{{"cmd", "attach"}, {"sel", on}}); });
    // The style sheet's indicator is wider than the one the size hint counts: without this the
    // label loses its last letter.
    for (QCheckBox *c : {attachView_, attachSel_}) {
        c->setMinimumWidth(QFontMetrics(c->font()).horizontalAdvance(c->text()) + 16 + 6 + 8);
    }
    context_ = new QPushButton(WT("Scegli il contesto", "Choose the context"));
    context_->setFont(plex(LABEL));
    context_->setCursor(Qt::PointingHandCursor);
    connect(context_, &QPushButton::clicked, [this] {
        QMenu m(this);
        m.setFont(plex(LABEL));
        QJsonObject win = state_.value("window").toObject();
        int marked = win.value("marked").toArray().size();
        QString filter = win.value("filter").toString();
        QString stream = win.value("stream").toString();
        QJsonArray picked = state_.value("picked").toArray();
        auto has = [&](const QString &k) { for (const QJsonValue &p : picked) if (p.toString() == k) return true; return false; };
        QAction *t = m.addAction(WT("Cosa mandare all'agente con il messaggio", "What to send to the agent with the message"));
        t->setEnabled(false);
        QAction *am = m.addAction(QString(WT("Pacchetti segnati (%1)", "Marked packets (%1)")).arg(marked));
        am->setCheckable(true); am->setChecked(has("marked")); am->setEnabled(marked > 0);
        QAction *af = m.addAction(filter.isEmpty() ? WT("Filtro applicato (nessuno)", "Filter applied (none)") : WT("Filtro «", "Filter «") + filter.left(28) + "»");
        af->setCheckable(true); af->setChecked(has("filter")); af->setEnabled(!filter.isEmpty());
        QAction *as = m.addAction(stream.isEmpty() ? WT("Flusso del pacchetto selezionato (nessuno)", "Stream of the selected packet (none)") : WT("Flusso ", "Stream ") + stream + WT(" del pacchetto selezionato", " of the selected packet"));
        as->setCheckable(true); as->setChecked(has("stream")); as->setEnabled(!stream.isEmpty());
        QAction *chosen = m.exec(context_->mapToGlobal(QPoint(0, -8)));
        if (chosen == am) send_(QJsonObject{{"cmd", "pick"}, {"kind", "marked"}, {"on", am->isChecked()}});
        else if (chosen == af) send_(QJsonObject{{"cmd", "pick"}, {"kind", "filter"}, {"on", af->isChecked()}});
        else if (chosen == as) send_(QJsonObject{{"cmd", "pick"}, {"kind", "stream"}, {"on", as->isChecked()}});
    });
    h2->addWidget(attachView_);
    h2->addWidget(attachSel_);
    h2->addWidget(context_);
    h2->addStretch();
    cv->addWidget(row2);
    changes_ = WoaItems::label("", CAPTION, DIM, 400, false);
    changes_->hide();
    cv->addWidget(changes_);
    v->addWidget(composer_);
}

bool WoaPanel::eventFilter(QObject *o, QEvent *e)
{
    if (o == input_ && e->type() == QEvent::KeyPress) {
        auto *k = static_cast<QKeyEvent *>(e);
        if ((k->key() == Qt::Key_Return || k->key() == Qt::Key_Enter)) {
            if (k->modifiers() & Qt::ShiftModifier) {
                return false;
            }
            submit(k->modifiers() & Qt::ControlModifier);
            return true;
        }
        if (k->key() == Qt::Key_Escape && state_.value("busy").toBool()) {
            send_(QJsonObject{{"cmd", "stop"}});
            return true;
        }
    }
    return QWidget::eventFilter(o, e);
}

void WoaPanel::growComposer()
{
    int lines = qMax(1, input_->document()->blockCount());
    int h = qMin(160, lines * input_->fontMetrics().lineSpacing() + 18);
    input_->setFixedHeight(qMax(34, h));
}

void WoaPanel::submit(bool now)
{
    QString text = input_->toPlainText();
    if (text.trimmed().isEmpty() && !now) {
        return;
    }
    input_->clear();
    send_(QJsonObject{{"cmd", "send"}, {"text", text}, {"now", now}});
    input_->setFocus();
}

void WoaPanel::focusComposer()
{
    input_->setFocus();
}

void WoaPanel::rebuildPicker(const QJsonObject &state)
{
    const QJsonArray choices = state.value("choices").toArray();
    QString current = state.value("agent").toObject().value("id").toString();
    const QJsonArray missing = state.value("missing").toArray();
    QString key = QString::number(choices.size()) + "|" + current + "|" + QString::number(missing.size());
    if (pickerShown_ && key == pickerKey_) {
        return;
    }
    pickerShown_ = true;
    pickerKey_ = key;
    while (bodyLayout_->count() > 0) {
        QLayoutItem *it = bodyLayout_->takeAt(0);
        if (it->widget()) it->widget()->deleteLater();
        delete it;
    }
    agoLabels_.clear();
    bodyLayout_->setSpacing(6);
    if (choices.isEmpty()) {
        bodyLayout_->addSpacing(18);
        auto *w = new QWidget;
        auto *v = new QVBoxLayout(w);
        v->setContentsMargins(0, 0, 0, 0);
        v->setSpacing(8);
        v->setAlignment(Qt::AlignHCenter);
        auto *disc = new WoaGlyph("sparkle", 44, QColor(SELECTED_INK));
        disc->setStyleSheet("background:" + QString(ACCENT_SOFT) + "; border-radius: 22px;");
        v->addWidget(disc, 0, Qt::AlignHCenter);
        auto *t = WoaItems::label(WT("Configura un assistente", "Set up an assistant"), 14, INK, 600);
        t->setAlignment(Qt::AlignHCenter);
        v->addWidget(t);
        auto *b = WoaItems::label(WT("Aggiungi un servizio con la tua chiave (Anthropic, OpenAI, OpenRouter, Mistral, Gemini, DeepSeek), un modello su questo computer (LM Studio, Ollama) o installa un agente (Claude Code, Codex, OpenCode, Gemini CLI).", "Add a service with your own key (Anthropic, OpenAI, OpenRouter, Mistral, Gemini, DeepSeek), a model on this computer (LM Studio, Ollama) or install an agent (Claude Code, Codex, OpenCode, Gemini CLI)."), LABEL, DIM);
        b->setAlignment(Qt::AlignHCenter);
        v->addWidget(b);
        auto *add = new QPushButton(WT("Aggiungi agente…", "Add agent…"));
        add->setObjectName("woaPrimary");
        add->setFont(plex(LABEL, 600));
        add->setCursor(Qt::PointingHandCursor);
        connect(add, &QPushButton::clicked, [this] { send_(QJsonObject{{"cmd", "settings"}, {"on", true}, {"add", true}}); });
        v->addWidget(add, 0, Qt::AlignHCenter);
        bodyLayout_->addWidget(w);
    } else {
        auto *head = new QWidget;
        auto *h = new QHBoxLayout(head);
        h->setContentsMargins(0, 0, 0, 0);
        h->addWidget(WoaItems::label(WT("Agente", "Agent"), MSG, INK, 400, false));
        h->addStretch();
        auto *add = new QPushButton(WT("Aggiungi agente…", "Add agent…"));
        add->setFont(plex(LABEL));
        add->setCursor(Qt::PointingHandCursor);
        connect(add, &QPushButton::clicked, [this] { send_(QJsonObject{{"cmd", "settings"}, {"on", true}, {"add", true}}); });
        auto *refresh = new QPushButton(WT("Aggiorna", "Refresh"));
        refresh->setFont(plex(LABEL));
        refresh->setToolTip(WT("Cerca di nuovo gli agenti installati su questo computer", "Look again for the agents installed on this computer"));
        refresh->setCursor(Qt::PointingHandCursor);
        connect(refresh, &QPushButton::clicked, [this] { send_(QJsonObject{{"cmd", "refresh_agents"}}); });
        h->addWidget(add);
        h->addWidget(refresh);
        bodyLayout_->addWidget(head);
        for (const QJsonValue &c : choices) {
            QJsonObject o = c.toObject();
            bool on = o.value("id").toString() == current;
            auto *row = new QPushButton(o.value("title").toString());
            row->setFont(plex(MSG));
            row->setCursor(Qt::PointingHandCursor);
            row->setFixedHeight(28);
            row->setStyleSheet(on ? "QPushButton { text-align: left; padding-left: 10px; background:" + QString(ACCENT_SOFT) + "; border: 1px solid " + QString(ACCENT) + "; border-radius: 6px; color:" + QString(INK) + "; }" : "QPushButton { text-align: left; padding-left: 10px; background: transparent; border: none; border-radius: 6px; color:" + QString(INK) + "; } QPushButton:hover { background:" + QString(HOVER) + "; }");
            QString id = o.value("id").toString();
            connect(row, &QPushButton::clicked, [this, id] { send_(QJsonObject{{"cmd", "set_agent"}, {"id", id}}); });
            bodyLayout_->addWidget(row);
        }
        if (!missing.isEmpty()) {
            QStringList names;
            for (const QJsonValue &m : missing) names << m.toObject().value("title").toString() + WT(" (installalo e accedi: ", " (install it and sign in: ") + m.toObject().value("login").toString() + ")";
            auto *l = WoaItems::label(WT("Non installato: ", "Not installed: ") + names.join("; "), SMALL, FAINT);
            bodyLayout_->addWidget(l);
        }
    }
    bodyLayout_->addStretch();
    auto *intro = new QWidget;
    auto *iv = new QVBoxLayout(intro);
    iv->setContentsMargins(0, 0, 0, 0);
    iv->setSpacing(8);
    iv->addWidget(WoaItems::label(introText(), MSG, DIM));
    iv->addWidget(WoaItems::label(WT("I dati vengono inviati solo all'agente che esegui, con il tuo account.", "Data is sent only to the agent you run, with your account."), CAPTION, DIM));
    iv->addWidget(WoaItems::label(WT("Scrivi la tua richiesta nella casella del messaggio.", "Write your request in the message box."), MSG, INK));
    bodyLayout_->addWidget(intro);
}

void WoaPanel::rebuildTranscript(const QJsonObject &state)
{
    pickerShown_ = false;
    QScrollBar *sb = scroll_->verticalScrollBar();
    bool atBottom = sb->value() >= sb->maximum() - 8;
    while (bodyLayout_->count() > 0) {
        QLayoutItem *it = bodyLayout_->takeAt(0);
        if (it->widget()) it->widget()->deleteLater();
        delete it;
    }
    agoLabels_.clear();
    bodyLayout_->setSpacing(10);
    const QJsonArray items = state.value("items").toArray();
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
        if (it.value("kind").toString() == "text" && state.value("busy").toBool() && i + 1 == items.size()) {
            it["live"] = true;
        }
        bodyLayout_->addWidget(WoaItems::build(it, i, send_, agoLabels_));
        ++i;
    }
    if (state.value("busy").toBool()) {
        bodyLayout_->addWidget(WoaItems::label(state.value("busy_text").toString(), CAPTION, DIM, 400, false));
    }
    const QJsonArray queued = state.value("queued").toArray();
    QJsonObject editing = state.value("editing").toObject();
    bool stopped = state.value("stopped").toBool();
    for (int k = 0; k < queued.size(); ++k) {
        bodyLayout_->addWidget(WoaItems::buildQueued(queued[k].toObject(), k, stopped, editing, send_));
    }
    if (!queued.isEmpty() && (state.value("busy").toBool() || stopped)) {
        auto *b = new QPushButton(WT("Invia subito", "Send now"));
        b->setFont(plex(LABEL));
        b->setCursor(Qt::PointingHandCursor);
        b->setToolTip(state.value("busy").toBool() ? WT("Arresta il lavoro in corso e invia subito il primo messaggio in coda (Cmd+Invio)", "Stop the work in progress and send the first queued message now (Cmd+Enter)") : WT("Invia il primo messaggio in coda", "Send the first queued message"));
        connect(b, &QPushButton::clicked, [this] { send_(QJsonObject{{"cmd", "send_now"}}); });
        bodyLayout_->addWidget(b, 0, Qt::AlignLeft);
    }
    bodyLayout_->addStretch();
    // Follow the conversation: the newest item is at the bottom.
    Q_UNUSED(atBottom);
    QTimer::singleShot(0, this, [this] { scroll_->verticalScrollBar()->setValue(scroll_->verticalScrollBar()->maximum()); });
}

void WoaPanel::refreshAgo(const QJsonObject &state)
{
    const QJsonArray items = state.value("items").toArray();
    for (const auto &p : agoLabels_) {
        if (p.first < items.size()) {
            p.second->setText(items[p.first].toObject().value("ago").toString());
        }
    }
}

void WoaPanel::apply(const QJsonObject &state)
{
    applying_ = true;
    state_ = state;
    bool waiting = state.value("waiting_answer").toBool();
    QColor ink(waiting ? ACCENT : INK);
    title_->setStyleSheet("color:" + ink.name() + "; background: transparent;");
    for (WoaGlyph *g : {closeG_, minG_, moreG_, newG_}) {
        g->setInk(ink);
    }
    bool minimized = state.value("minimized").toBool();
    minG_->setName(minimized ? "restore" : "minimize");
    minG_->setToolTip(minimized ? WT("Espandi l'assistente", "Expand the assistant") : WT("Riduci a una striscia", "Collapse to a strip"));
    below_->setVisible(!minimized);

    // Agent and model dropdowns.
    const QJsonArray choices = state.value("choices").toArray();
    QString current = state.value("agent").toObject().value("id").toString();
    QString currentTitle = state.value("agent").toObject().value("title").toString();
    agent_->blockSignals(true);
    agent_->clear();
    int sel = -1;
    for (const QJsonValue &c : choices) {
        QJsonObject o = c.toObject();
        agent_->addItem(o.value("title").toString(), o.value("id").toString());
        if (o.value("id").toString() == current) sel = agent_->count() - 1;
    }
    if (choices.isEmpty()) {
        agent_->addItem(WT("Nessun agente", "No agent"), "");
        sel = 0;
    }
    agent_->insertSeparator(agent_->count());
    agent_->addItem(WT("Aggiungi agente…", "Add agent…"), "__add");
    agent_->addItem(WT("Impostazioni IA…", "AI settings…"), "__settings");
    agent_->setCurrentIndex(sel >= 0 ? sel : 0);
    agent_->blockSignals(false);
    bool showModel = state.value("show_model").toBool();
    model_->setVisible(showModel);
    model_->blockSignals(true);
    model_->clear();
    const QJsonArray models = state.value("models").toArray();
    QString mc = state.value("model_current").toString();
    int msel = -1;
    for (const QJsonValue &m : models) {
        QJsonObject o = m.toObject();
        QString name = o.value("name").toString().isEmpty() ? o.value("value").toString() : o.value("name").toString();
        model_->addItem(name, o.value("value").toString());
        if (o.value("value").toString() == mc) msel = model_->count() - 1;
    }
    if (models.isEmpty()) {
        model_->addItem(state.value("model_name").toString(), "");
        msel = 0;
    }
    model_->setCurrentIndex(msel >= 0 ? msel : 0);
    model_->blockSignals(false);
    QString phase = state.value("phase").toString();
    connect_->setText(phase == "off" ? WT("Connetti", "Connect") : phase == "failed" ? WT("Riprova", "Retry") : WT("Arresta", "Stop"));
    connect_->setToolTip(phase == "off" ? WT("Avvia l'agente ora; anche il primo messaggio lo avvia", "Start the agent now; the first message starts it too") : WT("Chiude la sessione con l'agente; la conversazione resta", "Closes the session with the agent; the conversation stays"));
    startNote_->setText(phase == "starting" ? state.value("status").toObject().value("text").toString() : QString());

    // Body: picker or transcript.
    bool empty = state.value("items").toArray().isEmpty() && !state.value("busy").toBool() && state.value("queued").toArray().isEmpty();
    qint64 rev = static_cast<qint64>(state.value("revision").toDouble());
    if (empty) {
        rebuildPicker(state);
        revision_ = -1;
    } else if (rev != revision_) {
        revision_ = rev;
        rebuildTranscript(state);
    } else {
        refreshAgo(state);
    }

    // Composer.
    bool busy = state.value("busy").toBool();
    input_->setPlaceholderText(busy ? WT("Metti in coda un messaggio per quando l'agente avrà terminato…", "Queue a message for when the agent has finished…") : WT("Chiedi all'agente di analizzare la cattura…", "Ask the agent to analyse the capture…"));
    QString perms = state.value("perms").toString();
    for (int i = 0; i < perms_->count(); ++i) {
        if (perms_->itemData(i).toString() == perms) perms_->setCurrentIndex(i);
    }
    perms_->setToolTip(state.value("perms_title").toString());
    queue_->setVisible(busy);
    queue_->setEnabled(!input_->toPlainText().trimmed().isEmpty());
    sendG_->setName(busy ? "stop" : "send");
    sendG_->setToolTip(busy ? WT("Arresta (Esc). I messaggi in coda restano in coda.", "Stop (Esc). Queued messages stay queued.") : "Invia (Invio; Maiusc+Invio va a capo)");
    attachView_->setChecked(state.value("attach_view").toBool());
    attachSel_->setChecked(state.value("attach_sel").toBool());
    int n = state.value("turn_changes").toInt();
    changes_->setVisible(busy);
    changes_->setText(n == 1 ? WT("1 modifica", "1 change") : QString(WT("%1 modifiche", "%1 changes")).arg(n));
    // Attached chips.
    QLayout *al = attached_->layout();
    while (al->count() > 0) {
        QLayoutItem *it = al->takeAt(0);
        if (it->widget()) it->widget()->deleteLater();
        delete it;
    }
    const QJsonArray picked = state.value("picked").toArray();
    const QJsonArray files = state.value("files").toArray();
    for (const QJsonValue &p : picked) {
        QString k = p.toString();
        QString text = k == "marked" ? WT("Pacchetti segnati", "Marked packets") : k == "filter" ? WT("Filtro applicato", "Filter applied") : WT("Flusso selezionato", "Selected stream");
        auto *chip = new QPushButton(text + "  ×");
        chip->setFont(plex(SMALL));
        chip->setCursor(Qt::PointingHandCursor);
        chip->setStyleSheet("QPushButton { background:" + QString(ACCENT_SOFT) + "; color:" + QString(SELECTED_INK) + "; border: none; border-radius: 10px; padding: 1px 8px; }");
        connect(chip, &QPushButton::clicked, [this, k] { send_(QJsonObject{{"cmd", "pick"}, {"kind", k}, {"on", false}}); });
        al->addWidget(chip);
    }
    for (const QJsonValue &f : files) {
        auto *chip = new QPushButton("File: " + f.toString() + "  ×");
        chip->setFont(plex(SMALL));
        chip->setCursor(Qt::PointingHandCursor);
        chip->setStyleSheet("QPushButton { background:" + QString(ACCENT_SOFT) + "; color:" + QString(SELECTED_INK) + "; border: none; border-radius: 10px; padding: 1px 8px; }");
        connect(chip, &QPushButton::clicked, [this] { send_(QJsonObject{{"cmd", "clear_files"}}); });
        al->addWidget(chip);
    }
    static_cast<QHBoxLayout *>(al)->addStretch();
    attached_->setVisible(!picked.isEmpty() || !files.isEmpty());
    applying_ = false;
}
