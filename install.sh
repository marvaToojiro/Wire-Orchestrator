#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-or-later
# Wire Orchestrator Agent — install (or remove) the Wireshark plugin for the current user.
#
#   ./install.sh                  installs into Wireshark's personal plugin folder
#                                 (plugins/5-0/ui for Wireshark 5.0, plugins/4-6/epan for 4.6)
#   ./install.sh --lua            installs the Lua bridge instead (no native plugin: a window beside Wireshark)
#   ./install.sh --rimuovi        removes everything this script installs
#   ./install.sh --dest <folder>  installs into another folder (for example a throw-away HOME)
#
# The plugin is two files built by `cmake --build build` (see docs/INSTALLAZIONE.md):
#   wire_orchestrator.so                               the plugin Wireshark loads
#   wire_orchestrator_ui/libwire_orchestrator_ui.*     the panel (Qt) with the Rust core
# and, when it was built (`cargo build --release`), the helper program an installed agent
# (Claude Code, Codex…) starts to reach the tools:
#   wire_orchestrator_ui/wire-orchestrator-agent
# Only the personal plugin folder is touched; Wireshark itself never is.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
# Where the two built files are: BUILD_DIR, then build/ (after cmake), then dist/ (a ready-made
# bundle), then the script's own folder (the bundle copied anywhere).
build=""
for c in "${BUILD_DIR:-}" "$here/build" "$here/dist" "$here"; do
  if [ -n "$c" ] && [ -f "$c/wire_orchestrator.so" ]; then build="$c"; break; fi
done
[ -n "$build" ] || build="$here/build"
# The helper program: beside the built files, or where cargo leaves it.
helper=""
for c in "$build/wire_orchestrator_ui/wire-orchestrator-agent" "$build/wire-orchestrator-agent" "$here/target/release/wire-orchestrator-agent" "$here/wire-orchestrator-agent"; do
  if [ -x "$c" ]; then helper="$c"; break; fi
done

tshark=""
case "$(uname -s)" in
  Darwin)
    ui_lib="libwire_orchestrator_ui.dylib"
    for c in "/Applications/Wireshark.app/Contents/MacOS/tshark" "$HOME/Applications/Wireshark.app/Contents/MacOS/tshark"; do
      if [ -x "$c" ]; then tshark="$c"; break; fi
    done ;;
  *) ui_lib="libwire_orchestrator_ui.so" ;;
esac
[ -n "$tshark" ] || tshark="$(command -v tshark || true)"

version=""
if [ -n "$tshark" ] && [ -x "$tshark" ]; then
  version="$("$tshark" --version 2>/dev/null | head -1 | sed -E 's/.*TShark \(Wireshark\) ([0-9]+)\.([0-9]+).*/\1-\2/')"
fi
if [ -z "$version" ]; then
  echo "Wireshark non trovato: installa Wireshark 4.6 (https://www.wireshark.org) e riprova." >&2
  exit 1
fi

# Wireshark 5 loads this plugin as a "UI" plugin (folder ui, the GUI only); 4.6 as an "epan"
# plugin (which tshark lists too).
case "$version" in
  [0-4]-*) kind="epan" ;;
  *) kind="ui" ;;
esac
default_dest="${HOME}/.local/lib/wireshark/plugins/${version}/${kind}"
dest="$default_dest"
remove=no
lua=no
while [ $# -gt 0 ]; do
  case "$1" in
    --rimuovi|--remove|--uninstall) remove=yes ;;
    --lua) lua=yes ;;
    --dest) shift; dest="$1" ;;
    -h|--help) sed -n '3,17p' "$0"; exit 0 ;;
    *) echo "opzione sconosciuta: $1" >&2; exit 2 ;;
  esac
  shift
done
# Lua plugins live two folders up (…/plugins), whatever the Wireshark series.
lua_dest="$(dirname "$(dirname "$dest")")"

if [ "$remove" = yes ]; then
  rm -f "$dest/wire_orchestrator.so" "$dest/wire_orchestrator_ui/$ui_lib" "$dest/wire_orchestrator_ui/wire-orchestrator-agent"
  rmdir "$dest/wire_orchestrator_ui" 2>/dev/null || true
  rm -f "$lua_dest/wire_orchestrator.lua" "$lua_dest/agent_path.txt"
  echo "Rimosso da $dest. Le impostazioni dell'agente restano in:"
  case "$(uname -s)" in
    Darwin) echo "  ~/Library/Application Support/Wire Orchestrator Agent" ;;
    *) echo "  ~/.config/wire-orchestrator-agent" ;;
  esac
  exit 0
fi

if [ "$lua" = yes ]; then
  if [ -z "$helper" ]; then
    echo "Il ponte Lua apre il programma di aiuto, che non è ancora compilato: esegui prima «cargo build --release»." >&2
    exit 1
  fi
  mkdir -p "$lua_dest"
  cp "$here/wireshark/wire_orchestrator.lua" "$lua_dest/"
  printf '%s\n' "$helper" > "$lua_dest/agent_path.txt"
  echo "Ponte Lua installato in $lua_dest (programma di aiuto: $helper)."
  echo "Riavvia Wireshark: Strumenti › Wire Orchestrator Agent apre l'agente in una finestra accanto."
  exit 0
fi

if [ ! -f "$build/wire_orchestrator.so" ] || [ ! -f "$build/wire_orchestrator_ui/$ui_lib" ]; then
  echo "Plugin non ancora compilato: segui docs/INSTALLAZIONE.md (cargo build --release --no-default-features, poi cmake)." >&2
  exit 1
fi
mkdir -p "$dest/wire_orchestrator_ui"
# Remove before copying: written over the old files in place, macOS keeps the old signature of
# a library it has already loaded and kills Wireshark at the next start («Code Signature Invalid»).
rm -f "$dest/wire_orchestrator.so" "$dest/wire_orchestrator_ui/$ui_lib" "$dest/wire_orchestrator_ui/wire-orchestrator-agent"
cp "$build/wire_orchestrator.so" "$dest/"
cp "$build/wire_orchestrator_ui/$ui_lib" "$dest/wire_orchestrator_ui/"
echo "Installato in $dest"
if [ -n "$helper" ]; then
  cp "$helper" "$dest/wire_orchestrator_ui/wire-orchestrator-agent"
  echo "Programma di aiuto copiato accanto al pannello (serve agli agenti installati: Claude Code, Codex, OpenCode, Gemini CLI)."
  echo "Per collegare a Wireshark una sessione di un altro agente: \"$dest/wire_orchestrator_ui/wire-orchestrator-agent\" collega"
else
  echo "Nota: il programma di aiuto non è compilato («cargo build --release»): gli agenti con chiave e i modelli sul computer funzionano, gli agenti installati no."
fi
echo "Riavvia Wireshark: il pannello «Assistente» compare a destra dei pacchetti. Se non lo vedi, clicca la stella a destra nella riga di comando in basso (oppure ⌘J / Ctrl+J)."
if [ "$kind" = ui ]; then
  echo "Con Wireshark $(echo "$version" | tr - .) il plugin è caricato solo dalla finestra di Wireshark (cartella «ui»): tshark non lo elenca. Lo trovi in Aiuto › Informazioni su Wireshark › Plugin."
elif "$tshark" -G plugins 2>&1 | grep -q "$dest/wire_orchestrator.so"; then
  echo "tshark riconosce il plugin."
elif [ "$dest" != "$default_dest" ]; then
  echo "Installato fuori dalla cartella personale: per provarlo avvia Wireshark con HOME sulla cartella scelta."
else
  echo "Attenzione: tshark non elenca il plugin (controlla la versione di Wireshark: il plugin è per la ${version})." >&2
fi
