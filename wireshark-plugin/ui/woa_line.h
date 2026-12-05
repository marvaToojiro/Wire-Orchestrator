// SPDX-License-Identifier: GPL-2.0-or-later
// The command line at the bottom of Wireshark's window (a toolbar): the window's own commands
// (FILTRO, CATTURA, VAI…) with completions and what was typed before; anything else is a message
// for the agent. Above it, «Cronologia comandi» shows the conversation.
#pragma once

#include "woa_items.h"

#include <QFrame>
#include <QJsonObject>
#include <QToolBar>

class QLineEdit;
class QLabel;
class QToolButton;
class QScrollArea;
class QVBoxLayout;
class QMainWindow;

/// The card above the command line with the conversation.
class WoaHistory : public QFrame {
    Q_OBJECT
public:
    explicit WoaHistory(const WoaSend &send, QWidget *parent = nullptr);
    void apply(const QJsonObject &state);

private:
    WoaSend send_;
    qint64 revision_ = -1;
    QScrollArea *scroll_ = nullptr;
    QWidget *body_ = nullptr;
    QVBoxLayout *bodyLayout_ = nullptr;
    QList<QPair<int, QLabel *>> agoLabels_;
};

class WoaLine : public QToolBar {
    Q_OBJECT
public:
    explicit WoaLine(const WoaSend &send, QMainWindow *window);
    void apply(const QJsonObject &state);
    void focusInput();

protected:
    bool eventFilter(QObject *o, QEvent *e) override;

private:
    void place();
    void submit();
    void refreshSuggestions();
    QStringList suggestions() const;

    WoaSend send_;
    QMainWindow *window_;
    QJsonObject state_;
    QFrame *bar_ = nullptr;
    QLineEdit *input_ = nullptr;
    QLabel *working_ = nullptr;
    QToolButton *stop_ = nullptr;
    QToolButton *chevron_ = nullptr;
    WoaGlyph *chevGlyph_ = nullptr;
    QToolButton *panel_ = nullptr;
    WoaGlyph *panelGlyph_ = nullptr;
    QLabel *dot_ = nullptr;
    QFrame *sugg_ = nullptr;
    QVBoxLayout *suggLayout_ = nullptr;
    int suggPick_ = -1;
    QStringList typed_;
    int typedPos_ = -1;
    WoaHistory *history_ = nullptr;
    QList<QJsonObject> commands_;
};
