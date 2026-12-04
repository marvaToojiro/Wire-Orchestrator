// SPDX-License-Identifier: GPL-2.0-or-later
// The side panel inside Wireshark's window: the Assistente card with its header (grip,
// «Assistente», new chat, «…», minimise, close), the agent and model dropdowns with
// Connetti/Arresta/Riprova, the conversation (or, in a new chat, the agent picker and the
// intro), and the composer at the bottom («+», Chiedi/Modifiche/Tutto, send or stop, Metti in
// coda, Allega vista, Allega selezione, Scegli il contesto).
#pragma once

#include "woa_items.h"

#include <QComboBox>
#include <QJsonObject>
#include <QLabel>
#include <QPushButton>
#include <QScrollArea>
#include <QWidget>

class QPlainTextEdit;
class QCheckBox;
class QVBoxLayout;
class QToolButton;
class QMenu;

class WoaPanel : public QWidget {
    Q_OBJECT
public:
    explicit WoaPanel(const WoaSend &send, QWidget *parent = nullptr);
    /// Draw the state the core gave.
    void apply(const QJsonObject &state);
    void focusComposer();

Q_SIGNALS:
    void wantsFile();

protected:
    bool eventFilter(QObject *o, QEvent *e) override;

private:
    void buildHeader(QVBoxLayout *v);
    void buildControls(QVBoxLayout *v);
    void buildComposer(QVBoxLayout *v);
    void rebuildTranscript(const QJsonObject &state);
    void rebuildPicker(const QJsonObject &state);
    void refreshAgo(const QJsonObject &state);
    void growComposer();
    void submit(bool now);

    WoaSend send_;
    QJsonObject state_;
    qint64 revision_ = -1;
    bool pickerShown_ = false;
    QString pickerKey_;

    QWidget *card_ = nullptr;
    QLabel *title_ = nullptr;
    WoaGlyph *closeG_ = nullptr;
    WoaGlyph *minG_ = nullptr;
    WoaGlyph *moreG_ = nullptr;
    WoaGlyph *newG_ = nullptr;
    QWidget *below_ = nullptr;
    QComboBox *agent_ = nullptr;
    QComboBox *model_ = nullptr;
    QPushButton *connect_ = nullptr;
    QLabel *startNote_ = nullptr;
    QScrollArea *scroll_ = nullptr;
    QWidget *body_ = nullptr;
    QVBoxLayout *bodyLayout_ = nullptr;
    QList<QPair<int, QLabel *>> agoLabels_;
    QWidget *composer_ = nullptr;
    QWidget *attached_ = nullptr;
    QPlainTextEdit *input_ = nullptr;
    QToolButton *plus_ = nullptr;
    QComboBox *perms_ = nullptr;
    QPushButton *queue_ = nullptr;
    WoaGlyph *sendG_ = nullptr;
    QCheckBox *attachView_ = nullptr;
    QCheckBox *attachSel_ = nullptr;
    QPushButton *context_ = nullptr;
    QLabel *changes_ = nullptr;
    bool applying_ = false;
};
