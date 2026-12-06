// SPDX-License-Identifier: GPL-2.0-or-later
// The panel library's entry points (loaded by plugin.c inside the Wireshark GUI) and the
// controller that puts the agent into Wireshark's main window: the «Assistente» dock on the
// right, the command line at the bottom, the preferences dialog, the menu's actions, the
// keyboard shortcuts, and the poll that redraws everything from the core's state.

#include "woa_core.h"
#include "woa_host.h"
#include "woa_line.h"
#include "woa_panel.h"
#include "woa_prefs.h"
#include "woa_style.h"

#include <QApplication>
#include <QAction>
#include <QDockWidget>
#include <QFileDialog>
#include <QJsonArray>
#include <QMainWindow>
#include <QMessageBox>
#include <QPointer>
#include <QPushButton>
#include <QShortcut>
#include <QStatusBar>
#include <QLocale>
#include <QTimer>

#ifndef WOA_VERSION
#define WOA_VERSION "1.0.2"
#endif

namespace {

class WoaController : public QObject {
public:
    WoaController(const QString &pluginDir, const QString &version) : pluginDir_(pluginDir), version_(version)
    {
        host_ = new WoaHost(this);
        connect(host_, &WoaHost::askedDialog, this, &WoaController::dialog);
        core_ = new WoaCore(&WoaHost::callback, host_);
        // Where the plugin lives: the helper program an installed agent starts is beside the panel.
        core_->command(QJsonObject{{"cmd", "plugin_dir"}, {"path", pluginDir_}});
        // The language Wireshark runs in decides the panel's, unless the person chose one.
        Woa::setEnglish(core_->command(QJsonObject{{"cmd", "locale"}, {"name", QLocale().name()}}).value("lang").toString() != "it");
        send_ = [this](const QJsonObject &cmd) { return core_->command(cmd); };
        // The main window comes later than the plugins: wait for it.
        wait_ = new QTimer(this);
        wait_->setInterval(200);
        connect(wait_, &QTimer::timeout, this, &WoaController::tryInstall);
        wait_->start();
    }

    ~WoaController() override
    {
        delete core_;
    }

    void menu(const QString &what)
    {
        if (what == "toggle") {
            send_(QJsonObject{{"cmd", "open"}, {"on", !state_.value("open").toBool()}});
        } else if (what == "new") {
            send_(QJsonObject{{"cmd", "new"}});
        } else if (what == "history") {
            send_(QJsonObject{{"cmd", "history"}, {"on", !state_.value("history_open").toBool()}});
            if (line_) line_->focusInput();
        } else if (what == "settings") {
            send_(QJsonObject{{"cmd", "settings"}, {"on", true}});
        } else if (what == "about") {
            about();
        }
        poll();
    }

private:
    void tryInstall()
    {
        QMainWindow *mw = host_->mainWindow();
        if (!mw || !mw->isVisible()) {
            return;
        }
        wait_->stop();
        Woa::installFonts();
        dock_ = new QDockWidget(WT("Assistente", "Assistant"), mw);
        dock_->setObjectName("woaDock");
        dock_->setAllowedAreas(Qt::LeftDockWidgetArea | Qt::RightDockWidgetArea);
        dock_->setFeatures(QDockWidget::DockWidgetMovable | QDockWidget::DockWidgetClosable | QDockWidget::DockWidgetFloatable);
        // The panel draws its own header: the dock's title bar is empty.
        auto *empty = new QWidget;
        empty->setFixedHeight(0);
        dock_->setTitleBarWidget(empty);
        panel_ = new WoaPanel(send_);
        dock_->setWidget(panel_);
        // Hidden until the core says whether the person left it open: added visible, a panel
        // left closed would flash at every start.
        dock_->hide();
        mw->addDockWidget(Qt::RightDockWidgetArea, dock_);
        // Only the person closes the panel: its own buttons, the shortcut, the settings, or
        // the window's list of panels (this action). A hide that comes from anywhere else
        // (the window restoring a layout, a profile change) is undone at the next poll and
        // never saved as «closed».
        connect(dock_->toggleViewAction(), &QAction::triggered, this, [this](bool on) {
            send_(QJsonObject{{"cmd", "open"}, {"on", on}});
            poll();
        });
        dock_->installEventFilter(this);
        line_ = new WoaLine(send_, mw);
        mw->addToolBar(Qt::BottomToolBarArea, line_);
        auto *toggle = new QShortcut(QKeySequence("Ctrl+J"), mw);
        toggle->setContext(Qt::ApplicationShortcut);
        connect(toggle, &QShortcut::activated, this, [this] {
            bool on = !state_.value("open").toBool();
            send_(QJsonObject{{"cmd", "open"}, {"on", on}});
            if (on && panel_) panel_->focusComposer();
            poll();
        });
        auto *fresh = new QShortcut(QKeySequence("Ctrl+Shift+L"), mw);
        fresh->setContext(Qt::ApplicationShortcut);
        connect(fresh, &QShortcut::activated, this, [this] { send_(QJsonObject{{"cmd", "new"}}); poll(); });
        poll_ = new QTimer(this);
        poll_->setInterval(250);
        connect(poll_, &QTimer::timeout, this, &WoaController::poll);
        poll_->start();
        poll();
        // The width the person left it at (360 px the first time), once the window
        // has laid itself out.
        QTimer::singleShot(150, this, [this, mw] {
            int w = qMax(int(state_.value("width").toDouble()), 360);
            if (dock_ && panel_) {
                // resizeDocks alone is overridden by the window's restored layout: hold the
                // width with the panel's minimum for a moment, then let it be resized.
                mw->resizeDocks({dock_}, {w}, Qt::Horizontal);
                panel_->setMinimumWidth(w);
                QTimer::singleShot(400, this, [this] {
                    if (panel_) panel_->setMinimumWidth(330);
                });
            }
        });
    }

    void poll()
    {
        if (polling_ || !panel_) {
            return;
        }
        polling_ = true;
        QJsonObject state = core_->poll();
        polling_ = false;
        if (state.isEmpty()) {
            return;
        }
        state_ = state;
        Woa::setEnglish(state.value("lang").toString() != "it");
        bool open = state.value("open").toBool();
        // isHidden, not isVisible: with the window minimised nothing is visible, and the
        // panel must not be toggled for that.
        if (dock_ && dock_->isHidden() == open) {
            dock_->setVisible(open);
        }
        panel_->apply(state);
        line_->apply(state);
        QMainWindow *mw = host_->mainWindow();
        for (const QJsonValue &t : state.value("toasts").toArray()) {
            if (mw && mw->statusBar()) {
                mw->statusBar()->showMessage("Wire Orchestrator Agent: " + t.toString(), 5000);
            }
        }
        if (state.value("focus_chat").toBool()) {
            if (open) panel_->focusComposer();
            send_(QJsonObject{{"cmd", "focus_done"}});
        }
        if (state.value("confirm_new").toBool() && !confirm_) {
            confirm_ = new QMessageBox(QMessageBox::Question, WT("Nuova chat", "New chat"), WT("Iniziare una nuova chat? La conversazione attuale viene dimenticata (il registro dell'agente resta).", "Start a new chat? The current conversation is forgotten (the agent's log stays)."), QMessageBox::NoButton, mw);
            confirm_->setStyleSheet(Woa::panelStyle());
            QPushButton *yes = confirm_->addButton(WT("Nuova chat", "New chat"), QMessageBox::AcceptRole);
            confirm_->addButton(WT("Annulla", "Cancel"), QMessageBox::RejectRole);
            connect(confirm_, &QMessageBox::finished, this, [this, yes] {
                if (confirm_ && confirm_->clickedButton() == yes) {
                    send_(QJsonObject{{"cmd", "new"}, {"confirmed", true}});
                } else {
                    send_(QJsonObject{{"cmd", "cancel_new"}});
                }
                if (confirm_) confirm_->deleteLater();
                confirm_ = nullptr;
            });
            confirm_->open();
        }
        bool settings = state.value("settings_open").toBool();
        if (settings) {
            if (!prefs_) {
                prefs_ = new WoaPrefs(send_, mw);
                prefs_->setAttribute(Qt::WA_DeleteOnClose, false);
            }
            prefs_->apply(state);
            if (!prefs_->isVisible()) {
                prefs_->show();
                prefs_->raise();
                prefs_->activateWindow();
            }
        } else if (prefs_) {
            if (prefs_->isVisible()) prefs_->hide();
            prefs_->deleteLater();
            prefs_ = nullptr;
        }
    }

    void dialog(const QString &which)
    {
        QMainWindow *mw = host_->mainWindow();
        if (which == "open") {
            QString p = QFileDialog::getOpenFileName(mw, WT("Apri un file di cattura", "Open a capture file"), QString(), "Catture (*.pcap *.pcapng *.cap *.pcap.gz *.pcapng.gz);;Tutti i file (*)");
            if (!p.isEmpty()) {
                // Wireshark opens it; the core follows the window.
                QJsonObject r = host_->handle(QJsonObject{{"action", "open_file"}, {"path", p}});
                if (!r.value("ok").toBool()) {
                    send_(QJsonObject{{"cmd", "open_path"}, {"path", p}});
                }
            }
        } else if (which == "save") {
            // Wireshark's own «Salva con nome»; the core's writer as a fallback.
            QJsonObject r = host_->handle(QJsonObject{{"action", "stats"}, {"what", "save_as"}});
            if (!r.value("ok").toBool()) {
                QString p = QFileDialog::getSaveFileName(mw, WT("Salva i pacchetti mostrati", "Save the shown packets"), QString(), "pcapng (*.pcapng)");
                if (!p.isEmpty()) {
                    send_(QJsonObject{{"cmd", "save_file"}, {"path", p}, {"only_displayed", true}});
                }
            }
        }
    }

private:
    bool eventFilter(QObject *o, QEvent *e) override
    {
        if (o == dock_ && e->type() == QEvent::Resize && dock_ && !dock_->isFloating()) {
            int w = dock_->width();
            if (w > 100 && w != lastWidth_) {
                lastWidth_ = w;
                if (!widthTimer_) {
                    widthTimer_ = new QTimer(this);
                    widthTimer_->setSingleShot(true);
                    connect(widthTimer_, &QTimer::timeout, this, [this] { send_(QJsonObject{{"cmd", "width"}, {"value", lastWidth_}}); });
                }
                widthTimer_->start(600);
            }
        }
        return QObject::eventFilter(o, e);
    }

    void about()
    {
        QJsonObject paths = state_.value("paths").toObject();
        QJsonObject tsh = state_.value("prefs").toObject().value("tshark").toObject();
        QString text = QString(WT("<b>Wire Orchestrator Agent</b> %1<br>Un agente orchestratore per l'analisi di rete, dentro Wireshark.<br><br>", "<b>Wire Orchestrator Agent</b> %1<br>An orchestrator agent for network analysis, inside Wireshark.<br><br>")
                               + WT("Plugin: %2<br>Impostazioni e registro: %3<br>Motore: %4", "Plugin: %2<br>Settings and log: %3<br>Engine: %4"))
                           .arg(version_.toHtmlEscaped(), pluginDir_.toHtmlEscaped(), paths.value("support").toString().toHtmlEscaped(),
                                tsh.value("ok").toBool() ? tsh.value("version").toString().toHtmlEscaped() : WT("tshark non trovato (Preferenze › Wireshark)", "tshark not found (Preferences › Wireshark)"));
        const QJsonArray missing = host_->handle(QJsonObject{{"action", "caps"}}).value("missing").toArray();
        if (!missing.isEmpty()) {
            QStringList names;
            for (const QJsonValue &m : missing) {
                names << m.toString().toHtmlEscaped();
            }
            text += QString(WT("<br><br>Questa versione di Wireshark non ha alcune funzioni che il plugin usa: %1. Il resto funziona.", "<br><br>This version of Wireshark lacks some functions the plugin uses: %1. The rest works.")).arg(names.join(", "));
        }
        auto *box = new QMessageBox(QMessageBox::Information, "Wire Orchestrator Agent", text, QMessageBox::NoButton, host_->mainWindow());
        box->setStyleSheet(Woa::panelStyle());
        box->setTextFormat(Qt::RichText);
        box->addButton(WT("Chiudi", "Close"), QMessageBox::AcceptRole);
        QPushButton *folder = box->addButton(WT("Apri la cartella delle impostazioni", "Open the settings folder"), QMessageBox::ActionRole);
        connect(box, &QMessageBox::finished, this, [this, box, folder] {
            if (box->clickedButton() == folder) {
                send_(QJsonObject{{"cmd", "reveal_support"}});
            }
            box->deleteLater();
        });
        box->open();
    }

    QString pluginDir_;
    QString version_;
    WoaHost *host_ = nullptr;
    WoaCore *core_ = nullptr;
    WoaSend send_;
    QTimer *wait_ = nullptr;
    QTimer *poll_ = nullptr;
    QTimer *widthTimer_ = nullptr;
    QDockWidget *dock_ = nullptr;
    WoaPanel *panel_ = nullptr;
    WoaLine *line_ = nullptr;
    QPointer<WoaPrefs> prefs_;
    QPointer<QMessageBox> confirm_;
    QJsonObject state_;
    bool polling_ = false;
    int lastWidth_ = 0;
};

WoaController *g_controller = nullptr;

} // namespace

extern "C" {

/// Called by the plugin when Wireshark's GUI loads it. Returns 1 when the panel will appear.
Q_DECL_EXPORT int woa_ui_start(const char *plugin_dir, const char *version)
{
    if (!qApp || g_controller) {
        return 0;
    }
    g_controller = new WoaController(QString::fromUtf8(plugin_dir ? plugin_dir : ""), QString::fromUtf8(version ? version : WOA_VERSION));
    return 1;
}

/// 1 when the panel speaks English, 0 for Italian: the plugin names its menu entries with it.
Q_DECL_EXPORT int woa_ui_english(void)
{
    return Woa::english() ? 1 : 0;
}

/// One of the plugin's menu entries: toggle, new, history, settings, about.
Q_DECL_EXPORT void woa_ui_menu(const char *what)
{
    if (g_controller && what) {
        g_controller->menu(QString::fromUtf8(what));
    }
}
}
