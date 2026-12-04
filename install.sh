#!/bin/sh
# Wire Orchestrator Agent — install (or remove) the Wireshark plugin for the current user.
#
#   ./install.sh                  installs into Wireshark's personal plugin folder
#   ./install.sh --rimuovi        removes it from there
#   ./install.sh --dest <folder>  installs into another folder (for example a throw-away HOME)
#
# The plugin is two files built by `cmake --build build` (see docs/INSTALLAZIONE.md):
#   wire_orchestrator.so                               the plugin Wireshark loads
#   wire_orchestrator_ui/libwire_orchestrator_ui.*     the panel (Qt) with the Rust core
# Only the personal plugin folder is touched; Wireshark.app itself never is.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
# Where the two built files are: BUILD_DIR, then build/ (after cmake), then dist/ (a ready-made
# bundle), then the script's own folder (the bundle copied anywhere).
build=""
for c in "${BUILD_DIR:-}" "$here/build" "$here/dist" "$here"; do
  if [ -n "$c" ] && [ -f "$c/wire_orchestrator.so" ]; then build="$c"; break; fi
done
[ -n "$build" ] || build="$here/build"

case "$(uname -s)" in
  Darwin) ui_lib="libwire_orchestrator_ui.dylib"; tshark="/Applications/Wireshark.app/Contents/MacOS/tshark" ;;
  *) ui_lib="libwire_orchestrator_ui.so"; tshark="$(command -v tshark || true)" ;;
esac

version=""
if [ -n "$tshark" ] && [ -x "$tshark" ]; then
  version="$("$tshark" --version 2>/dev/null | head -1 | sed -E 's/.*TShark \(Wireshark\) ([0-9]+)\.([0-9]+).*/\1-\2/')"
fi
if [ -z "$version" ]; then
  echo "Wireshark non trovato: installa Wireshark 4.6 (https://www.wireshark.org) e riprova." >&2
  exit 1
fi

dest="${HOME}/.local/lib/wireshark/plugins/${version}/epan"
remove=no
while [ $# -gt 0 ]; do
  case "$1" in
    --rimuovi|--remove|--uninstall) remove=yes ;;
    --dest) shift; dest="$1" ;;
    -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
    *) echo "opzione sconosciuta: $1" >&2; exit 2 ;;
  esac
  shift
done

if [ "$remove" = yes ]; then
  rm -f "$dest/wire_orchestrator.so" "$dest/wire_orchestrator_ui/$ui_lib"
  rmdir "$dest/wire_orchestrator_ui" 2>/dev/null || true
  echo "Rimosso da $dest. Le impostazioni dell'agente restano in:"
  case "$(uname -s)" in
    Darwin) echo "  ~/Library/Application Support/Wire Orchestrator Agent" ;;
    *) echo "  ~/.config/wire-orchestrator-agent" ;;
  esac
  exit 0
fi

if [ ! -f "$build/wire_orchestrator.so" ] || [ ! -f "$build/wire_orchestrator_ui/$ui_lib" ]; then
  echo "Plugin non ancora compilato: segui docs/INSTALLAZIONE.md (cargo build --release --no-default-features, poi cmake)." >&2
  exit 1
fi
mkdir -p "$dest/wire_orchestrator_ui"
cp "$build/wire_orchestrator.so" "$dest/"
cp "$build/wire_orchestrator_ui/$ui_lib" "$dest/wire_orchestrator_ui/"
echo "Installato in $dest"
echo "Riavvia Wireshark: il pannello «Assistente» compare a destra dei pacchetti (menu Wire Orchestrator Agent, ⌘J)."
if "$tshark" -G plugins 2>&1 | grep -q wire_orchestrator; then
  echo "tshark riconosce il plugin."
else
  echo "Attenzione: tshark non elenca il plugin (controlla la versione di Wireshark: il plugin è per la ${version})." >&2
fi
