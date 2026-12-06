// SPDX-License-Identifier: GPL-2.0-or-later
#include "woa_items.h"
#include "woa_style.h"

#include <QApplication>
#include <QClipboard>
#include <QFrame>
#include <QHBoxLayout>
#include <QJsonArray>
#include <QMouseEvent>
#include <QPainter>
#include <QPainterPath>
#include <QPlainTextEdit>
#include <QPushButton>
#include <QToolButton>
#include <QVBoxLayout>
#include <QtMath>

using namespace Woa;

// ---- status mark ----

WoaStatusDot::WoaStatusDot(const QString &state, QWidget *parent) : QWidget(parent)
{
    setFixedSize(15, 15);
    setState(state);
}

void WoaStatusDot::setState(const QString &state)
{
    state_ = state;
    if (state == "running" && !timer_) {
        timer_ = startTimer(40);
    } else if (state != "running" && timer_) {
        killTimer(timer_);
        timer_ = 0;
    }
    update();
}

void WoaStatusDot::timerEvent(QTimerEvent *)
{
    phase_ += 0.12;
    update();
}

void WoaStatusDot::paintEvent(QPaintEvent *)
{
    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing);
    QPointF c(7.5, 7.5);
    double radius = 5.5;
    if (state_ == "pending") {
        p.setPen(QPen(QColor(DIM), 1.0));
        p.drawEllipse(c, radius, radius);
    } else if (state_ == "running") {
        p.setPen(QPen(QColor(ACCENT), 2.0, Qt::SolidLine, Qt::RoundCap));
        QRectF r(c.x() - radius, c.y() - radius, 2 * radius, 2 * radius);
        p.drawArc(r, int(-phase_ * 180.0 / M_PI * 16), -270 * 16);
    } else if (state_ == "done") {
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(SUCCESS_FILL));
        p.drawEllipse(c, 7.5, 7.5);
        p.setPen(QPen(QColor(SUCCESS), 1.8, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        QPainterPath path;
        path.moveTo(4.2, 7.8);
        path.lineTo(6.6, 10.2);
        path.lineTo(11.0, 5.0);
        p.drawPath(path);
    } else {
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(ERROR_FILL));
        p.drawEllipse(c, 7.5, 7.5);
        p.setPen(QPen(QColor(ERROR_), 1.4, Qt::SolidLine, Qt::RoundCap));
        p.drawLine(QPointF(4.5, 4.5), QPointF(10.5, 10.5));
        p.drawLine(QPointF(4.5, 10.5), QPointF(10.5, 4.5));
    }
}

// ---- glyphs ----

WoaGlyph::WoaGlyph(const QString &name, int size, const QColor &ink, QWidget *parent) : QWidget(parent), name_(name), ink_(ink)
{
    setFixedSize(size, size);
    setCursor(Qt::PointingHandCursor);
}

void WoaGlyph::setInk(const QColor &c)
{
    ink_ = c;
    update();
}

void WoaGlyph::setName(const QString &n)
{
    name_ = n;
    update();
}

void WoaGlyph::mousePressEvent(QMouseEvent *e)
{
    if (e->button() == Qt::LeftButton) {
        Q_EMIT clicked();
    }
}

void WoaGlyph::enterEvent(QEnterEvent *)
{
    hover_ = true;
    update();
}

void WoaGlyph::leaveEvent(QEvent *)
{
    hover_ = false;
    update();
}

void WoaGlyph::paintEvent(QPaintEvent *)
{
    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing);
    QRectF r = rect();
    QPointF c = r.center();
    QColor ink = hover_ && name_ != "grip" ? QColor("#ffffff") : ink_;
    if (hover_ && name_ != "grip" && name_ != "sparkle") {
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(HOVER));
        p.drawRoundedRect(r, 6, 6);
    }
    QPen pen(ink, 1.5, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
    p.setPen(pen);
    p.setBrush(Qt::NoBrush);
    if (name_ == "close") {
        p.drawLine(c + QPointF(-4.5, -4.5), c + QPointF(4.5, 4.5));
        p.drawLine(c + QPointF(-4.5, 4.5), c + QPointF(4.5, -4.5));
    } else if (name_ == "minimize" || name_ == "restore") {
        double s = name_ == "minimize" ? 1 : -1;
        QPainterPath path;
        path.moveTo(c + QPointF(-4.5, 2.2 * s));
        path.lineTo(c + QPointF(0, -2.3 * s));
        path.lineTo(c + QPointF(4.5, 2.2 * s));
        p.drawPath(path);
    } else if (name_ == "more") {
        p.setPen(Qt::NoPen);
        p.setBrush(ink);
        for (double dx : {-5.5, 0.0, 5.5}) {
            p.drawEllipse(c + QPointF(dx, 0), 1.6, 1.6);
        }
    } else if (name_ == "newchat") {
        QRectF page(c.x() - 6.5, c.y() - 7, 10, 13);
        double fold = 3.5;
        QPainterPath path;
        path.moveTo(page.topLeft());
        path.lineTo(page.right() - fold, page.top());
        path.lineTo(page.right(), page.top() + fold);
        path.lineTo(page.bottomRight());
        path.lineTo(page.bottomLeft());
        path.closeSubpath();
        p.setPen(QPen(ink, 1.3));
        p.drawPath(path);
        QPointF b(page.right() + 0.5, page.bottom() - 0.5);
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(CARD));
        p.drawEllipse(b, 4.2, 4.2);
        p.setPen(QPen(ink, 1.2));
        p.setBrush(Qt::NoBrush);
        p.drawEllipse(b, 3.6, 3.6);
        p.drawLine(b + QPointF(-1.8, 0), b + QPointF(1.8, 0));
        p.drawLine(b + QPointF(0, -1.8), b + QPointF(0, 1.8));
    } else if (name_ == "plus") {
        p.setPen(QPen(ink, 1.4));
        p.drawLine(c + QPointF(-4.5, 0), c + QPointF(4.5, 0));
        p.drawLine(c + QPointF(0, -4.5), c + QPointF(0, 4.5));
    } else if (name_ == "grip") {
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(FAINT));
        for (double col : {-2.0, 2.0}) {
            for (double row : {-4.5, 0.0, 4.5}) {
                p.drawEllipse(c + QPointF(col, row), 1.15, 1.15);
            }
        }
    } else if (name_ == "sparkle") {
        auto star = [&](QPointF cc, double s) {
            double k = s * 0.28;
            QPolygonF poly;
            poly << cc + QPointF(0, -s) << cc + QPointF(k, -k) << cc + QPointF(s, 0) << cc + QPointF(k, k) << cc + QPointF(0, s) << cc + QPointF(-k, k) << cc + QPointF(-s, 0) << cc + QPointF(-k, -k);
            return poly;
        };
        p.setPen(Qt::NoPen);
        p.setBrush(ink);
        p.drawPolygon(star(c + QPointF(-1, 1), r.width() * 0.32));
        p.drawPolygon(star(QPointF(r.right() - 4, r.top() + 5), r.width() * 0.13));
    } else if (name_ == "chevron-right" || name_ == "chevron-down" || name_ == "chevron-up") {
        QPainterPath path;
        if (name_ == "chevron-down") {
            path.moveTo(c + QPointF(-3.5, -1.8));
            path.lineTo(c + QPointF(0, 1.8));
            path.lineTo(c + QPointF(3.5, -1.8));
        } else if (name_ == "chevron-up") {
            path.moveTo(c + QPointF(-3.5, 1.8));
            path.lineTo(c + QPointF(0, -1.8));
            path.lineTo(c + QPointF(3.5, 1.8));
        } else {
            path.moveTo(c + QPointF(-1.8, -3.5));
            path.lineTo(c + QPointF(1.8, 0));
            path.lineTo(c + QPointF(-1.8, 3.5));
        }
        p.setPen(QPen(ink, 1.2, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        p.drawPath(path);
    } else if (name_ == "shield") {
        double w = r.width() * 0.36;
        double top = r.top() + r.height() * 0.12;
        QPainterPath path;
        path.moveTo(c.x(), top);
        path.lineTo(c.x() + w, top + r.height() * 0.14);
        path.lineTo(c.x() + w, c.y() + r.height() * 0.04);
        path.lineTo(c.x(), r.bottom() - r.height() * 0.1);
        path.lineTo(c.x() - w, c.y() + r.height() * 0.04);
        path.lineTo(c.x() - w, top + r.height() * 0.14);
        path.closeSubpath();
        p.setPen(QPen(ink, 1.4));
        p.drawPath(path);
    } else if (name_ == "send" || name_ == "stop") {
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(hover_ ? "#529af5" : ACCENT));
        p.drawEllipse(c, 15, 15);
        if (name_ == "stop") {
            p.setBrush(QColor(ON_ACCENT));
            p.drawRoundedRect(QRectF(c.x() - 4.5, c.y() - 4.5, 9, 9), 1.5, 1.5);
        } else {
            p.setPen(QPen(QColor(ON_ACCENT), 1.8, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
            p.drawLine(c + QPointF(0, 6), c + QPointF(0, -6));
            QPainterPath path;
            path.moveTo(c + QPointF(-4.8, -1.2));
            path.lineTo(c + QPointF(0, -6));
            path.lineTo(c + QPointF(4.8, -1.2));
            p.drawPath(path);
        }
    } else if (name_ == "gear") {
        p.setPen(QPen(ink, 2.2));
        for (int k = 0; k < 8; ++k) {
            double a = k * M_PI * 2 / 8;
            QPointF d(qCos(a), qSin(a));
            p.drawLine(c + d * 4.5, c + d * 7.0);
        }
        p.setPen(QPen(ink, 1.6));
        p.drawEllipse(c, 4.8, 4.8);
        p.setBrush(ink);
        p.setPen(Qt::NoPen);
        p.drawEllipse(c, 1.6, 1.6);
    } else if (name_ == "search") {
        p.setPen(QPen(ink, 1.4));
        p.drawEllipse(c + QPointF(-1.5, -1.5), 4.2, 4.2);
        p.setPen(QPen(ink, 1.6, Qt::SolidLine, Qt::RoundCap));
        p.drawLine(c + QPointF(1.6, 1.6), c + QPointF(5.0, 5.0));
    } else if (name_ == "x-small") {
        p.setPen(QPen(ink, 1.2, Qt::SolidLine, Qt::RoundCap));
        p.drawLine(c + QPointF(-3, -3), c + QPointF(3, 3));
        p.drawLine(c + QPointF(-3, 3), c + QPointF(3, -3));
    } else if (name_ == "info") {
        p.setPen(QPen(QColor(DIM), 1.1));
        p.drawEllipse(c, 6.5, 6.5);
        p.setFont(plex(9.5, 600));
        p.drawText(r, Qt::AlignCenter, "i");
    } else if (name_ == "warning") {
        QPolygonF tri;
        tri << QPointF(c.x(), r.top() + 1) << QPointF(r.right() - 0.5, r.bottom() - 1) << QPointF(r.left() + 0.5, r.bottom() - 1);
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(WARNING));
        p.drawPolygon(tri);
        p.setPen(QColor(ON_ACCENT));
        p.setFont(plex(9.5, 600));
        p.drawText(r.adjusted(0, 2, 0, 0), Qt::AlignCenter, "!");
    }
}

// ---- items ----

namespace WoaItems {

QLabel *label(const QString &text, double pt, const QString &color, int weight, bool wrap)
{
    auto *l = new QLabel(text);
    l->setFont(plex(pt, weight));
    l->setStyleSheet("color:" + color + "; background: transparent;");
    l->setWordWrap(wrap);
    l->setTextInteractionFlags(Qt::TextSelectableByMouse);
    return l;
}

static QPushButton *smallButton(const QString &text)
{
    auto *b = new QPushButton(text);
    b->setObjectName("woaSmall");
    b->setFont(plex(LABEL));
    b->setCursor(Qt::PointingHandCursor);
    return b;
}

static QPushButton *button(const QString &text, bool primary = false)
{
    auto *b = new QPushButton(text);
    b->setFont(plex(LABEL, primary ? 600 : 400));
    if (primary) {
        b->setObjectName("woaPrimary");
    }
    b->setCursor(Qt::PointingHandCursor);
    b->setMinimumHeight(26);
    return b;
}

static QWidget *userBubble(const QJsonObject &it, int index, const WoaSend &, QList<QPair<int, QLabel *>> &agoLabels)
{
    auto *row = new QWidget;
    auto *h = new QHBoxLayout(row);
    h->setContentsMargins(0, 0, 0, 0);
    h->addStretch(14);
    auto *bubble = new QFrame;
    bubble->setObjectName("woaBubble");
    auto *v = new QVBoxLayout(bubble);
    v->setContentsMargins(11, 8, 11, 8);
    v->setSpacing(6);
    const QJsonArray chips = it.value("chips").toArray();
    if (!chips.isEmpty()) {
        auto *cw = new QWidget;
        auto *ch = new QHBoxLayout(cw);
        ch->setContentsMargins(0, 0, 0, 0);
        ch->setSpacing(4);
        for (const QJsonValue &c : chips) {
            auto *l = label(c.toString(), SMALL, SELECTED_INK, 400, false);
            l->setStyleSheet("color:" + QString(SELECTED_INK) + "; background: rgba(15,22,32,110); border-radius: 9px; padding: 1px 7px;");
            ch->addWidget(l);
        }
        ch->addStretch();
        v->addWidget(cw);
    }
    v->addWidget(label(it.value("text").toString(), MSG, INK));
    auto *foot = new QWidget;
    auto *fh = new QHBoxLayout(foot);
    fh->setContentsMargins(0, 0, 0, 0);
    fh->setSpacing(6);
    fh->addStretch();
    auto *ago = label(it.value("ago").toString(), SMALL, FAINT, 400, false);
    agoLabels.append({index, ago});
    auto *copy = smallButton(WT("Copia messaggio", "Copy message"));
    QString text = it.value("text").toString();
    QObject::connect(copy, &QPushButton::clicked, [text] { QApplication::clipboard()->setText(text); });
    fh->addWidget(ago);
    fh->addWidget(copy);
    v->addWidget(foot);
    h->addWidget(bubble, 86);
    return row;
}

static QWidget *textItem(const QJsonObject &it, int index, const WoaSend &, QList<QPair<int, QLabel *>> &agoLabels)
{
    auto *w = new QWidget;
    auto *v = new QVBoxLayout(w);
    v->setContentsMargins(0, 0, 0, 0);
    v->setSpacing(5);
    auto *l = new QLabel;
    l->setFont(plex(MSG));
    l->setTextFormat(Qt::RichText);
    l->setWordWrap(true);
    l->setTextInteractionFlags(Qt::TextSelectableByMouse);
    l->setStyleSheet("color:" + QString(INK) + "; background: transparent;");
    l->setText(markdownToHtml(it.value("text").toString()));
    v->addWidget(l);
    if (!it.value("live").toBool()) {
        auto *foot = new QWidget;
        auto *fh = new QHBoxLayout(foot);
        fh->setContentsMargins(0, 0, 0, 0);
        fh->setSpacing(6);
        auto *copy = smallButton(WT("Copia messaggio", "Copy message"));
        QString text = it.value("text").toString();
        QObject::connect(copy, &QPushButton::clicked, [text] { QApplication::clipboard()->setText(text); });
        auto *ago = label(it.value("ago").toString(), SMALL, FAINT, 400, false);
        agoLabels.append({index, ago});
        fh->addWidget(copy);
        fh->addWidget(ago);
        fh->addStretch();
        v->addWidget(foot);
    }
    return w;
}

static QWidget *thoughtItem(const QJsonObject &it, int index, const WoaSend &send)
{
    Q_UNUSED(send);
    Q_UNUSED(index);
    auto *w = new QWidget;
    auto *v = new QVBoxLayout(w);
    v->setContentsMargins(0, 0, 0, 0);
    v->setSpacing(4);
    bool live = it.value("live").toBool();
    bool open = !it.value("folded").toBool(true) || live;
    auto *head = new QToolButton;
    head->setSizePolicy(QSizePolicy::Preferred, QSizePolicy::Fixed);
    head->setText(live ? WT("Sta ragionando…", "Thinking…") : WT("Ragionamento", "Reasoning"));
    head->setFont(plex(CAPTION));
    head->setStyleSheet("color:" + QString(DIM) + "; background: transparent; border: none; padding: 0 4px;");
    head->setCursor(Qt::PointingHandCursor);
    head->setToolButtonStyle(Qt::ToolButtonTextBesideIcon);
    auto *body = new QFrame;
    body->setStyleSheet("border-left: 2px solid " + QString(RULE) + "; margin-left: 4px;");
    auto *bv = new QVBoxLayout(body);
    bv->setContentsMargins(10, 0, 0, 0);
    bv->addWidget(label(it.value("text").toString().trimmed(), CAPTION, DIM));
    body->setVisible(open);
    QObject::connect(head, &QToolButton::clicked, [body] { body->setVisible(!body->isVisible()); });
    v->addWidget(head, 0, Qt::AlignLeft);
    v->addWidget(body);
    return w;
}

static QWidget *planCard(const QJsonObject &it)
{
    auto *f = new QFrame;
    f->setObjectName("woaPlan");
    auto *v = new QVBoxLayout(f);
    v->setContentsMargins(10, 8, 10, 8);
    v->setSpacing(5);
    const QJsonArray steps = it.value("steps").toArray();
    int done = 0;
    for (const QJsonValue &s : steps) {
        QString st = s.toObject().value("status").toString();
        if (st == "done" || st == "completed") ++done;
    }
    auto *head = new QWidget;
    auto *hh = new QHBoxLayout(head);
    hh->setContentsMargins(0, 0, 0, 0);
    hh->addWidget(label(WT("Piano", "Plan"), LABEL, INK, 600, false));
    hh->addStretch();
    hh->addWidget(label(QString("%1 di %2").arg(done).arg(steps.size()), SMALL, DIM, 400, false));
    v->addWidget(head);
    for (const QJsonValue &s : steps) {
        QJsonObject o = s.toObject();
        QString st = o.value("status").toString();
        auto *row = new QWidget;
        auto *rh = new QHBoxLayout(row);
        rh->setContentsMargins(0, 0, 0, 0);
        rh->setSpacing(7);
        QString dotState = (st == "done" || st == "completed") ? "done" : (st == "doing" || st == "in_progress") ? "running" : (st == "stopped" || st == "cancelled") ? "failed" : "pending";
        auto *dot = new WoaStatusDot(dotState == "running" ? "pending" : dotState);
        if (dotState == "running") {
            dot->setStyleSheet("");
        }
        rh->addWidget(dot, 0, Qt::AlignTop);
        bool finished = dotState == "done";
        rh->addWidget(label(o.value("text").toString(), LABEL, finished ? DIM : INK), 1);
        v->addWidget(row);
    }
    return f;
}

static QWidget *errorBanner(const QString &text)
{
    auto *f = new QFrame;
    f->setObjectName("woaErrorBanner");
    auto *v = new QVBoxLayout(f);
    v->setContentsMargins(10, 10, 10, 10);
    v->addWidget(label(text, LABEL, INK));
    return f;
}

static QWidget *doneItem(const QJsonObject &it, int index, const WoaSend &send)
{
    auto *w = new QWidget;
    auto *v = new QVBoxLayout(w);
    v->setContentsMargins(0, 0, 0, 0);
    v->setSpacing(6);
    int changes = it.value("changes").toInt();
    if (changes > 0) {
        auto *row = new QWidget;
        auto *h = new QHBoxLayout(row);
        h->setContentsMargins(0, 0, 0, 0);
        h->setSpacing(6);
        h->addWidget(label(QString(WT("Modifiche: %1, un solo passo di annullamento", "Changes: %1, a single undo step")).arg(changes), CAPTION, DIM, 400, false), 1);
        if (it.value("undone").toBool()) {
            h->addWidget(label("(annullate)", CAPTION, FAINT, 400, false));
        } else {
            auto *b = button(WT("Annulla queste modifiche", "Undo these changes"));
            b->setEnabled(it.value("undoable").toBool());
            b->setToolTip(WT("Annulla queste modifiche: rimette la finestra com'era prima di questo messaggio (file o cattura, filtro, segni e commenti, selezione)", "Undo these changes: puts the window back as it was before this message (file or capture, filter, marks and comments, selection)"));
            QObject::connect(b, &QPushButton::clicked, [send, index] { send(QJsonObject{{"cmd", "undo"}, {"item", index}}); });
            h->addWidget(b);
        }
        v->addWidget(row);
    }
    QString line = it.value("answered").toBool() ? WT("Risposto in ", "Answered in ") + it.value("secs").toString() : WT("Terminato dopo ", "Ended after ") + it.value("secs").toString();
    double cost = it.value("cost").toDouble();
    if (cost > 0) {
        line += QString(" · %1 $").arg(cost, 0, 'f', 4);
    }
    v->addWidget(label(line, SMALL, DIM, 400, false));
    return w;
}

static QWidget *permCard(const QJsonObject &it, int index, const WoaSend &send)
{
    auto *f = new QFrame;
    f->setObjectName("woaApproval");
    auto *v = new QVBoxLayout(f);
    v->setContentsMargins(0, 0, 0, 0);
    v->setSpacing(0);
    auto *head = new QFrame;
    head->setObjectName("woaApprovalHead");
    auto *hh = new QHBoxLayout(head);
    hh->setContentsMargins(10, 8, 10, 8);
    hh->setSpacing(6);
    hh->addWidget(new WoaGlyph("shield", 16, QColor(SELECTED_INK)), 0, Qt::AlignTop);
    hh->addWidget(label(WT("Consentire questa azione all'agente?", "Allow the agent to do this?"), LABEL, INK, 600), 1);
    v->addWidget(head);
    auto *body = new QWidget;
    auto *bv = new QVBoxLayout(body);
    bv->setContentsMargins(10, 10, 10, 10);
    bv->setSpacing(8);
    auto *what = new QFrame;
    what->setObjectName("woaPermWhat");
    auto *wv = new QVBoxLayout(what);
    wv->setContentsMargins(10, 6, 10, 6);
    wv->addWidget(label(it.value("what").toString(), LABEL, INK));
    bv->addWidget(what);
    QString detail = it.value("detail").toString();
    bool answered = !it.value("answered").isNull() && !it.value("answered").toString().isEmpty();
    if (!detail.isEmpty() && detail != it.value("what").toString() && !answered) {
        auto *d = label(detail, SMALL, DIM);
        d->setFont(plexMono(SMALL));
        bv->addWidget(d);
    }
    if (answered) {
        bv->addWidget(label(it.value("answered").toString(), LABEL, FAINT, 400, false));
    } else {
        auto *row = new QWidget;
        auto *rh = new QHBoxLayout(row);
        rh->setContentsMargins(0, 0, 0, 0);
        rh->setSpacing(6);
        auto *deny = button(WT("Nega", "Deny"));
        auto *always = button(WT("Consenti sempre", "Always allow"));
        always->setToolTip(WT("Non chiede più per questo strumento (Preferenze › Assistente › Sempre consentito)", "Stops asking for this tool (Preferences › Assistant › Always allowed)"));
        auto *once = button(WT("Consenti una volta", "Allow once"), true);
        QObject::connect(deny, &QPushButton::clicked, [send, index] { send(QJsonObject{{"cmd", "answer"}, {"item", index}, {"decision", "deny"}}); });
        QObject::connect(always, &QPushButton::clicked, [send, index] { send(QJsonObject{{"cmd", "answer"}, {"item", index}, {"decision", "always"}}); });
        QObject::connect(once, &QPushButton::clicked, [send, index] { send(QJsonObject{{"cmd", "answer"}, {"item", index}, {"decision", "once"}}); });
        rh->addWidget(deny);
        rh->addStretch();
        rh->addWidget(always);
        rh->addWidget(once);
        bv->addWidget(row);
    }
    v->addWidget(body);
    return f;
}

static QWidget *toolRow(const QJsonObject &it, int index, const WoaSend &send, QList<QPair<int, QLabel *>> &agoLabels)
{
    auto *w = new QWidget;
    auto *v = new QVBoxLayout(w);
    v->setContentsMargins(0, 0, 0, 0);
    v->setSpacing(2);
    const QString state = it.value("state").toString();
    bool open = it.value("open").toBool();
    auto *row = new QToolButton;
    row->setCursor(Qt::PointingHandCursor);
    row->setFixedHeight(30);
    // A QToolButton is fixed-width by default: the row must take the card's whole width.
    row->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
    row->setToolButtonStyle(Qt::ToolButtonTextOnly);
    row->setStyleSheet(state == "failed" ? "QToolButton { background:" + QString(ERROR_FILL) + "; border-radius: 5px; border: none; } QToolButton:hover { background: #7c383c; }" : "QToolButton { background: transparent; border: none; border-radius: 5px; } QToolButton:hover { background: " + QString(HOVER) + "; }");
    auto *rh = new QHBoxLayout(row);
    rh->setContentsMargins(6, 0, 6, 0);
    rh->setSpacing(10);
    rh->addWidget(new WoaStatusDot(state));
    auto *summary = label(it.value("summary").toString(), LABEL, INK, 400, false);
    if (it.value("raw").toBool()) {
        summary->setFont(plexMono(LABEL));
    }
    summary->setTextInteractionFlags(Qt::NoTextInteraction);
    summary->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Preferred);
    summary->setMinimumWidth(40);
    rh->addWidget(summary, 1);
    auto *ago = label(it.value("ago").toString(), CAPTION, FAINT, 400, false);
    ago->setTextInteractionFlags(Qt::NoTextInteraction);
    agoLabels.append({index, ago});
    rh->addWidget(ago);
    QString color = state == "running" ? ACCENT : state == "done" ? SUCCESS : state == "failed" ? ERROR_ : DIM;
    auto *word = label(it.value("word").toString(), CAPTION, color, 400, false);
    word->setTextInteractionFlags(Qt::NoTextInteraction);
    rh->addWidget(word);
    auto *details = label(WT("Dettagli", "Details"), CAPTION, DIM, 400, false);
    details->setTextInteractionFlags(Qt::NoTextInteraction);
    rh->addWidget(details);
    auto *chev = new WoaGlyph(open ? "chevron-down" : "chevron-right", 14, QColor(DIM));
    chev->setAttribute(Qt::WA_TransparentForMouseEvents);
    rh->addWidget(chev);
    QObject::connect(row, &QToolButton::clicked, [send, index] { send(QJsonObject{{"cmd", "toggle_tool"}, {"item", index}}); });
    v->addWidget(row);
    if (open) {
        auto *detail = new QWidget;
        auto *dv = new QVBoxLayout(detail);
        dv->setContentsMargins(8, 2, 8, 6);
        dv->setSpacing(4);
        auto box = [](const QString &text) {
            auto *f = new QFrame;
            f->setObjectName("woaToolDetail");
            auto *fv = new QVBoxLayout(f);
            fv->setContentsMargins(9, 6, 9, 6);
            auto *e = new QPlainTextEdit;
            e->setReadOnly(true);
            e->setFont(plexMono(SMALL));
            e->setPlainText(text.left(8000));
            e->setFrameShape(QFrame::NoFrame);
            e->setLineWrapMode(QPlainTextEdit::WidgetWidth);
            int h = qMin(180, int(e->document()->size().height() * (e->fontMetrics().lineSpacing() + 1)) + 12);
            e->setFixedHeight(qMax(24, h));
            fv->addWidget(e);
            return f;
        };
        QString args = it.value("args").toString();
        QString result = it.value("result").toString();
        if (!args.trimmed().isEmpty()) {
            dv->addWidget(label(WT("Argomenti", "Arguments"), SMALL, DIM, 600, false));
            dv->addWidget(box(args));
        }
        if (!result.trimmed().isEmpty()) {
            dv->addWidget(label(WT("Risultato", "Result"), SMALL, DIM, 600, false));
            dv->addWidget(box(result));
        } else if (state == "pending" || state == "running") {
            dv->addWidget(label(WT("In attesa del risultato…", "Waiting for the result…"), SMALL, FAINT, 400, false));
        }
        v->addWidget(detail);
    }
    return w;
}

QWidget *buildToolGroup(const QList<QPair<int, QJsonObject>> &rows, const WoaSend &send, QList<QPair<int, QLabel *>> &agoLabels)
{
    auto *f = new QFrame;
    f->setObjectName("woaToolGroup");
    auto *v = new QVBoxLayout(f);
    v->setContentsMargins(3, 3, 3, 3);
    v->setSpacing(2);
    for (const auto &r : rows) {
        v->addWidget(toolRow(r.second, r.first, send, agoLabels));
    }
    return f;
}

QWidget *build(const QJsonObject &item, int index, const WoaSend &send, QList<QPair<int, QLabel *>> &agoLabels)
{
    const QString kind = item.value("kind").toString();
    if (kind == "user") return userBubble(item, index, send, agoLabels);
    if (kind == "text") return textItem(item, index, send, agoLabels);
    if (kind == "thought") return thoughtItem(item, index, send);
    if (kind == "plan") return planCard(item);
    if (kind == "note") return label(item.value("text").toString(), CAPTION, DIM);
    if (kind == "error") return errorBanner(item.value("text").toString());
    if (kind == "done") return doneItem(item, index, send);
    if (kind == "perm") return permCard(item, index, send);
    if (kind == "tool") {
        QList<QPair<int, QJsonObject>> one;
        one.append({index, item});
        return buildToolGroup(one, send, agoLabels);
    }
    return new QWidget;
}

QWidget *buildQueued(const QJsonObject &q, int index, bool stopped, const QJsonObject &editing, const WoaSend &send)
{
    auto *f = new QFrame;
    f->setObjectName("woaQueued");
    auto *v = new QVBoxLayout(f);
    v->setContentsMargins(12, 10, 12, 10);
    v->setSpacing(8);
    bool isEditing = !editing.isEmpty() && editing.value("index").toInt() == index;
    auto *head = new QWidget;
    auto *hh = new QHBoxLayout(head);
    hh->setContentsMargins(0, 0, 0, 0);
    hh->setSpacing(6);
    hh->addWidget(label(WT("In coda", "Queued"), CAPTION, ACCENT, 600, false));
    if (stopped) {
        hh->addWidget(label(WT("arrestato, non inviato", "stopped, not sent"), SMALL, FAINT, 400, false));
    }
    hh->addStretch();
    if (!isEditing) {
        auto *edit = button(WT("Modifica", "Edit"));
        QObject::connect(edit, &QPushButton::clicked, [send, index] { send(QJsonObject{{"cmd", "queue_edit"}, {"index", index}}); });
        hh->addWidget(edit);
    }
    auto *x = button("×");
    x->setToolTip(WT("Togli dalla coda", "Remove from the queue"));
    QObject::connect(x, &QPushButton::clicked, [send, index] { send(QJsonObject{{"cmd", "queue_remove"}, {"index", index}}); });
    hh->addWidget(x);
    v->addWidget(head);
    if (isEditing) {
        auto *e = new QPlainTextEdit;
        e->setPlainText(editing.value("text").toString());
        e->setFont(plex(MSG));
        e->setStyleSheet("background:" + QString(FIELD) + "; border: 1px solid " + QString(FIELD_LINE) + "; border-radius: 6px; padding: 4px;");
        e->setFixedHeight(56);
        v->addWidget(e);
        auto *row = new QWidget;
        auto *rh = new QHBoxLayout(row);
        rh->setContentsMargins(0, 0, 0, 0);
        auto *save = button(WT("Salva", "Save"), true);
        auto *cancel = button(WT("Annulla", "Cancel"));
        QObject::connect(save, &QPushButton::clicked, [send, index, e] { send(QJsonObject{{"cmd", "queue_save"}, {"index", index}, {"text", e->toPlainText()}}); });
        QObject::connect(cancel, &QPushButton::clicked, [send] { send(QJsonObject{{"cmd", "queue_cancel"}}); });
        rh->addWidget(save);
        rh->addWidget(cancel);
        rh->addStretch();
        v->addWidget(row);
    } else {
        v->addWidget(label(q.value("text").toString(), MSG, INK));
        const QJsonArray chips = q.value("chips").toArray();
        if (!chips.isEmpty()) {
            QStringList parts;
            for (const QJsonValue &c : chips) parts << c.toString();
            v->addWidget(label(parts.join(" · "), SMALL, FAINT, 400, false));
        }
    }
    return f;
}

} // namespace WoaItems
