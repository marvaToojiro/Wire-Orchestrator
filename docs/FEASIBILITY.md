# Feasibility: how to put the agent inside Wireshark

Goal: the panel and the orchestrator's functions **inside Wireshark's official window**, as an
installable plugin, on macOS, Windows and Linux.

## Versions considered

| | Version | Where |
|---|---|---|
| Wireshark (app) | 4.6.10, Qt 6.9.3, Lua 5.4.7 | `/Applications/Wireshark.app` |
| tshark (Homebrew) | 4.6.10, Lua 5.5.1 | `/opt/homebrew/bin/tshark`, headers in `/opt/homebrew/include/wireshark` |
| Plugin API | `plugin_version`, `plugin_want_major/minor`, `plugin_register`, `plugin_describe` (4.6: registration through `proto_register_plugin`) | `wsutil/plugins.h`, `epan/proto.h` |
| Bridge to the GUI | `epan/plugin_if.h`: `ext_menubar_*`, `ext_toolbar_*`, `plugin_if_apply_filter`, `plugin_if_goto_frame`, `plugin_if_get_ws_info`, `plugin_if_get_frame_data`, `plugin_if_get_capture_file` | same |

## The possible routes

| Route | Panel inside Wireshark? | Filter / go to / mark | Capture, statistics | Stability | Outcome |
|---|---|---|---|---|---|
| **A. Lua plugin** | No (only TextWindow and dialogs) | filter yes; go to / mark no | Dumper yes; no timers, no path of the open file | official API, stable | Discarded as the main solution (`wireshark/wire_orchestrator.lua` stays as a minimal bridge) |
| **B. epan plugin in C + ext_toolbar** | No: the official toolbar has only buttons, boxes, strings, selectors | yes (plugin_if) | only through menus | official API | Not enough for the chat |
| **C. Companion program** | No (separate window) | through Lua / socket | yes (tshark, dumpcap) | stable | Discarded by the person: it is not «inside Wireshark» |
| **D. epan plugin in C that, in the GUI, loads a Qt library** | **Yes**: `QDockWidget` in Wireshark's `QMainWindow` + bar at the bottom | filter and go to: plugin_if; mark: action `actionEditMarkSelected`; file: slot `openCaptureFile` | capture: `actionCaptureStart/Stop`; statistics: `actionStatistics*`, `actionAnalyzeExpertInfo`; streams: `actionAnalyzeFollow*` | the Qt part rests on internal names of the window (not a stable API): verified on 4.6.10 | **Chosen** |

### Why D is workable

- The plugin (`wire_orchestrator.so`) is a normal dissector plugin written only with the
  public API: it does not link Qt and, in tshark, it registers the protocol and stays silent
  (verified: `tshark -G plugins` lists it, no extra line on stderr).
- In the GUI the plugin notices that Qt is loaded in the process (`dlsym` of
  `QApplication::exec`) and loads `wire_orchestrator_ui/libwire_orchestrator_ui.dylib`, which
  links to the Qt frameworks **of the app itself** (`@executable_path/../Frameworks`): no
  second copy of Qt, same version by construction. This is why it is built against the same
  Qt 6.9.3 Wireshark 4.6.10 is built with (downloaded with `aqtinstall`, not Homebrew's, which
  is newer).
- The library waits for the main window, adds the «Assistant» dock on the right and the
  command line as a toolbar at the bottom; the Rust core (same code as the preview) is inside
  the library as a `staticlib` with a C interface (JSON).
- The agent's tools read the open capture with tshark/editcap/dumpcap (Wireshark's engine) on
  the file Wireshark says it has open (`plugin_if_get_ws_info`).

### Known limits (documented, not hidden)

1. Internal names (`actionEditMarkSelected`, `actionCaptureStart`, `openCaptureFile`…): if a
   future version changes them, those actions stop working; the rest (menu, filter, go to)
   stays on the official API. The matrix in `docs/VERIFICATION.md` says on which versions it
   is tested.
2. The plugin must be rebuilt for each Wireshark series (4.6 → folder `4-6/epan`, 5.0 →
   `5-0/ui`); `plugin_want_major/minor` make the others refuse it. Since 5.0 the interface
   for plugins (`plugin_if.h`) is in a library of the window only, and the plugin is of the
   «UI» kind.
3. Marking a packet uses the selection: a packet hidden by the current filter cannot be
   marked until it is visible again (the core marks it anyway in its own record and proposes
   it when saving).
4. Live capture inside Wireshark starts with the interface chosen in Wireshark; the core's
   capture with dumpcap stays available for the preview and the MCP server.
5. Windows and Linux: the same architecture (DLL / .so, `GetModuleHandle("Qt6Widgets.dll")`
   or `dlsym`), but here only macOS arm64 could be built and tested.

## Platforms

| Platform | Built | Tested | Notes |
|---|---|---|---|
| macOS 26 arm64, Wireshark 4.6.10 | yes | yes (tshark and GUI, isolated HOME) | Qt 6.9.3 through aqtinstall |
| Windows x86_64 | no (CMake ready: `.dll`, `install.ps1`) | no | needs Wireshark 4.6 + Qt 6.9.3 msvc and Visual Studio |
| Linux x86_64 | no (CMake ready: `.so`, `install.sh`) | no | needs `wireshark-dev` 4.6 and Qt 6 of the same series as the distribution |
