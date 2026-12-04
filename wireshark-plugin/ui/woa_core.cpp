// SPDX-License-Identifier: GPL-2.0-or-later
#include "woa_core.h"

#include <QJsonDocument>

WoaCore::WoaCore(woa_host_fn host, void *user) : core_(woa_core_new(host, user)) {}

WoaCore::~WoaCore()
{
    if (core_) {
        woa_core_free(core_);
    }
}

QJsonObject WoaCore::poll()
{
    if (!core_) {
        return {};
    }
    char *s = woa_core_poll(core_);
    if (!s) {
        return {};
    }
    QJsonObject o = QJsonDocument::fromJson(QByteArray(s)).object();
    woa_free(s);
    return o;
}

QJsonObject WoaCore::command(const QJsonObject &cmd)
{
    if (!core_) {
        return {};
    }
    QByteArray text = QJsonDocument(cmd).toJson(QJsonDocument::Compact);
    char *s = woa_core_command(core_, text.constData());
    if (!s) {
        return {};
    }
    QJsonObject o = QJsonDocument::fromJson(QByteArray(s)).object();
    woa_free(s);
    return o;
}

QJsonObject WoaCore::command(const QString &name)
{
    return command(QJsonObject{{"cmd", name}});
}

QJsonObject WoaCore::command(const QString &name, const QString &key, const QJsonValue &value)
{
    return command(QJsonObject{{"cmd", name}, {key, value}});
}
