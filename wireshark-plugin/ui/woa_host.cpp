// SPDX-License-Identifier: GPL-2.0-or-later
#include "woa_host.h"
#include "woa_style.h"

#include <QAction>
#include <QMenu>
#include <QApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QMainWindow>
#include <QMetaMethod>
#include <QMetaObject>
#include <QThread>
#include <QWidget>

#include <cstdlib>
#include <cstring>

#include <glib.h>
#include <ws_version.h>
#if WIRESHARK_VERSION_MAJOR >= 5
#include <plugin_if.h>
#include <epan/cfile.h>
#else
#include <epan/plugin_if.h>
#include <cfile.h>
#endif

WoaHost::WoaHost(QObject *parent) : QObject(parent) {}

QMainWindow *WoaHost::mainWindow()
{
    if (main_) {
        return main_;
    }
    const auto tops = QApplication::topLevelWidgets();
    for (QWidget *w : tops) {
        auto *mw = qobject_cast<QMainWindow *>(w);
        if (mw && (mw->objectName() == "MainWindow" || mw->objectName() == "WiresharkMainWindow" || mw->inherits("MainWindow") || mw->inherits("WiresharkMainWindow"))) {
            main_ = mw;
            return main_;
        }
    }
    for (QWidget *w : tops) {
        auto *mw = qobject_cast<QMainWindow *>(w);
        if (mw) {
            main_ = mw;
            return main_;
        }
    }
    return nullptr;
}

char *WoaHost::callback(void *user, const char *request)
{
    auto *host = static_cast<WoaHost *>(user);
    if (!host || !request) {
        return nullptr;
    }
    QJsonObject req = QJsonDocument::fromJson(QByteArray(request)).object();
    QJsonObject reply;
    if (QThread::currentThread() == host->thread()) {
        reply = host->handle(req);
    } else {
        // From a worker thread: run it on the GUI thread and wait for the answer.
        QMetaObject::invokeMethod(host, "handle", Qt::BlockingQueuedConnection, Q_RETURN_ARG(QJsonObject, reply), Q_ARG(QJsonObject, req));
    }
    QByteArray text = QJsonDocument(reply).toJson(QJsonDocument::Compact);
    char *out = static_cast<char *>(std::malloc(static_cast<size_t>(text.size()) + 1));
    if (!out) {
        return nullptr;
    }
    std::memcpy(out, text.constData(), static_cast<size_t>(text.size()));
    out[text.size()] = 0;
    return out;
}

QJsonObject WoaHost::handle(const QJsonObject &request)
{
    const QString action = request.value("action").toString();
    if (action == "ws_info") {
        return wsInfo();
    }
    if (action == "caps") {
        return caps();
    }
    if (action == "apply_filter") {
        return QJsonObject{{"ok", applyFilter(request.value("filter").toString())}};
    }
    if (action == "goto") {
        return QJsonObject{{"ok", gotoFrame(static_cast<unsigned>(request.value("frame").toDouble()))}};
    }
    if (action == "mark") {
        return QJsonObject{{"ok", mark(request.value("frames").toArray(), request.value("on").toBool(true))}};
    }
    if (action == "open_file") {
        return QJsonObject{{"ok", openFile(request.value("path").toString())}};
    }
    if (action == "capture_start") {
        // With an interface: the window's own startCapture(QStringList) slot, which selects it
        // (the plain action only starts on interfaces the person already selected, and says
        // "No interface selected" otherwise). Without one, or where the slot is missing: the action.
        const QString iface = request.value("interface").toString();
        QMainWindow *mw = mainWindow();
        bool ok = false;
        if (mw && !iface.isEmpty()) {
            ok = QMetaObject::invokeMethod(mw, "startCapture", Qt::DirectConnection, Q_ARG(QStringList, QStringList{iface}));
        }
        if (!ok) {
            ok = triggerAction("actionCaptureStart");
        }
        return QJsonObject{{"ok", ok}, {"error", ok ? "" : WT("Wireshark non ha l'azione di avvio della cattura.", "Wireshark has no action to start the capture.")}};
    }
    if (action == "refresh_interfaces") {
        // Wireshark started on a file hasn't listed the capture interfaces yet: this asks it to.
        return QJsonObject{{"ok", triggerAction("actionCaptureRefreshInterfaces")}};
    }
    if (action == "capture_stop") {
        return QJsonObject{{"ok", triggerAction("actionCaptureStop")}};
    }
    if (action == "follow") {
        // Wireshark's follow-stream dialog works on the selected packet: the core selects it first.
        bool tcp = request.value("tcp").toBool(true);
        QAction *a = followAction(tcp);
        bool ok = a && a->isEnabled();
        if (ok) {
            a->trigger();
        }
        return QJsonObject{{"ok", ok}};
    }
    if (action == "stats") {
        const QString what = request.value("what").toString();
        QString name;
        if (what == "conversations") name = "actionStatisticsConversations";
        else if (what == "endpoints") name = "actionStatisticsEndpoints";
        else if (what == "hierarchy") name = "actionStatisticsProtocolHierarchy";
        else if (what == "expert") name = "actionAnalyzeExpertInfo";
        else if (what == "names") name = "actionStatisticsResolvedAddresses";
        else if (what == "io") name = "actionStatisticsIOGraph";
        else if (what == "save_as") name = "actionFileSaveAs";
        return QJsonObject{{"ok", !name.isEmpty() && triggerAction(name)}};
    }
    if (action == "open_dialog") {
        Q_EMIT askedDialog("open");
        return QJsonObject{{"ok", true}};
    }
    if (action == "save_dialog") {
        Q_EMIT askedDialog("save");
        return QJsonObject{{"ok", true}};
    }
    if (action == "toast") {
        return QJsonObject{{"ok", true}};
    }
    return QJsonObject{{"ok", false}, {"error", WT("azione sconosciuta", "unknown action")}};
}

// The display filter now applied, read from the capture file (plugin_if_get_capture_file).
static void *read_dfilter(capture_file *cf, void *)
{
    if (!cf || !cf->dfilter) {
        return nullptr;
    }
    return g_strdup(cf->dfilter);
}

// How many packets Wireshark counts as marked (and displayed), from the capture file.
static void *read_counts(capture_file *cf, void *out)
{
    auto *o = static_cast<QJsonObject *>(out);
    if (cf) {
        (*o)["marked_count"] = static_cast<double>(cf->marked_count);
        (*o)["displayed_count"] = static_cast<double>(cf->displayed_count);
        (*o)["unsaved_changes"] = cf->unsaved_changes;
    }
    return nullptr;
}

// Whether the current frame is marked: 2 marked, 1 not marked, 0 no frame.
static void *read_marked(frame_data *fd, void *)
{
    return fd ? reinterpret_cast<void *>(static_cast<intptr_t>(fd->marked ? 2 : 1)) : nullptr;
}

// The current frame's number (0 when none).
static void *read_number(frame_data *fd, void *)
{
    return fd ? reinterpret_cast<void *>(static_cast<intptr_t>(fd->num)) : nullptr;
}

// The window actions and the slot the plugin drives by name: those this Wireshark doesn't have.
// An empty object until the main window exists (the core asks again).
QJsonObject WoaHost::caps()
{
    QMainWindow *mw = mainWindow();
    if (!mw) {
        return {};
    }
    static const char *const names[] = {"actionEditMarkSelected", "actionCaptureStart", "actionCaptureStop",
                                         "actionStatisticsConversations", "actionStatisticsEndpoints", "actionStatisticsProtocolHierarchy", "actionAnalyzeExpertInfo",
                                         "actionStatisticsResolvedAddresses", "actionStatisticsIOGraph", "actionFileSaveAs"};
    QJsonArray missing;
    for (const char *n : names) {
        if (!mw->findChild<QAction *>(QString::fromLatin1(n))) {
            missing.append(QString::fromLatin1(n));
        }
    }
    if (!followAction(true)) {
        missing.append(QStringLiteral("actionAnalyzeFollowTCPStream"));
    }
    if (!followAction(false)) {
        missing.append(QStringLiteral("actionAnalyzeFollowUDPStream"));
    }
    const QMetaObject *mo = mw->metaObject();
    bool open = false;
    for (int i = 0; i < mo->methodCount() && !open; ++i) {
        open = mo->method(i).name() == "openCaptureFile";
    }
    if (!open) {
        missing.append(QStringLiteral("openCaptureFile"));
    }
    return QJsonObject{{"missing", missing}};
}

QJsonObject WoaHost::wsInfo()
{
    ws_info_t *info = nullptr;
    plugin_if_get_ws_info(&info);
    QJsonObject o;
    if (info) {
        o["file"] = info->cf_filename ? QString::fromUtf8(info->cf_filename) : QString();
        o["count"] = static_cast<double>(info->cf_count);
        o["frame"] = static_cast<double>(info->cf_framenr);
        o["capturing"] = (info->cf_state == FILE_READ_IN_PROGRESS);
        o["state"] = static_cast<int>(info->cf_state);
        if (info->cf_state == FILE_CLOSED) {
            o["file"] = QString();
            o["count"] = 0;
        }
    } else {
        o["file"] = QString();
        o["count"] = 0;
        o["frame"] = 0;
        o["capturing"] = false;
    }
    char *df = static_cast<char *>(plugin_if_get_capture_file(read_dfilter, nullptr));
    o["filter"] = df ? QString::fromUtf8(df) : QString();
    if (df) {
        g_free(df);
    }
    plugin_if_get_capture_file(read_counts, &o);
    return o;
}

bool WoaHost::applyFilter(const QString &filter)
{
    plugin_if_apply_filter(filter.toUtf8().constData(), true);
    return true;
}

bool WoaHost::gotoFrame(unsigned frame)
{
    if (frame == 0) {
        return false;
    }
    plugin_if_goto_frame(frame);
    return true;
}

// The "Follow › TCP Stream / UDP Stream" entry. Wireshark builds these entries at run time, one
// per protocol that can be followed, without object names: the entry is found in the Follow menu
// by the protocol's short name, which stays the same in every translation of "%1 Stream".
QAction *WoaHost::followAction(bool tcp)
{
    QMainWindow *mw = mainWindow();
    if (!mw) {
        return nullptr;
    }
    if (auto *named = mw->findChild<QAction *>(QLatin1String(tcp ? "actionAnalyzeFollowTCPStream" : "actionAnalyzeFollowUDPStream"))) {
        return named;
    }
    auto *menu = mw->findChild<QMenu *>(QStringLiteral("menuFollow"));
    if (!menu) {
        return nullptr;
    }
    const QString want = QLatin1String(tcp ? "TCP" : "UDP");
    for (QAction *a : menu->actions()) {
        QString text = a->text();
        text.remove(QLatin1Char('&'));
        if (text.split(QLatin1Char(' '), Qt::SkipEmptyParts).contains(want)) {
            return a;
        }
    }
    return nullptr;
}

bool WoaHost::triggerAction(const QString &objectName)
{
    QMainWindow *mw = mainWindow();
    if (!mw) {
        return false;
    }
    auto *a = mw->findChild<QAction *>(objectName);
    if (!a || !a->isEnabled()) {
        return false;
    }
    a->trigger();
    return true;
}

bool WoaHost::mark(const QJsonArray &frames, bool on)
{
    // No plugin interface marks packets: go to each one and toggle Wireshark's own "Mark"
    // action when its state differs from what is wanted. The action toggles, so the current
    // state is read from the frame data.
    QMainWindow *mw = mainWindow();
    if (!mw) {
        return false;
    }
    auto *a = mw->findChild<QAction *>("actionEditMarkSelected");
    if (!a) {
        return false;
    }
    bool all = true;
    for (const QJsonValue &v : frames) {
        unsigned n = static_cast<unsigned>(v.toDouble());
        if (n == 0) {
            continue;
        }
        plugin_if_goto_frame(n);
        QApplication::processEvents(QEventLoop::ExcludeUserInputEvents, 50);
        // The packet must be the selected one (a display filter can hide it: then it can't be
        // reached this way) before Wireshark's own toggle is used.
        unsigned now = static_cast<unsigned>(reinterpret_cast<intptr_t>(plugin_if_get_frame_data(read_number, nullptr)));
        if (now != n) {
            all = false;
            continue;
        }
        int state = static_cast<int>(reinterpret_cast<intptr_t>(plugin_if_get_frame_data(read_marked, nullptr)));
        bool isMarked = (state == 2);
        if (isMarked != on && a->isEnabled()) {
            a->trigger();
            QApplication::processEvents(QEventLoop::ExcludeUserInputEvents, 50);
            state = static_cast<int>(reinterpret_cast<intptr_t>(plugin_if_get_frame_data(read_marked, nullptr)));
            if ((state == 2) != on) {
                all = false;
            }
        }
    }
    return all;
}

bool WoaHost::openFile(const QString &path)
{
    QMainWindow *mw = mainWindow();
    if (!mw) {
        return false;
    }
    // MainWindow::openCaptureFile(QString cf_path, QString display_filter, unsigned int type, bool is_tempfile)
    bool ok = QMetaObject::invokeMethod(mw, "openCaptureFile", Qt::DirectConnection, Q_ARG(QString, path), Q_ARG(QString, QString()), Q_ARG(unsigned int, 0u), Q_ARG(bool, false));
    if (!ok) {
        ok = QMetaObject::invokeMethod(mw, "openCaptureFile", Qt::DirectConnection, Q_ARG(QString, path), Q_ARG(QString, QString()));
    }
    if (!ok) {
        ok = QMetaObject::invokeMethod(mw, "openCaptureFile", Qt::DirectConnection, Q_ARG(QString, path));
    }
    return ok;
}
