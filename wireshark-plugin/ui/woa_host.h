// SPDX-License-Identifier: GPL-2.0-or-later
// Wireshark's window as the core sees it: answers the core's requests (which file is open, the
// selected frame, the display filter) and carries out its actions (apply a filter, go to a
// packet, mark, open a file, start or stop a capture, open a statistics window), always on the
// GUI thread. The official plugin interface (epan/plugin_if.h) answers what it can; the rest
// goes through the main window's named actions and slots (see docs/FATTIBILITA.md).
#pragma once

#include <QJsonObject>
#include <QObject>
#include <QString>

class QAction;
class QMainWindow;

class WoaHost : public QObject {
    Q_OBJECT
public:
    explicit WoaHost(QObject *parent = nullptr);

    /// The main window of Wireshark, when found.
    QMainWindow *mainWindow();

    /// The C callback the core calls from any thread.
    static char *callback(void *user, const char *request);

public Q_SLOTS:
    /// Handle one request on the GUI thread.
    QJsonObject handle(const QJsonObject &request);

Q_SIGNALS:
    void askedDialog(const QString &which);

private:
    QJsonObject wsInfo();
    QJsonObject caps();
    bool applyFilter(const QString &filter);
    bool gotoFrame(unsigned frame);
    bool mark(const QJsonArray &frames, bool on);
    bool openFile(const QString &path);
    bool triggerAction(const QString &objectName);
    QAction *followAction(bool tcp);

    QMainWindow *main_ = nullptr;
};
