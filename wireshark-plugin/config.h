// SPDX-License-Identifier: GPL-2.0-or-later
/* The plugin is built outside Wireshark's own tree: this stands in for its generated config.h
 * (the installed headers carry everything else). */
#pragma once

#include <ws_version.h>

#ifndef HAVE_PLUGINS
#define HAVE_PLUGINS 1
#endif
