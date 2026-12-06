/* Wire Orchestrator Agent — the Wireshark plugin (the part Wireshark loads).
 *
 * Written against Wireshark's public plugin interface (plugin_version, plugin_want_major/minor,
 * plugin_register, plugin_describe; plugin_if.h for the menu). It links nothing of Qt: it loads
 * the panel library beside it — wire_orchestrator_ui/ — which adds the agent's panel to
 * Wireshark's main window.
 *
 * Two Wireshark series, chosen by the headers it is built against:
 *  - 5.0 and later: a "UI" plugin (uiqt_register_plugin, folder plugins/<series>/ui). Only the
 *    Wireshark GUI loads UI plugins, and the menu interface lives in its own GUI library, so
 *    tshark never sees this plugin.
 *  - 4.6: an "epan" plugin (folder plugins/4-6/epan), which tshark loads too: there it stays
 *    quiet, and loads the panel only when Qt is already in the process.
 *
 * SPDX-License-Identifier: GPL-2.0-or-later
 */

/* dladdr and Dl_info are GNU extensions in glibc: asked for before any header is read. */
#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif

#include "config.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <wireshark.h>
#include <epan/packet.h>
#include <epan/proto.h>
#if WIRESHARK_VERSION_MAJOR >= 5
#include <plugin_if.h>   /* <include>/wireshark/uiqt in an installed Wireshark 5 */
#include <uiqt_plugin.h>
#define WOA_UI_PLUGIN 1
#else
#include <epan/plugin_if.h>
#endif
#include <wsutil/plugins.h>
#include <wsutil/filesystem.h>

#ifdef _WIN32
#include <windows.h>
#else
#include <dlfcn.h>
#endif

#ifndef WOA_VERSION
#define WOA_VERSION "1.0.3"
#endif

WS_DLL_PUBLIC_DEF const char plugin_version[] = WOA_VERSION;
WS_DLL_PUBLIC_DEF const int plugin_want_major = WIRESHARK_VERSION_MAJOR;
WS_DLL_PUBLIC_DEF const int plugin_want_minor = WIRESHARK_VERSION_MINOR;

WS_DLL_PUBLIC void plugin_register(void);
WS_DLL_PUBLIC uint32_t plugin_describe(void);

static int proto_woa = -1;

/* The panel library's entry points, resolved when it loads. */
typedef int (*woa_ui_start_fn)(const char *plugin_dir, const char *version);
typedef void (*woa_ui_menu_fn)(const char *what);
typedef int (*woa_ui_english_fn)(void);

static woa_ui_menu_fn ui_menu = NULL;

/* Where this plugin file lives (Wireshark's personal or global plugin folder). */
static char *plugin_folder(void)
{
#ifdef _WIN32
    char buf[MAX_PATH];
    HMODULE h = NULL;
    if (GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, (LPCSTR)&plugin_folder, &h) && GetModuleFileNameA(h, buf, MAX_PATH)) {
        char *slash = strrchr(buf, '\\');
        if (slash) {
            *slash = 0;
            return g_strdup(buf);
        }
    }
    return NULL;
#else
    Dl_info info;
    if (dladdr((void *)&plugin_folder, &info) && info.dli_fname) {
        return g_path_get_dirname(info.dli_fname);
    }
    return NULL;
#endif
}

#ifndef WOA_UI_PLUGIN
/* Whether Qt's widgets library is already loaded in this process (the GUI), without loading it. */
static bool gui_qt_loaded(void)
{
#ifdef _WIN32
    return GetModuleHandleA("Qt6Widgets.dll") != NULL;
#elif defined(__APPLE__)
    /* QApplication::exec(), exported by QtWidgets: visible in the whole process when the GUI
     * links it (tshark doesn't). */
    if (dlsym(RTLD_DEFAULT, "_ZN12QApplication4execEv")) {
        return true;
    }
    void *h = dlopen("@rpath/QtWidgets.framework/Versions/A/QtWidgets", RTLD_NOLOAD | RTLD_LAZY);
    if (h) {
        dlclose(h);
        return true;
    }
    h = dlopen("QtWidgets.framework/Versions/A/QtWidgets", RTLD_NOLOAD | RTLD_LAZY);
    if (h) {
        dlclose(h);
        return true;
    }
    return false;
#else
    if (dlsym(RTLD_DEFAULT, "_ZN12QApplication4execEv")) {
        return true;
    }
    void *h = dlopen("libQt6Widgets.so.6", RTLD_NOLOAD | RTLD_LAZY);
    if (h) {
        dlclose(h);
        return true;
    }
    return false;
#endif
}
#endif /* !WOA_UI_PLUGIN */

static void *load_ui(const char *dir)
{
#ifdef _WIN32
    char *path = g_build_filename(dir, "wire_orchestrator_ui", "wire_orchestrator_ui.dll", NULL);
    HMODULE h = LoadLibraryA(path);
    g_free(path);
    return (void *)h;
#elif defined(__APPLE__)
    char *path = g_build_filename(dir, "wire_orchestrator_ui", "libwire_orchestrator_ui.dylib", NULL);
    void *h = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (!h) {
        ws_warning("Wire Orchestrator Agent: cannot load the panel %s: %s", path, dlerror());
    }
    g_free(path);
    return h;
#else
    char *path = g_build_filename(dir, "wire_orchestrator_ui", "libwire_orchestrator_ui.so", NULL);
    void *h = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (!h) {
        ws_warning("Wire Orchestrator Agent: cannot load the panel %s: %s", path, dlerror());
    }
    g_free(path);
    return h;
#endif
}

static void *ui_symbol(void *lib, const char *name)
{
#ifdef _WIN32
    return (void *)GetProcAddress((HMODULE)lib, name);
#else
    return dlsym(lib, name);
#endif
}

/* The menu entries (official ext_menubar interface): each hands its action to the panel. */
static void menu_cb(ext_menubar_gui_type gui_type _U_, void *gui_data _U_, void *user_data)
{
    if (ui_menu) {
        ui_menu((const char *)user_data);
    }
}

/* Runs after the plugin was loaded — when Wireshark registers its protocols (4.6, proto_init) or
 * its UI modules (5.0, uiqt_plugin_init): the protocol (the menu needs one), then the panel. */
static void register_woa(void)
{
    proto_woa = proto_register_protocol("Wire Orchestrator Agent", "WireOrchestrator", "wire_orchestrator");

#ifndef WOA_UI_PLUGIN
    if (!gui_qt_loaded()) {
        /* tshark, rawshark and the other tools: nothing to show. */
        return;
    }
#endif
    char *dir = plugin_folder();
    if (!dir) {
        return;
    }
    /* English unless the panel says the person reads Italian. */
    bool en = true;
    void *lib = load_ui(dir);
    if (lib) {
        woa_ui_start_fn start = (woa_ui_start_fn)ui_symbol(lib, "woa_ui_start");
        woa_ui_english_fn english = (woa_ui_english_fn)ui_symbol(lib, "woa_ui_english");
        ui_menu = (woa_ui_menu_fn)ui_symbol(lib, "woa_ui_menu");
        if (start) {
            start(dir, WOA_VERSION);
        }
        if (english) {
            en = english() != 0;
        }
    }
    g_free(dir);

    ext_menu_t *menu = ext_menubar_register_menu(proto_woa, "Wire Orchestrator Agent", true);
    ext_menubar_add_entry(menu, en ? "Show or hide the panel" : "Mostra o nascondi il pannello", en ? "The agent's panel to the right of the packets (⌘J)" : "Il pannello dell'agente a destra dei pacchetti (⌘J)", menu_cb, (void *)"toggle");
    ext_menubar_add_entry(menu, en ? "New chat" : "Nuova chat", en ? "Forgets the conversation" : "Dimentica la conversazione", menu_cb, (void *)"new");
    ext_menubar_add_entry(menu, en ? "Command history" : "Cronologia comandi", en ? "The conversation above the command line" : "La conversazione sopra la riga di comando", menu_cb, (void *)"history");
    ext_menubar_add_separator(menu);
    ext_menubar_add_entry(menu, en ? "AI settings…" : "Impostazioni IA…", en ? "Agents, permissions, Wireshark" : "Agenti, permessi, Wireshark", menu_cb, (void *)"settings");
    ext_menubar_add_entry(menu, en ? "About" : "Informazioni", en ? "Version and where the files are" : "Versione e dove sono i file", menu_cb, (void *)"about");
}

#ifdef WOA_UI_PLUGIN
void plugin_register(void)
{
    static qtui_plugin plug;
    plug.register_qtui_module = register_woa;
    uiqt_register_plugin(&plug);
}

uint32_t plugin_describe(void)
{
    return WS_PLUGIN_DESC_UI;
}
#else
static void handoff_woa(void)
{
    /* Nothing to dissect: the protocol only names the plugin and its menu. */
}

void plugin_register(void)
{
    static proto_plugin plug;
    plug.register_protoinfo = register_woa;
    plug.register_handoff = handoff_woa;
    proto_register_plugin(&plug);
}

uint32_t plugin_describe(void)
{
    return WS_PLUGIN_DESC_DISSECTOR;
}
#endif
