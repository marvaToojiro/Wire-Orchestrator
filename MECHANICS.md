# Mechanics of Wire Orchestrator Agent

Values that govern behaviour and look, with the place in the code that sets them;
«Wireshark» = headers and tests on Wireshark 5.0.0 and 4.6.10.

## Panel

| Mechanic | Value | Source |
|---|---|---|
| Initial width of the dock | 360 px (min 330, max 560 in the preview) | `src/dock.rs`, `src/state.rs` |
| Show/hide shortcut | ⌘J (Ctrl+J) | `src/dock.rs`, `src/state.rs` |
| New chat | ⌘⇧L, with a confirmation if the conversation is not empty | `src/dock.rs`, `src/state.rs` |
| Panel refresh | every 250 ms (poll of the core); the transcript is redrawn only when its fingerprint changes | choice: equal to the repaint of the egui preview |
| Language | `language` preference: `it`, `en` or empty (the language Wireshark or the system runs in; English when it is neither) | `src/lang.rs`, `src/state.rs` |
| Permissions | `ask` (Ask) / `wire` (Changes) / `all` (All); default Ask | `src/dock.rs`, `src/state.rs` |
| Tools that ask with «Changes» | only the non-`wire_*` ones (commands of the installed agent) | `src/dock.rs`, `src/state.rs` |
| Undo | one snapshot per message (file/capture, filter, marks and comments, selection), one step | `src/dock.rs`, `src/state.rs` |
| Queue | Enter → queued; ⌘Enter → stops and sends now | `src/dock.rs`, `src/state.rs` |
| Steps per turn | 0 = the engine's default (`api::DEFAULT_STEPS`); 1..200 | `src/dock.rs`, `src/state.rs` |
| Reasoning | collapsed by default | `src/dock.rs`, `src/state.rs` |

## Tools (core on tshark)

| Mechanic | Value | Source |
|---|---|---|
| Tools | 21 `wire_*` + `team` + `plan` | `src/tools.rs`, `src/kit.rs` |
| Sub agents | 6 read-only, with the 13 reading tools | `src/tools.rs`, `src/kit.rs` |
| Skills | 34, files `skills/<name>/SKILL.md` embedded at build time; in the instructions only the list, the text with `wire_skill` | `build.rs`, `src/kit.rs` |
| `wire_fields` | from 1 to 8 fields, default 100 rows, maximum 1000; `group` counts the combinations | `src/tools.rs` |
| `wire_stats` | 22 tshark statistics, closed list | `src/tools.rs` (`STATS`) |
| Filters of `wire_packets`, `wire_fields`, `wire_io` | tshark in two passes (`-2`), like Wireshark's window | `src/tshark.rs` |
| MCP server | tools, skills as resources `wire://skill/<name>`, commands as prompts; on its own if Wireshark is closed | `src/bridge.rs` |
| `wire_packets` | default 60 rows, maximum 500 | `src/tools.rs`, `src/kit.rs` |
| `wire_follow_stream` | maximum 16 000 bytes by default | `src/tools.rs`, `src/kit.rs` |
| `wire_wait` | at most 60 s | `src/tools.rs`, `src/kit.rs` |
| Fields read from tshark | `-T fields` with separators `\u{1f}`/`\u{1e}`; tree with `-T pdml`; bytes with `-T json -x` | Wireshark: `tshark -G`/man |
| Hiding of secrets | Authorization, Cookie, Set-Cookie, PASS/AUTH/LOGIN lines, keys password/passwd/pwd/secret/token/api_key (also inside a name) in forms, JSON and addresses; shown as «[hidden]» | security choice (`src/redact.rs`) |
| Data fencing | output of `wire_packet` and `wire_follow_stream` between «⟦packet data⟧» and «⟦end of data⟧» | security choice (`src/tools.rs`) |
| Maximum time of tshark, dumpcap, editcap | 180 s (`WIRE_TSHARK_TIMEOUT_S`), output up to 512 MB | `src/tshark.rs` |
| Local port | 127.0.0.1, session secret in `window.port` (0600); approval from the panel within 100 s | `src/bridge.rs`, `src/state.rs` |

## Wireshark (plugin)

| Mechanic | Value | Source |
|---|---|---|
| Wireshark series | 5.0 («UI» plugin, `uiqt_register_plugin`, folder `5-0/ui`) and 4.6 («epan» plugin, folder `4-6/epan`); `plugin_want_major/minor` from the headers | Wireshark `ws_version.h`, `tshark -G folders` |
| Plugin type | dissector (`WS_PLUGIN_DESC_DISSECTOR`), protocol `wire_orchestrator` | Wireshark `wsutil/plugins.h`, verified with `tshark -G plugins` |
| Recognising the GUI | `dlsym(RTLD_DEFAULT, "_ZN12QApplication4execEv")` (macOS/Linux), `GetModuleHandle("Qt6Widgets.dll")` (Windows) | choice; verified: tshark stays silent, the GUI loads the panel |
| The panel's Qt | 6.9.3, the one inside Wireshark.app (`@executable_path/../Frameworks`) | Wireshark `otool -L Wireshark` |
| Window state | `plugin_if_get_ws_info` (file, count, frame), `plugin_if_get_capture_file` (filter, marked, shown) | Wireshark `epan/plugin_if.h`, `cfile.h` |
| Filter / go to | `plugin_if_apply_filter(filter, true)`, `plugin_if_goto_frame(n)` | Wireshark `plugin_if.h` |
| Mark / capture / statistics / streams / save | actions `actionEditMarkSelected`, `actionCaptureStart/Stop`, `actionStatisticsConversations/Endpoints/ProtocolHierarchy/IOGraph/ResolvedAddresses`, `actionAnalyzeExpertInfo`, `actionAnalyzeFollowTCPStream/UDPStream`, `actionFileSaveAs`; opening with the slot `openCaptureFile` | Wireshark: names in the `QMainWindow` of 4.6.10 (not a stable API, see FEASIBILITY) |
| The core's port | TCP on 127.0.0.1, free port, written in `window.port` in the settings folder | `src/bridge.rs` |

## Style (the panel's palette and type)

| Mechanic | Value | Source |
|---|---|---|
| Panel / card / field background | #1e2128 / #272b34 / #1c1f26 | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Border / rule | #3f4552 / #353b47 | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Text / dim / faint | #dee2e8 / #b4bbc8 / #949ba8 | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Accent / soft accent / selected text | #3a88ee / #2a466e / #9cc7f5 | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Success / error / warning | #8fdb9a (#2c4a33) / #f06460 (#6e3236) / #ecaa46 | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Type | IBM Plex Sans 400/500/600; Plex Mono for code; messages 13 pt, labels 12.5 pt, captions 11.5 pt, small 11 pt | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Command line | canvas #22282f, bar #363f4d border #555f70 26 px high, width 60 % (360..760), prompt `>_` mono 12.5 pt, hint #878d96 | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Send button | circle Ø30 px accent, arrow; «stop» square 9 px | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Tool status mark | Ø15 px: empty circle, spinning arc (40 ms), green tick, red × | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
