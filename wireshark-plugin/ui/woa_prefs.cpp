// SPDX-License-Identifier: GPL-2.0-or-later
#include "woa_prefs.h"
#include "woa_style.h"

#include <QCheckBox>
#include <QCloseEvent>
#include <QComboBox>
#include <QEvent>
#include <QTimer>
#include <QFrame>
#include <QHBoxLayout>
#include <QJsonArray>
#include <QKeyEvent>
#include <QLabel>
#include <QLineEdit>
#include <QPushButton>
#include <QScrollArea>
#include <QSpinBox>
#include <QTextEdit>
#include <QToolButton>
#include <QVBoxLayout>

using namespace Woa;

static QPushButton *btn(const QString &text, const char *name = nullptr)
{
    auto *b = new QPushButton(text);
    b->setFont(plex(LABEL, name && QString(name) == "woaPrimary" ? 600 : 400));
    if (name) {
        b->setObjectName(name);
    }
    b->setCursor(Qt::PointingHandCursor);
    return b;
}

static void clearLayout(QLayout *l)
{
    while (l && l->count() > 0) {
        QLayoutItem *it = l->takeAt(0);
        if (it->widget()) it->widget()->deleteLater();
        if (it->layout()) clearLayout(it->layout());
        delete it;
    }
}

static QLabel *badge(const QString &text, const QString &kind)
{
    auto *l = new QLabel(text);
    l->setObjectName(kind == "success" ? "woaBadgeSuccess" : kind == "warning" ? "woaBadgeWarning" : "woaBadgeNeutral");
    l->setFont(plex(SMALL, 600));
    return l;
}

WoaPrefs::WoaPrefs(const WoaSend &send, QWidget *parent) : QDialog(parent), send_(send)
{
    setObjectName("woaPrefs");
    setWindowTitle(WT("Preferenze · Assistente", "Preferences · Assistant"));
    setStyleSheet(prefsStyle());
    setModal(false);
    resize(960, 680);
    setMinimumSize(560, 420);
    auto *v = new QVBoxLayout(this);
    v->setContentsMargins(0, 0, 0, 0);
    v->setSpacing(0);

    // Head: gear, «Preferenze», search, ×.
    auto *head = new QFrame;
    head->setObjectName("woaHead");
    head->setFixedHeight(46);
    auto *hh = new QHBoxLayout(head);
    hh->setContentsMargins(14, 0, 14, 0);
    hh->setSpacing(8);
    hh->addWidget(new WoaGlyph("gear", 20, QColor(ACCENT)));
    hh->addWidget(WoaItems::label(WT("Preferenze", "Preferences"), 15, INK, 600, false));
    hh->addStretch();
    auto *searchBox = new QFrame;
    searchBox->setObjectName("woaSearchBox");
    auto *sh = new QHBoxLayout(searchBox);
    sh->setContentsMargins(6, 1, 8, 1);
    sh->setSpacing(4);
    sh->addWidget(new WoaGlyph("search", 16, QColor(FAINT)));
    search_ = new QLineEdit;
    search_->setObjectName("woaSearch");
    search_->setFont(plex(LABEL));
    search_->setPlaceholderText(WT("Cerca nelle impostazioni", "Search the settings"));
    search_->setFixedWidth(200);
    connect(search_, &QLineEdit::textChanged, [this](const QString &t) {
        query_ = t.trimmed().toLower();
        filterSections();
    });
    sh->addWidget(search_);
    hh->addWidget(searchBox);
    auto *close = new WoaGlyph("close");
    close->setToolTip(WT("Chiudi (Esc)", "Close (Esc)"));
    connect(close, &WoaGlyph::clicked, [this] { closeAsked(); });
    hh->addWidget(close);
    v->addWidget(head);

    // Middle: sidebar + page.
    auto *mid = new QWidget;
    auto *mh = new QHBoxLayout(mid);
    mh->setContentsMargins(0, 0, 0, 0);
    mh->setSpacing(0);
    auto *side = new QWidget;
    side->setObjectName("woaSide");
    side->setFixedWidth(236);
    auto *sv = new QVBoxLayout(side);
    sv->setContentsMargins(14, 14, 14, 14);
    sv->setSpacing(6);
    sv->addWidget(WoaItems::label(WT("ESTENDI", "EXTEND"), CAPTION, DIM, 600, false));
    auto *item = new QFrame;
    item->setObjectName("woaSideItem");
    item->setFixedHeight(30);
    auto *ih = new QHBoxLayout(item);
    ih->setContentsMargins(10, 0, 10, 0);
    ih->setSpacing(8);
    ih->addWidget(new WoaGlyph("sparkle", 18, QColor(SELECTED_INK)));
    ih->addWidget(WoaItems::label(WT("Assistente", "Assistant"), 13, SELECTED_INK, 600, false));
    ih->addStretch();
    sv->addWidget(item);
    sv->addStretch();
    mh->addWidget(side);
    auto *scroll = new QScrollArea;
    scroll->setWidgetResizable(true);
    scroll->setFrameShape(QFrame::NoFrame);
    scroll->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    page_ = new QWidget;
    pageLayout_ = new QVBoxLayout(page_);
    pageLayout_->setContentsMargins(26, 20, 26, 20);
    pageLayout_->setSpacing(12);
    buildPage();
    scroll->setWidget(page_);
    mh->addWidget(scroll, 1);
    v->addWidget(mid, 1);

    // Foot.
    auto *foot = new QFrame;
    foot->setObjectName("woaFoot");
    foot->setFixedHeight(54);
    auto *fh = new QHBoxLayout(foot);
    fh->setContentsMargins(14, 0, 14, 0);
    fh->setSpacing(8);
    auto *reset = btn(WT("Ripristina i valori predefiniti della pagina", "Restore the page's default values"));
    connect(reset, &QPushButton::clicked, [this] {
        draft_ = Draft();
        applying_ = true;
        show_->setChecked(true);
        folded_->setChecked(true);
        language_->setCurrentIndex(0);
        turnLimit_->setValue(0);
        instructions_->setPlainText(QString());
        tsharkPath_->setText(QString());
        applying_ = false;
        rebuildPermCards();
        rebuildAlways();
        apply_->setEnabled(!(draft_ == saved_));
    });
    fh->addWidget(reset);
    fh->addStretch();
    apply_ = btn(WT("Applica", "Apply"));
    apply_->setEnabled(false);
    connect(apply_, &QPushButton::clicked, [this] { commit(false); });
    auto *cancel = btn(WT("Annulla", "Cancel"));
    connect(cancel, &QPushButton::clicked, [this] { closeAsked(); });
    auto *ok = btn("OK", "woaPrimary");
    connect(ok, &QPushButton::clicked, [this] { commit(true); });
    fh->addWidget(apply_);
    fh->addWidget(cancel);
    fh->addWidget(ok);
    v->addWidget(foot);
}

QWidget *WoaPrefs::section(const QString &key, const QString &title, const QString &words, bool defaultOpen, QWidget *content, QLabel **countLabel)
{
    auto *w = new QWidget;
    auto *v = new QVBoxLayout(w);
    v->setContentsMargins(0, 0, 0, 0);
    v->setSpacing(8);
    auto *head = new QToolButton;
    head->setCursor(Qt::PointingHandCursor);
    head->setFixedHeight(28);
    head->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
    head->setStyleSheet("QToolButton { background: transparent; border: none; border-radius: 6px; } QToolButton:hover { background:" + QString(HOVER) + "; }");
    auto *hh = new QHBoxLayout(head);
    hh->setContentsMargins(4, 0, 4, 0);
    hh->setSpacing(8);
    bool open = opened_.value(key, defaultOpen);
    auto *chev = new WoaGlyph(open ? "chevron-down" : "chevron-right", 14, QColor(DIM));
    chev->setAttribute(Qt::WA_TransparentForMouseEvents);
    hh->addWidget(chev);
    auto *t = WoaItems::label(title, 13.5, INK, 600, false);
    t->setTextInteractionFlags(Qt::NoTextInteraction);
    hh->addWidget(t);
    auto *count = badge("", "neutral");
    count->hide();
    hh->addWidget(count);
    if (countLabel) {
        *countLabel = count;
    }
    hh->addStretch();
    v->addWidget(head);
    content->setVisible(open);
    v->addWidget(content);
    auto *rule = new QLabel;
    rule->setObjectName("woaRule");
    v->addWidget(rule);
    connect(head, &QToolButton::clicked, [this, key, content, chev] {
        bool now = !content->isVisible();
        opened_[key] = now;
        content->setVisible(now);
        chev->setName(now ? "chevron-down" : "chevron-right");
    });
    sections_.append({w, (title + " " + words).toLower()});
    return w;
}

void WoaPrefs::buildPage()
{
    pageLayout_->addWidget(WoaItems::label(WT("Assistente", "Assistant"), 22, INK, 600, false));
    pageLayout_->addWidget(WoaItems::label(WT("Agenti, permessi e modo in cui appare il loro lavoro.", "Agents, permissions and how their work is shown."), LABEL, DIM));
    pageLayout_->addSpacing(6);

    // Controlli dell'assistente.
    auto *controls = new QWidget;
    auto *cv = new QVBoxLayout(controls);
    cv->setContentsMargins(22, 0, 0, 4);
    cv->setSpacing(6);
    show_ = new QCheckBox(WT("Mostra l'assistente", "Show the assistant"));
    show_->setFont(plex(LABEL));
    show_->setToolTip(WT("Il pannello della chat a destra dei pacchetti. Si apre anche con Cmd+J.", "The chat panel to the right of the packets. It also opens with Cmd+J."));
    connect(show_, &QCheckBox::toggled, [this](bool on) { if (!applying_) { draft_.show = on; apply_->setEnabled(!(draft_ == saved_)); } });
    cv->addWidget(show_);
    cv->addWidget(WoaItems::label(WT("Il pannello della chat a destra dei pacchetti. Si apre anche con Cmd+J.", "The chat panel to the right of the packets. It also opens with Cmd+J."), CAPTION, DIM));
    folded_ = new QCheckBox(WT("Ripiega il ragionamento del modello", "Collapse the model's reasoning"));
    folded_->setFont(plex(LABEL));
    connect(folded_, &QCheckBox::toggled, [this](bool on) { if (!applying_) { draft_.folded = on; apply_->setEnabled(!(draft_ == saved_)); } });
    cv->addWidget(folded_);
    cv->addWidget(WoaItems::label(WT("Il ragionamento del modello resta chiuso sotto «Ragionamento»; un clic lo apre.", "The model's reasoning stays closed under «Reasoning»; a click opens it."), CAPTION, DIM));
    auto *langRow = new QHBoxLayout;
    langRow->setSpacing(8);
    langRow->addWidget(WoaItems::label(WT("Lingua", "Language"), LABEL, INK));
    language_ = new QComboBox;
    language_->setFont(plex(LABEL));
    language_->addItem(WT("Come Wireshark", "Same as Wireshark"), "");
    language_->addItem("Italiano", "it");
    language_->addItem("English", "en");
    connect(language_, &QComboBox::currentIndexChanged, [this](int) { if (!applying_) { draft_.language = language_->currentData().toString(); apply_->setEnabled(!(draft_ == saved_)); } });
    langRow->addWidget(language_);
    langRow->addStretch(1);
    cv->addLayout(langRow);
    cv->addWidget(WoaItems::label(WT("La lingua del pannello e dei messaggi. I testi già disegnati cambiano al prossimo avvio di Wireshark; l'agente risponde comunque nella lingua in cui gli scrivi.", "The language of the panel and of the messages. Texts already drawn change at the next start of Wireshark; the agent always answers in the language you write in."), CAPTION, DIM));
    pageLayout_->addWidget(section("controls", WT("Controlli dell'assistente", "Assistant controls"), "mostra assistente pannello ragionamento pensiero lingua show assistant panel reasoning thinking language", true, controls));

    // Autorizzazioni.
    auto *perms = new QWidget;
    auto *pv = new QVBoxLayout(perms);
    pv->setContentsMargins(22, 0, 0, 4);
    pv->setSpacing(8);
    permCards_ = new QWidget;
    auto *ph = new QHBoxLayout(permCards_);
    ph->setContentsMargins(0, 0, 0, 0);
    ph->setSpacing(8);
    pv->addWidget(permCards_);
    pv->addWidget(WoaItems::label(WT("Queste impostazioni riguardano gli strumenti di Wire Orchestrator Agent (filtri, catture, file, segni). Gli strumenti propri di un agente installato (comandi, modifiche ai file) chiedono conferma a meno di «Consenti tutto»; la scelta si cambia anche dal compositore della chat.", "These settings are about Wire Orchestrator Agent's own tools (filters, captures, files, marks). An installed agent's own tools (commands, file edits) ask for confirmation unless «Allow all» is chosen; the choice can also be changed from the chat composer."), LABEL, DIM));
    pageLayout_->addWidget(section("perms", WT("Autorizzazioni", "Permissions"), "chiedi consenti modifiche tutto permessi ask allow changes all permissions", true, perms));

    // Sempre consentito.
    alwaysBox_ = new QWidget;
    auto *av = new QVBoxLayout(alwaysBox_);
    av->setContentsMargins(22, 0, 0, 4);
    av->setSpacing(6);
    pageLayout_->addWidget(section("always", WT("Sempre consentito", "Always allowed"), "consenti sempre strumenti always allow tools", false, alwaysBox_, &alwaysCount_));

    // Agenti.
    agentsBox_ = new QWidget;
    auto *agv = new QVBoxLayout(agentsBox_);
    agv->setContentsMargins(22, 0, 0, 4);
    agv->setSpacing(8);
    pageLayout_->addWidget(section("agents", WT("Agenti", "Agents"), "agente servizio chiave modello anthropic openai lm studio ollama claude codex opencode gemini portachiavi agent service key model keychain", true, agentsBox_, &agentsCount_));

    // Wireshark.
    auto *ws = new QWidget;
    auto *wv = new QVBoxLayout(ws);
    wv->setContentsMargins(22, 0, 0, 4);
    wv->setSpacing(6);
    tsharkNote_ = WoaItems::label("", LABEL, SUCCESS);
    wv->addWidget(tsharkNote_);
    wv->addWidget(WoaItems::label(WT("Percorso di tshark (vuoto: cerca da solo)", "Path of tshark (empty: looks for it)"), LABEL, INK, 400, false));
    tsharkPath_ = new QLineEdit;
    tsharkPath_->setFont(plex(LABEL));
    tsharkPath_->setPlaceholderText(WT("per esempio /Applications/Wireshark.app/Contents/MacOS/tshark", "for example /Applications/Wireshark.app/Contents/MacOS/tshark"));
    connect(tsharkPath_, &QLineEdit::textEdited, [this](const QString &t) { if (!applying_) { draft_.tsharkPath = t; apply_->setEnabled(!(draft_ == saved_)); } });
    wv->addWidget(tsharkPath_);
    wv->addWidget(WoaItems::label(WT("L'agente legge le catture con il motore di Wireshark (tshark, dumpcap, editcap), lo stesso dell'applicazione in cui lavora.", "The agent reads captures with Wireshark's engine (tshark, dumpcap, editcap), the same as the application it works in."), CAPTION, DIM));
    pageLayout_->addWidget(section("wireshark", "Wireshark", "tshark wireshark percorso dumpcap editcap path", false, ws));

    // Avanzate.
    auto *adv = new QWidget;
    auto *dv = new QVBoxLayout(adv);
    dv->setContentsMargins(22, 0, 0, 4);
    dv->setSpacing(6);
    auto *row = new QWidget;
    auto *rh = new QHBoxLayout(row);
    rh->setContentsMargins(0, 0, 0, 0);
    rh->setSpacing(8);
    rh->addWidget(WoaItems::label(WT("Passi per turno", "Steps per turn"), LABEL, INK, 400, false));
    turnLimit_ = new QSpinBox;
    turnLimit_->setRange(0, 200);
    turnLimit_->setFont(plex(LABEL));
    turnLimit_->setToolTip(WT("Ogni passo è una risposta del modello. 0 = predefinito.", "Each step is one answer from the model. 0 = default."));
    connect(turnLimit_, &QSpinBox::valueChanged, [this](int v) { if (!applying_) { draft_.turnLimit = v; apply_->setEnabled(!(draft_ == saved_)); } });
    rh->addWidget(turnLimit_);
    rh->addStretch();
    dv->addWidget(row);
    dv->addWidget(WoaItems::label(WT("Istruzioni in più per l'orchestratore", "Extra instructions for the orchestrator"), LABEL, INK, 400, false));
    instructions_ = new QTextEdit;
    instructions_->setFont(plex(LABEL));
    instructions_->setPlaceholderText(WT("Per esempio: rispondi sempre con una tabella degli host.", "For example: always answer with a table of the hosts."));
    instructions_->setFixedHeight(72);
    connect(instructions_, &QTextEdit::textChanged, [this] { if (!applying_) { draft_.instructions = instructions_->toPlainText(); apply_->setEnabled(!(draft_ == saved_)); } });
    dv->addWidget(instructions_);
    dv->addWidget(WoaItems::label(WT("Valgono dalla prossima conversazione.", "They apply from the next conversation."), SMALL, FAINT, 400, false));
    auto *log = btn(WT("Mostra il registro dell'agente", "Show the agent's log"));
    connect(log, &QPushButton::clicked, [this] { send_(QJsonObject{{"cmd", "reveal_log"}}); });
    dv->addWidget(log, 0, Qt::AlignLeft);
    pageLayout_->addWidget(section("advanced", WT("Avanzate", "Advanced"), "passi per turno istruzioni registro steps per turn instructions log", false, adv));
    pageLayout_->addStretch();
}

void WoaPrefs::rebuildPermCards()
{
    QLayout *l = permCards_->layout();
    clearLayout(l);
    const QJsonArray all = state_.value("perms_all").toArray();
    for (const QJsonValue &pv : all) {
        QJsonObject p = pv.toObject();
        QString id = p.value("id").toString();
        bool on = draft_.perms == id;
        auto *card = new QFrame;
        card->setObjectName(on ? "woaRadioCardOn" : "woaRadioCard");
        card->setCursor(Qt::PointingHandCursor);
        card->setMinimumHeight(74);
        auto *cv = new QVBoxLayout(card);
        cv->setContentsMargins(12, 10, 12, 10);
        cv->setSpacing(4);
        auto *head = new QWidget;
        auto *hh = new QHBoxLayout(head);
        hh->setContentsMargins(0, 0, 0, 0);
        hh->setSpacing(6);
        auto *title = WoaItems::label(p.value("title").toString(), LABEL, INK, 600, false);
        title->setTextInteractionFlags(Qt::NoTextInteraction);
        hh->addWidget(title);
        if (id == "all") {
            hh->addWidget(new WoaGlyph("warning", 14, QColor(WARNING)));
        }
        hh->addStretch();
        cv->addWidget(head);
        auto *note = WoaItems::label(p.value("note").toString(), CAPTION, DIM);
        note->setTextInteractionFlags(Qt::NoTextInteraction);
        cv->addWidget(note);
        card->installEventFilter(this);
        card->setProperty("woaPerm", id);
        l->addWidget(card);
    }
}

void WoaPrefs::rebuildAlways()
{
    QLayout *l = alwaysBox_->layout();
    clearLayout(l);
    alwaysCount_->setVisible(!draft_.always.isEmpty());
    alwaysCount_->setText(QString::number(draft_.always.size()));
    if (draft_.always.isEmpty()) {
        l->addWidget(WoaItems::label(WT("Nessuna azione è ancora sempre consentita. Le risposte «Consenti sempre» date nella chat sono elencate qui.", "No action is always allowed yet. The «Always allow» answers given in the chat are listed here."), LABEL, DIM));
        return;
    }
    for (const QString &name : draft_.always) {
        auto *row = new QWidget;
        auto *rh = new QHBoxLayout(row);
        rh->setContentsMargins(0, 0, 0, 0);
        rh->setSpacing(8);
        auto *n = WoaItems::label(name, LABEL, INK, 400, false);
        n->setFont(plexMono(LABEL));
        rh->addWidget(n, 1);
        auto *rm = btn(WT("Rimuovi", "Remove"));
        connect(rm, &QPushButton::clicked, [this, name] {
            draft_.always.removeAll(name);
            apply_->setEnabled(!(draft_ == saved_));
            rebuildAlways();
        });
        rh->addWidget(rm);
        l->addWidget(row);
    }
}

void WoaPrefs::rebuildAgents(const QJsonObject &state)
{
    QLayout *l = agentsBox_->layout();
    // The persistent form is reparented away before the rest is dropped.
    if (form_) {
        form_->hide();
        form_->setParent(this);
    }
    clearLayout(l);
    const QJsonObject prefs = state.value("prefs").toObject();
    const QJsonArray apis = prefs.value("api_agents").toArray();
    const QJsonArray installed = state.value("installed").toArray();
    const QJsonArray missing = state.value("missing").toArray();
    const QJsonObject form = prefs.value("form").toObject();
    const QString current = state.value("agent").toObject().value("id").toString();
    const QString keyPlace = prefs.value("key_place").toString();
    int total = apis.size() + installed.size();
    agentsCount_->setVisible(total > 0);
    agentsCount_->setText(QString::number(total));
    if (total == 0 && form.value("found").toArray().isEmpty()) {
        l->addWidget(WoaItems::label(WT("Nessun agente ancora: aggiungi un servizio con la tua chiave, un modello su questo computer, o installa un agente e premi «Aggiorna».", "No agent yet: add a service with your own key, a model on this computer, or install an agent and press «Refresh»."), LABEL, DIM));
    }
    for (const QJsonValue &av : apis) {
        QJsonObject a = av.toObject();
        QString id = a.value("id").toString();
        bool isCurrent = current == "api:" + id;
        auto *card = new QFrame;
        card->setObjectName("woaAgentCard");
        auto *cv = new QVBoxLayout(card);
        cv->setContentsMargins(12, 10, 12, 10);
        cv->setSpacing(6);
        auto *head = new QWidget;
        auto *hh = new QHBoxLayout(head);
        hh->setContentsMargins(0, 0, 0, 0);
        hh->setSpacing(8);
        hh->addWidget(WoaItems::label(a.value("name").toString(), 13.5, INK, 600, false));
        QString ks = a.value("key_state").toString();
        hh->addWidget(badge(ks, ks.startsWith(WT("manca", "the key is missing")) ? "warning" : ks.startsWith(WT("chiave", "key in")) ? "success" : "neutral"));
        hh->addStretch();
        cv->addWidget(head);
        QString protocol = a.value("protocol").toString() == "anthropic" ? "Anthropic" : WT("compatibile OpenAI", "OpenAI compatible");
        QString model = a.value("model").toString();
        cv->addWidget(WoaItems::label(QString(WT("Dentro Wire Orchestrator Agent · %1 · %2 · modello %3", "Inside Wire Orchestrator Agent · %1 · %2 · model %3")).arg(protocol, a.value("url").toString(), model.isEmpty() ? WT("da scegliere", "to be chosen") : model), CAPTION, DIM));
        auto *row = new QWidget;
        auto *rh = new QHBoxLayout(row);
        rh->setContentsMargins(0, 0, 0, 0);
        rh->setSpacing(6);
        auto *def = btn(WT("Predefinito", "Default"), isCurrent ? "woaSelected" : nullptr);
        def->setToolTip(isCurrent ? WT("È l'agente che lavora nella chat", "It is the agent that works in the chat") : WT("Fa lavorare questo agente nella chat", "Makes this agent work in the chat"));
        connect(def, &QPushButton::clicked, [this, id] { send_(QJsonObject{{"cmd", "agent_use"}, {"id", "api:" + id}}); });
        rh->addWidget(def);
        auto *test = btn(WT("Prova", "Check"));
        test->setToolTip(WT("Chiede al servizio i modelli che ha", "Asks the service which models it has"));
        connect(test, &QPushButton::clicked, [this, id] { send_(QJsonObject{{"cmd", "agent_check"}, {"id", id}}); });
        rh->addWidget(test);
        auto *rm = btn(WT("Rimuovi", "Remove"));
        connect(rm, &QPushButton::clicked, [this, id] { send_(QJsonObject{{"cmd", "agent_remove"}, {"id", id}}); });
        rh->addWidget(rm);
        rh->addStretch();
        cv->addWidget(row);
        // Model.
        const QJsonArray models = form.value("models_for").toString() == id ? form.value("models").toArray() : QJsonArray();
        auto *mrow = new QWidget;
        auto *mh = new QHBoxLayout(mrow);
        mh->setContentsMargins(0, 0, 0, 0);
        mh->setSpacing(8);
        mh->addWidget(WoaItems::label(WT("Modello", "Model"), LABEL, INK, 400, false));
        auto *combo = new QComboBox;
        combo->setFont(plex(LABEL));
        combo->setMinimumWidth(300);
        combo->setCursor(Qt::PointingHandCursor);
        if (models.isEmpty()) {
            combo->addItem(model.isEmpty() ? WT("Scegli il modello", "Choose the model") : model, model);
            combo->setToolTip(WT("«Prova» elenca i modelli del servizio", "«Check» lists the service's models"));
        } else {
            int sel = -1;
            for (const QJsonValue &m : models) {
                QJsonObject o = m.toObject();
                QString name = o.value("name").toString().isEmpty() ? o.value("value").toString() : o.value("name").toString();
                combo->addItem(name, o.value("value").toString());
                if (o.value("value").toString() == model) sel = combo->count() - 1;
            }
            combo->setCurrentIndex(qMax(0, sel));
        }
        connect(combo, &QComboBox::activated, [this, id, combo](int i) {
            QString v = combo->itemData(i).toString();
            if (!v.isEmpty()) send_(QJsonObject{{"cmd", "agent_model"}, {"id", id}, {"model", v}});
        });
        mh->addWidget(combo);
        mh->addStretch();
        cv->addWidget(mrow);
        // Address: the server moved, or listens on another port.
        if (urlFor_ == id) {
            auto *urow = new QWidget;
            auto *uh = new QHBoxLayout(urow);
            uh->setContentsMargins(0, 0, 0, 0);
            uh->setSpacing(6);
            auto *url = new QLineEdit(a.value("url").toString());
            url->setPlaceholderText("http://192.168.1.20:8000/v1");
            url->setFont(plex(LABEL));
            url->setFixedWidth(320);
            uh->addWidget(url);
            auto *save = btn(WT("Salva e prova", "Save and check"), "woaPrimary");
            auto apply = [this, id, url] {
                if (!url->text().trimmed().isEmpty()) {
                    send_(QJsonObject{{"cmd", "agent_url"}, {"id", id}, {"url", url->text()}});
                }
                urlFor_.clear();
                agentsKey_.clear();
            };
            connect(save, &QPushButton::clicked, apply);
            connect(url, &QLineEdit::returnPressed, apply);
            uh->addWidget(save);
            auto *cancel = btn(WT("Annulla", "Cancel"));
            connect(cancel, &QPushButton::clicked, [this] { urlFor_.clear(); agentsKey_.clear(); });
            uh->addWidget(cancel);
            uh->addStretch();
            cv->addWidget(urow);
            QTimer::singleShot(0, url, [url] { url->setFocus(); });
        } else {
            auto *change = btn(WT("Cambia l'indirizzo", "Change the address"), "woaSmall");
            connect(change, &QPushButton::clicked, [this, id] { urlFor_ = id; agentsKey_.clear(); });
            cv->addWidget(change, 0, Qt::AlignLeft);
        }
        // Key.
        if (a.value("needs_key").toBool()) {
            if (keyFor_ == id) {
                auto *krow = new QWidget;
                auto *kh = new QHBoxLayout(krow);
                kh->setContentsMargins(0, 0, 0, 0);
                kh->setSpacing(6);
                auto *key = new QLineEdit;
                key->setEchoMode(QLineEdit::Password);
                key->setPlaceholderText(WT("Chiave", "Key"));
                key->setFont(plex(LABEL));
                key->setFixedWidth(240);
                kh->addWidget(key);
                auto *save = btn(WT("Salva nel ", "Save in the ") + keyPlace, "woaPrimary");
                connect(save, &QPushButton::clicked, [this, id, key] {
                    if (!key->text().trimmed().isEmpty()) {
                        send_(QJsonObject{{"cmd", "agent_key"}, {"id", id}, {"key", key->text()}});
                    }
                    keyFor_.clear();
                    agentsKey_.clear();
                });
                kh->addWidget(save);
                auto *cancel = btn(WT("Annulla", "Cancel"));
                connect(cancel, &QPushButton::clicked, [this] { keyFor_.clear(); agentsKey_.clear(); });
                kh->addWidget(cancel);
                kh->addStretch();
                cv->addWidget(krow);
                QTimer::singleShot(0, key, [key] { key->setFocus(); });
            } else {
                auto *change = btn(ks.startsWith("manca") ? WT("Aggiungi la chiave", "Add the key") : WT("Cambia la chiave", "Change the key"), "woaSmall");
                connect(change, &QPushButton::clicked, [this, id] { keyFor_ = id; agentsKey_.clear(); });
                cv->addWidget(change, 0, Qt::AlignLeft);
            }
        }
        l->addWidget(card);
    }
    for (const QJsonValue &iv : installed) {
        QJsonObject k = iv.toObject();
        QString id = k.value("id").toString();
        bool isCurrent = current == "acp:" + id;
        auto *card = new QFrame;
        card->setObjectName("woaAgentCard");
        auto *cv = new QVBoxLayout(card);
        cv->setContentsMargins(12, 10, 12, 10);
        cv->setSpacing(6);
        cv->addWidget(WoaItems::label(k.value("title").toString(), 13.5, INK, 600, false));
        cv->addWidget(WoaItems::label(QString(WT("Installato su questo computer · accede con il tuo account (%1) · gli strumenti dell'agente arrivano come server MCP «wire»", "Installed on this computer · signs in with your account (%1) · the agent's tools arrive as the MCP server «wire»")).arg(k.value("login").toString()), CAPTION, DIM));
        auto *def = btn(WT("Predefinito", "Default"), isCurrent ? "woaSelected" : nullptr);
        connect(def, &QPushButton::clicked, [this, id] { send_(QJsonObject{{"cmd", "agent_use"}, {"id", "acp:" + id}}); });
        cv->addWidget(def, 0, Qt::AlignLeft);
        l->addWidget(card);
    }
    if (!missing.isEmpty()) {
        QStringList names;
        for (const QJsonValue &m : missing) names << m.toObject().value("title").toString();
        auto *row = new QWidget;
        auto *rh = new QHBoxLayout(row);
        rh->setContentsMargins(0, 0, 0, 0);
        rh->setSpacing(8);
        rh->addWidget(WoaItems::label(WT("Non installati: ", "Not installed: ") + names.join(", ") + ".", CAPTION, FAINT));
        auto *refresh = btn(WT("Aggiorna", "Refresh"), "woaSmall");
        refresh->setToolTip(WT("Cerca di nuovo gli agenti installati e i server di modelli accesi su questo computer", "Look again for the installed agents and the model servers running on this computer"));
        connect(refresh, &QPushButton::clicked, [this] { send_(QJsonObject{{"cmd", "refresh_agents"}}); });
        rh->addWidget(refresh);
        rh->addStretch();
        l->addWidget(row);
    }
    for (const QJsonValue &fv : form.value("found").toArray()) {
        QJsonObject f = fv.toObject();
        int preset = f.value("preset").toInt();
        auto *row = new QWidget;
        auto *rh = new QHBoxLayout(row);
        rh->setContentsMargins(0, 0, 0, 0);
        rh->setSpacing(8);
        int count = f.value("models").toInt();
        auto *foundLabel = WoaItems::label(QString(WT("Trovato su questo computer: %1 (%2)", "Found on this computer: %1 (%2)")).arg(f.value("name").toString(), count == 1 ? QString("1 modello") : QString("%1 modelli").arg(count)), LABEL, SUCCESS);
        foundLabel->setWordWrap(false);  // one line: the row has room, and a wrapped label squeezes into three
        rh->addWidget(foundLabel);
        auto *add = btn(WT("Aggiungi", "Add"));
        connect(add, &QPushButton::clicked, [this, preset] { send_(QJsonObject{{"cmd", "agent_add_found"}, {"preset", preset}}); });
        rh->addWidget(add);
        rh->addStretch();
        l->addWidget(row);
    }
    note_ = WoaItems::label("", LABEL, DIM);
    l->addWidget(note_);
    bool formOpen = form.value("open").toBool();
    if (!formOpen) {
        auto *add = btn(WT("Aggiungi agente…", "Add agent…"));
        connect(add, &QPushButton::clicked, [this] { send_(QJsonObject{{"cmd", "settings"}, {"on", true}, {"add", true}}); });
        l->addWidget(add);
    } else {
        if (!form_) {
            // The add form, built once.
            form_ = new QFrame(this);
            form_->setObjectName("woaAgentCard");
            auto *fv = new QVBoxLayout(form_);
            fv->setContentsMargins(12, 10, 12, 10);
            fv->setSpacing(8);
            fv->addWidget(WoaItems::label(WT("Aggiungi agente", "Add agent"), 13.5, INK, 600, false));
            fv->addWidget(WoaItems::label(QString(WT("L'orchestratore lavora dentro Wire Orchestrator Agent e parla direttamente con il servizio del modello. La chiave resta nel %1, mai nelle preferenze.", "The orchestrator works inside Wire Orchestrator Agent and talks directly to the model's service. The key stays in the %1, never in the preferences.")).arg(keyPlace), CAPTION, DIM));
            auto grid = [&](const QString &labelText, QWidget *field) {
                auto *r = new QWidget;
                auto *rh = new QHBoxLayout(r);
                rh->setContentsMargins(0, 0, 0, 0);
                rh->setSpacing(10);
                auto *lab = WoaItems::label(labelText, LABEL, INK, 400, false);
                lab->setFixedWidth(84);
                rh->addWidget(lab);
                rh->addWidget(field, 1);
                fv->addWidget(r);
            };
            formPreset_ = new QComboBox;
            formPreset_->setFont(plex(LABEL));
            for (const QJsonValue &p : prefs.value("presets").toArray()) {
                formPreset_->addItem(p.toObject().value("name").toString());
            }
            connect(formPreset_, &QComboBox::activated, [this](int i) { if (!applying_) send_(QJsonObject{{"cmd", "form_preset"}, {"index", i}}); });
            grid(WT("Servizio", "Service"), formPreset_);
            formName_ = new QLineEdit;
            formName_->setFont(plex(LABEL));
            connect(formName_, &QLineEdit::textEdited, [this](const QString &t) { send_(QJsonObject{{"cmd", "form_set"}, {"name", t}}); });
            grid(WT("Nome", "Name"), formName_);
            formUrl_ = new QLineEdit;
            formUrl_->setFont(plex(LABEL));
            formUrl_->setPlaceholderText(WT("es. http://localhost:8080/v1 oppure 192.168.1.20:8000", "e.g. http://localhost:8080/v1 or 192.168.1.20:8000"));
            formUrl_->setToolTip(WT("L'indirizzo base del servizio. Per un server tuo (llama.cpp, vLLM, LM Studio, Ollama…) basta host e porta: «Prova» aggiunge /v1 se serve.", "The service's base address. For a server of your own (llama.cpp, vLLM, LM Studio, Ollama…) host and port are enough: «Check» adds /v1 if needed."));
            connect(formUrl_, &QLineEdit::textEdited, [this](const QString &t) { send_(QJsonObject{{"cmd", "form_set"}, {"url", t}}); });
            grid(WT("Indirizzo", "Address"), formUrl_);
            formProtocol_ = new QComboBox;
            formProtocol_->setFont(plex(LABEL));
            formProtocol_->addItem("Anthropic (Messages)", "anthropic");
            formProtocol_->addItem(WT("Compatibile OpenAI (chat)", "OpenAI compatible (chat)"), "openai");
            connect(formProtocol_, &QComboBox::activated, [this](int i) { if (!applying_) send_(QJsonObject{{"cmd", "form_set"}, {"protocol", formProtocol_->itemData(i).toString()}}); });
            grid(WT("Protocollo", "Protocol"), formProtocol_);
            auto *keyRow = new QWidget;
            auto *kh = new QHBoxLayout(keyRow);
            kh->setContentsMargins(0, 0, 0, 0);
            kh->setSpacing(8);
            formKey_ = new QLineEdit;
            formKey_->setEchoMode(QLineEdit::Password);
            formKey_->setFont(plex(LABEL));
            formKey_->setPlaceholderText(WT("Incolla la chiave del servizio", "Paste the service's key"));
            connect(formKey_, &QLineEdit::textEdited, [this](const QString &t) { send_(QJsonObject{{"cmd", "form_set"}, {"key", t}}); });
            kh->addWidget(formKey_, 1);
            formNeedsKey_ = new QCheckBox(WT("Serve una chiave", "A key is needed"));
            formNeedsKey_->setFont(plex(LABEL));
            connect(formNeedsKey_, &QCheckBox::toggled, [this](bool on) { if (!applying_) { send_(QJsonObject{{"cmd", "form_set"}, {"needs_key", on}}); formKey_->setEnabled(on); } });
            kh->addWidget(formNeedsKey_);
            grid(WT("Chiave", "Key"), keyRow);
            auto *modelRow = new QWidget;
            auto *mh = new QHBoxLayout(modelRow);
            mh->setContentsMargins(0, 0, 0, 0);
            mh->setSpacing(8);
            formModel_ = new QLineEdit;
            formModel_->setFont(plex(LABEL));
            formModel_->setPlaceholderText(WT("«Prova» elenca i modelli", "«Check» lists the models"));
            connect(formModel_, &QLineEdit::textEdited, [this](const QString &t) { send_(QJsonObject{{"cmd", "form_set"}, {"model", t}}); });
            mh->addWidget(formModel_, 1);
            formModels_ = new QComboBox;
            formModels_->setFont(plex(LABEL));
            formModels_->setFixedWidth(160);
            formModels_->hide();
            connect(formModels_, &QComboBox::activated, [this](int i) {
                if (applying_) return;
                QString v = formModels_->itemData(i).toString();
                if (!v.isEmpty()) {
                    formModel_->setText(v);
                    send_(QJsonObject{{"cmd", "form_set"}, {"model", v}});
                }
            });
            mh->addWidget(formModels_);
            grid(WT("Modello", "Model"), modelRow);
            formNote_ = WoaItems::label("", LABEL, DIM);
            fv->addWidget(formNote_);
            auto *buttons = new QWidget;
            auto *bh = new QHBoxLayout(buttons);
            bh->setContentsMargins(0, 0, 0, 0);
            bh->setSpacing(6);
            auto *test = btn(WT("Prova", "Check"));
            test->setToolTip(WT("Prova il servizio e ne elenca i modelli", "Checks the service and lists its models"));
            connect(test, &QPushButton::clicked, [this] { send_(QJsonObject{{"cmd", "form_check"}}); });
            auto *add = btn(WT("Aggiungi", "Add"), "woaPrimary");
            connect(add, &QPushButton::clicked, [this] { send_(QJsonObject{{"cmd", "form_add"}}); });
            auto *cancel = btn(WT("Annulla", "Cancel"));
            connect(cancel, &QPushButton::clicked, [this] { send_(QJsonObject{{"cmd", "form_set"}, {"open", false}}); });
            bh->addWidget(test);
            bh->addWidget(add);
            bh->addWidget(cancel);
            bh->addStretch();
            fv->addWidget(buttons);
        }
        l->addWidget(form_);
        form_->show();
    }
}

void WoaPrefs::applyForm(const QJsonObject &form, const QJsonObject &prefs)
{
    Q_UNUSED(prefs);
    QJsonValue note = form.value("note");
    if (note_) {
        if (note.isObject()) {
            QJsonObject n = note.toObject();
            note_->setText(n.value("text").toString());
            note_->setStyleSheet("color:" + QString(n.value("ok").toBool() ? SUCCESS : ERROR_) + "; background: transparent;");
            note_->setVisible(!form.value("open").toBool());
        } else {
            note_->hide();
        }
    }
    if (!form_ || !form.value("open").toBool()) {
        return;
    }
    applying_ = true;
    auto setText = [](QLineEdit *e, const QString &t) {
        if (!e->hasFocus() && e->text() != t) e->setText(t);
    };
    int preset = form.value("preset").toInt(-1);
    if (preset >= 0 && preset < formPreset_->count() && formPreset_->currentIndex() != preset) {
        formPreset_->setCurrentIndex(preset);
    }
    setText(formName_, form.value("name").toString());
    setText(formUrl_, form.value("url").toString());
    setText(formModel_, form.value("model").toString());
    QString protocol = form.value("protocol").toString() == "anthropic" ? "anthropic" : "openai";
    for (int i = 0; i < formProtocol_->count(); ++i) {
        if (formProtocol_->itemData(i).toString() == protocol) formProtocol_->setCurrentIndex(i);
    }
    bool needs = form.value("needs_key").toBool();
    formNeedsKey_->setChecked(needs);
    formKey_->setEnabled(needs);
    const QJsonArray models = form.value("models_for").isNull() ? form.value("models").toArray() : QJsonArray();
    if (models.isEmpty()) {
        formModels_->hide();
    } else {
        QString key;
        for (const QJsonValue &m : models) key += m.toObject().value("value").toString() + "|";
        if (formModels_->property("woaKey").toString() != key) {
            formModels_->clear();
            formModels_->addItem(WT("Scegli", "Choose"), "");
            for (const QJsonValue &m : models) {
                QJsonObject o = m.toObject();
                QString name = o.value("name").toString().isEmpty() ? o.value("value").toString() : o.value("name").toString();
                formModels_->addItem(name, o.value("value").toString());
            }
            formModels_->setProperty("woaKey", key);
        }
        formModels_->show();
    }
    if (note.isObject()) {
        QJsonObject n = note.toObject();
        formNote_->setText(n.value("text").toString());
        formNote_->setStyleSheet("color:" + QString(n.value("ok").toBool() ? SUCCESS : ERROR_) + "; background: transparent;");
        formNote_->show();
    } else {
        formNote_->hide();
    }
    applying_ = false;
}

WoaPrefs::Draft WoaPrefs::fromState(const QJsonObject &state) const
{
    Draft d;
    const QJsonObject prefs = state.value("prefs").toObject();
    d.show = state.value("open").toBool();
    d.folded = prefs.value("thinking_folded").toBool();
    d.perms = state.value("perms").toString();
    for (const QJsonValue &a : prefs.value("always").toArray()) d.always << a.toString();
    d.instructions = prefs.value("instructions").toString();
    d.turnLimit = prefs.value("turn_limit").toInt();
    d.tsharkPath = prefs.value("tshark_path").toString();
    d.language = prefs.value("language").toString();
    return d;
}

void WoaPrefs::apply(const QJsonObject &state)
{
    state_ = state;
    const QJsonObject prefs = state.value("prefs").toObject();
    if (!filled_) {
        filled_ = true;
        saved_ = fromState(state);
        draft_ = saved_;
        applying_ = true;
        show_->setChecked(draft_.show);
        folded_->setChecked(draft_.folded);
        language_->setCurrentIndex(qMax(0, language_->findData(draft_.language)));
        turnLimit_->setValue(draft_.turnLimit);
        instructions_->setPlainText(draft_.instructions);
        tsharkPath_->setText(draft_.tsharkPath);
        applying_ = false;
        rebuildPermCards();
        rebuildAlways();
        apply_->setEnabled(false);
    } else {
        // «Consenti sempre» answered in the chat meanwhile shows up here too.
        Draft now = fromState(state);
        if (now.always != saved_.always) {
            draft_.always = now.always;
            saved_.always = now.always;
            rebuildAlways();
        }
    }
    const QJsonObject tsh = prefs.value("tshark").toObject();
    if (tsh.value("ok").toBool()) {
        tsharkNote_->setText(WT("Trovato: ", "Found: ") + tsh.value("version").toString() + " — " + tsh.value("path").toString());
        tsharkNote_->setStyleSheet("color:" + QString(SUCCESS) + "; background: transparent;");
    } else {
        tsharkNote_->setText(tsh.value("error").toString());
        tsharkNote_->setStyleSheet("color:" + QString(ERROR_) + "; background: transparent;");
    }
    // Agents: rebuilt when what they show changes.
    const QJsonObject form = prefs.value("form").toObject();
    QString key = QString::number(prefs.value("api_agents").toArray().size()) + "|" + state.value("agent").toObject().value("id").toString() + "|" + QString::number(state.value("installed").toArray().size()) + "|" + QString::number(state.value("missing").toArray().size()) + "|" + QString::number(form.value("found").toArray().size()) + "|" + form.value("models_for").toString() + QString::number(form.value("models").toArray().size()) + "|" + (form.value("open").toBool() ? "f" : "-") + "|" + keyFor_ + "|" + urlFor_;
    for (const QJsonValue &av : prefs.value("api_agents").toArray()) key += "|" + av.toObject().value("url").toString();
    for (const QJsonValue &a : prefs.value("api_agents").toArray()) {
        QJsonObject o = a.toObject();
        key += o.value("id").toString() + o.value("name").toString() + o.value("model").toString() + o.value("key_state").toString() + ";";
    }
    if (key != agentsKey_) {
        agentsKey_ = key;
        rebuildAgents(state);
    }
    applyForm(form, prefs);
}

bool WoaPrefs::eventFilter(QObject *o, QEvent *e)
{
    if (e->type() == QEvent::MouseButtonPress) {
        auto *w = qobject_cast<QWidget *>(o);
        if (w && w->property("woaPerm").isValid()) {
            draft_.perms = w->property("woaPerm").toString();
            apply_->setEnabled(!(draft_ == saved_));
            rebuildPermCards();
            return true;
        }
    }
    return QDialog::eventFilter(o, e);
}

void WoaPrefs::filterSections()
{
    for (const auto &s : sections_) {
        bool show = query_.isEmpty();
        if (!show) {
            show = true;
            for (const QString &word : query_.split(' ', Qt::SkipEmptyParts)) {
                if (!s.second.contains(word)) {
                    show = false;
                }
            }
        }
        s.first->setVisible(show);
    }
}

void WoaPrefs::commit(bool close)
{
    QJsonArray always;
    for (const QString &a : draft_.always) always.append(a);
    send_(QJsonObject{{"cmd", "prefs_apply"}, {"show", draft_.show}, {"folded", draft_.folded}, {"perms", draft_.perms}, {"always", always}, {"instructions", draft_.instructions}, {"turn_limit", draft_.turnLimit}, {"tshark_path", draft_.tsharkPath}, {"language", draft_.language}});
    saved_ = draft_;
    apply_->setEnabled(false);
    if (close) {
        closeAsked();
    }
}

void WoaPrefs::closeAsked()
{
    send_(QJsonObject{{"cmd", "settings"}, {"on", false}});
    hide();
}

void WoaPrefs::closeEvent(QCloseEvent *e)
{
    send_(QJsonObject{{"cmd", "settings"}, {"on", false}});
    e->accept();
}

void WoaPrefs::keyPressEvent(QKeyEvent *e)
{
    if (e->key() == Qt::Key_Escape) {
        closeAsked();
        return;
    }
    QDialog::keyPressEvent(e);
}
