# Build, install, remove

## In short, without building

If you already have the built files (in the `build/` folder after cmake, or in an archive
produced by the CI that contains `wire_orchestrator.so`, `wire_orchestrator_ui/` and
`install.sh`), this is enough:

```sh
cd <project or bundle folder>
./install.sh            # installs for your user and checks with tshark
```

then restart Wireshark. `./install.sh --remove` takes it away. The script does not ask for
the password and does not touch Wireshark.app: it writes only in your personal plugin folder.

## What gets installed

In Wireshark's personal plugin folder (never inside Wireshark.app):

```
~/.local/lib/wireshark/plugins/5-0/ui/              (macOS, Linux; Wireshark 5.0)
~/.local/lib/wireshark/plugins/4-6/epan/            (macOS, Linux; Wireshark 4.6)
%APPDATA%\Wireshark\plugins\5.0\ui\  or  \4.6\epan\  (Windows)
  wire_orchestrator.so|.dll                          the plugin (official API, no Qt)
  wire_orchestrator_ui/libwire_orchestrator_ui.*     the Qt panel with the Rust core inside
  wire_orchestrator_ui/wire-orchestrator-agent       the helper program (if it was built)
```

The agent's settings and log go in
`~/Library/Application Support/Wire Orchestrator Agent` (macOS), `%APPDATA%\Wire Orchestrator
Agent` (Windows), `~/.config/wire-orchestrator-agent` (Linux). The service keys live in the
keychain (macOS) or in `keys.json` with permissions 0600.

## Requirements to build

- Rust (cargo) 1.85 or newer.
- CMake 3.20+, a C/C++ compiler (Xcode CLT, MSVC, gcc/clang).
- The headers of the **same series** as the installed Wireshark. For 5.0, until there is a
  development package, the unpacked sources of that version are enough
  (`wireshark-5.0.x.tar.xz` from wireshark.org): only the headers are read, Wireshark is not
  built. For 4.6 (`ws_version.h` and `epan/`): on macOS `brew install wireshark` puts them in
  `/opt/homebrew/include/wireshark`; on Linux the `wireshark-dev` package; on Windows the
  `include` folder of Wireshark's development package.
- Qt 6, of a version **not newer** than the one the installed Wireshark is built with
  (4.6.10 → Qt 6.9.3; Wireshark 5.0.0 uses Qt 6.12.1, and the panel built with Qt 6.9.3 runs
  in it: tested).
  On macOS, in a virtual environment (Homebrew's Python refuses packages installed outside):
  `python3 -m venv .aqt-venv && .aqt-venv/bin/pip install aqtinstall && .aqt-venv/bin/python -m aqt install-qt mac desktop 6.9.3 --outputdir .qt`.
  The panel links to the frameworks inside Wireshark.app: Qt is needed only to build.
- GLib (`glib-2.0`), already present with Wireshark/Homebrew.

## Build

```sh
cargo build --release --no-default-features        # the core: target/release/libwire_orchestrator_core.a
cargo build --release                              # the helper program: target/release/wire-orchestrator-agent
cmake -S wireshark-plugin -B build \
      -DCMAKE_PREFIX_PATH="$PWD/.qt/6.9.3/macos" \
      -DWIRESHARK_INCLUDE_DIR=/opt/homebrew/include/wireshark \
      -DWIRESHARK_APP=/Applications/Wireshark.app
cmake --build build -j8
```

Result: `build/wire_orchestrator.so` and `build/wire_orchestrator_ui/libwire_orchestrator_ui.dylib`.

For **Wireshark 5.0** the cmake line becomes:

```sh
cmake -S wireshark-plugin -B build \
      -DCMAKE_PREFIX_PATH="$PWD/.qt/6.9.3/macos" \
      -DWIRESHARK_SOURCE_DIR=/path/to/wireshark-5.0.0 \
      -DWIRESHARK_APP=/Applications/Wireshark.app
```

With the 5.0 headers the plugin becomes a «UI» plugin (folder `5-0/ui`): only Wireshark's
window loads it, tshark does not see it. A plugin built for one series does not load in the
other.

Linux: `-DWIRESHARK_INCLUDE_DIR=/usr/include/wireshark`, the distribution's Qt in
`CMAKE_PREFIX_PATH`. Windows: Visual Studio generator, `-DCMAKE_PREFIX_PATH=C:\Qt\6.9.3\msvc2022_64`,
`-DWIRESHARK_INCLUDE_DIR=<wireshark-dev>\include`, `-DWIRESHARK_LINK_LIBS=<wireshark-dev>\lib\wireshark.lib;<...>\wsutil.lib`,
then `cmake --build build --config Release`.

The helper program (`cargo build --release`, with the preview window and the MCP server for
the installed agents) is built with the default features:
`target/release/wire-orchestrator-agent`. `cargo build --release --no-default-features` leaves
one too, lighter: it has the MCP server, `install`, `connect` and `check-agent`, but not the
preview window (which the Lua bridge and `--screenshot` need). This is why, in the order of
the commands above, the full one comes last. It is needed only for the installed agents
(Claude Code, Codex, OpenCode, Gemini CLI) and for the Lua bridge; services with a key and
models on the computer work without it too.

## Install

```sh
./install.sh            # macOS and Linux
.\install.ps1           # Windows (PowerShell)
```

The script looks for Wireshark in `/Applications`, in `~/Applications` and then in the PATH,
copies the two files and, if it is there, the helper program into the personal plugin folder
of the version found and, with 4.6, checks that `tshark -G plugins` lists `wire_orchestrator`
(with 5.0 you see it in Help › About Wireshark › Plugins). Restart Wireshark: the
**Wire Orchestrator Agent** menu appears (Show or hide the panel, New chat, Command history,
AI settings…, About), the «Assistant» panel on the right (⌘J) and the `>_` line at the
bottom. If you see the line but not the panel, click the star on the right of the command
line.

The panel speaks English or Italian: it follows the language Wireshark runs in, and you can
choose it in Preferences › Assistant › Assistant controls › Language.

For a trial without touching your own profile: `./install.sh --dest /tmp/trial/.local/lib/wireshark/plugins/4-6/epan`
and `HOME=/tmp/trial /Applications/Wireshark.app/Contents/MacOS/Wireshark` (this is what
`checks/wireshark/run-isolated.sh` does).

## Without a native plugin: the Lua bridge

Where a native plugin cannot be installed, `./install.sh --lua` (`.\install.ps1 -Lua`) copies
only `wireshark/wire_orchestrator.lua` into the Lua plugin folder and writes beside it
`agent_path.txt` with the path of the helper program. In Wireshark the entry
Tools › Wire Orchestrator Agent appears, which opens the agent in a window beside it: in this
mode filters and marks are not applied by themselves to Wireshark's window.

## Remove

```sh
./install.sh --remove
.\install.ps1 -Remove
```

It takes the plugin, the helper program and the Lua bridge out of the plugin folder. The
agent's settings (and the keys in the keychain, entry «Wire Orchestrator Agent») stay until
you delete them yourself.

## Connecting an installed agent (Claude Code, Codex, OpenCode, Gemini CLI)

The panel finds them by itself if they are in the PATH; the tools reach them as the MCP
server «wire» (`wire-orchestrator-agent mcp`), which talks to the core inside Wireshark on
the local port. Port and session secret are written in `window.port` (permissions 0600) in
the settings folder: whoever does not have the secret is refused. The helper program is
looked for in this order: the `WIRE_AGENT_HELPER` variable, beside the panel (where
`install.sh` puts it), the PATH. If it is missing, the panel says so when connecting the
agent.

An agent started outside the panel (for example Claude Code from the terminal with the MCP
server «wire» configured by hand) can read freely; for filters, marks, captures, open and
save the permissions chosen in the panel apply, and with «Ask» the card «From another agent»
appears.
