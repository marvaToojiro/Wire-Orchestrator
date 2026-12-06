// SPDX-License-Identifier: GPL-2.0-or-later
// «Preferenze › Assistente»: the dialog with its header (Preferenze, the search, ×), the sidebar
// (Estendi › Assistente), the page (Controlli dell'assistente, Autorizzazioni, Sempre
// consentito, Agenti, Wireshark, Avanzate) and the footer (Ripristina i valori predefiniti
// della pagina, Annulla, Applica, OK). The page's choices wait in a draft until «Applica» or
// «OK»; what is done to the agents (add, test, remove, key, model, default) happens at once.
#pragma once

#include "woa_items.h"

#include <QDialog>
#include <QJsonObject>
#include <QMap>
#include <QStringList>

class QLineEdit;
class QTextEdit;
class QSpinBox;
class QCheckBox;
class QComboBox;
class QPushButton;
class QLabel;
class QVBoxLayout;
class QWidget;

class WoaPrefs : public QDialog {
    Q_OBJECT
public:
    explicit WoaPrefs(const WoaSend &send, QWidget *parent = nullptr);
    /// Draw the state the core gave (the first call fills the draft).
    void apply(const QJsonObject &state);

protected:
    void closeEvent(QCloseEvent *) override;
    void keyPressEvent(QKeyEvent *) override;
    bool eventFilter(QObject *o, QEvent *e) override;

private:
    struct Draft {
        bool show = true;
        bool folded = true;
        QString perms = "ask";
        QStringList always;
        QString instructions;
        int turnLimit = 0;
        QString tsharkPath;
        QString language;
        bool operator==(const Draft &o) const
        {
            return show == o.show && folded == o.folded && perms == o.perms && always == o.always && instructions == o.instructions && turnLimit == o.turnLimit && tsharkPath == o.tsharkPath && language == o.language;
        }
    };
    QWidget *section(const QString &key, const QString &title, const QString &words, bool defaultOpen, QWidget *content, QLabel **countLabel = nullptr);
    void buildPage();
    void rebuildAgents(const QJsonObject &state);
    void rebuildAlways();
    void rebuildPermCards();
    void applyForm(const QJsonObject &form, const QJsonObject &prefs);
    void filterSections();
    void commit(bool close);
    void closeAsked();
    Draft fromState(const QJsonObject &state) const;

    WoaSend send_;
    QJsonObject state_;
    bool filled_ = false;
    bool applying_ = false;
    Draft draft_;
    Draft saved_;
    QString agentsKey_;
    QString keyFor_;
    QString urlFor_;
    QString query_;

    QLineEdit *search_ = nullptr;
    QWidget *page_ = nullptr;
    QVBoxLayout *pageLayout_ = nullptr;
    QList<QPair<QWidget *, QString>> sections_;
    QMap<QString, bool> opened_;
    QCheckBox *show_ = nullptr;
    QCheckBox *folded_ = nullptr;
    QComboBox *language_ = nullptr;
    QWidget *permCards_ = nullptr;
    QWidget *alwaysBox_ = nullptr;
    QLabel *alwaysCount_ = nullptr;
    QWidget *agentsBox_ = nullptr;
    QLabel *agentsCount_ = nullptr;
    QLabel *tsharkNote_ = nullptr;
    QLineEdit *tsharkPath_ = nullptr;
    QSpinBox *turnLimit_ = nullptr;
    QTextEdit *instructions_ = nullptr;
    QPushButton *apply_ = nullptr;
    // The add form (persistent, so typing isn't interrupted).
    QWidget *form_ = nullptr;
    QComboBox *formPreset_ = nullptr;
    QLineEdit *formName_ = nullptr;
    QLineEdit *formUrl_ = nullptr;
    QComboBox *formProtocol_ = nullptr;
    QCheckBox *formNeedsKey_ = nullptr;
    QLineEdit *formKey_ = nullptr;
    QLineEdit *formModel_ = nullptr;
    QComboBox *formModels_ = nullptr;
    QLabel *formNote_ = nullptr;
    QLabel *note_ = nullptr;
};
