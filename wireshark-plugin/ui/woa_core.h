// SPDX-License-Identifier: GPL-2.0-or-later
// The Rust core's C interface (src/ffi.rs), as the panel calls it.
#pragma once

#include <QJsonObject>
#include <QString>

extern "C" {
struct woa_core;
typedef char *(*woa_host_fn)(void *user, const char *request);
woa_core *woa_core_new(woa_host_fn host, void *user);
void woa_core_free(woa_core *);
char *woa_core_poll(woa_core *);
char *woa_core_command(woa_core *, const char *json);
void woa_free(char *);
const char *woa_version(void);
}

/// A thin C++ wrapper: JSON in, JSON out.
class WoaCore {
public:
    explicit WoaCore(woa_host_fn host, void *user);
    ~WoaCore();
    QJsonObject poll();
    QJsonObject command(const QJsonObject &cmd);
    QJsonObject command(const QString &name);
    QJsonObject command(const QString &name, const QString &key, const QJsonValue &value);

private:
    woa_core *core_;
};
