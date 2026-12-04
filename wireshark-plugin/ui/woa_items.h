// SPDX-License-Identifier: GPL-2.0-or-later
// The pieces the transcript is built from: bubbles, prose, tool groups, plan, approval cards,
// the end of a turn, the queue — each from the item's JSON the core gives.
#pragma once

#include <QColor>
#include <QJsonObject>
#include <QLabel>
#include <QList>
#include <QPair>
#include <QWidget>
#include <functional>

using WoaSend = std::function<QJsonObject(const QJsonObject &)>;

/// The 15 point status mark of a tool row: a hollow circle, a turning arc, a green check, a red ×.
class WoaStatusDot : public QWidget {
    Q_OBJECT
public:
    explicit WoaStatusDot(const QString &state, QWidget *parent = nullptr);
    void setState(const QString &state);

protected:
    void paintEvent(QPaintEvent *) override;
    void timerEvent(QTimerEvent *) override;

private:
    QString state_;
    int timer_ = 0;
    double phase_ = 0;
};

/// A small widget drawn from a name: the sparkle, the shield, the grip, the chevron, the plus…
class WoaGlyph : public QWidget {
    Q_OBJECT
public:
    explicit WoaGlyph(const QString &name, int size = 26, const QColor &ink = QColor("#dee2e8"), QWidget *parent = nullptr);
    void setInk(const QColor &c);
    void setName(const QString &n);
Q_SIGNALS:
    void clicked();

protected:
    void paintEvent(QPaintEvent *) override;
    void mousePressEvent(QMouseEvent *) override;
    void enterEvent(QEnterEvent *) override;
    void leaveEvent(QEvent *) override;

private:
    QString name_;
    QColor ink_;
    bool hover_ = false;
};

namespace WoaItems {
/// Build the widgets of the transcript for `items` into `layout`'s parent; `agoLabels` gets the
/// labels that show «12 s fa» (item index, label) so they can be refreshed without a rebuild.
QWidget *build(const QJsonObject &item, int index, const WoaSend &send, QList<QPair<int, QLabel *>> &agoLabels);
/// Several consecutive tool rows in one card.
QWidget *buildToolGroup(const QList<QPair<int, QJsonObject>> &rows, const WoaSend &send, QList<QPair<int, QLabel *>> &agoLabels);
QWidget *buildQueued(const QJsonObject &q, int index, bool stopped, const QJsonObject &editing, const WoaSend &send);
QLabel *label(const QString &text, double pt, const QString &color, int weight = 400, bool wrap = true);
} // namespace WoaItems
