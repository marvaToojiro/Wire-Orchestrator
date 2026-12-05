#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-or-later
# Like run-isolated.sh, but a helper in the background drives the agent's core inside this very
# Wireshark after it has started (filter, marks, a packet), so a picture of the window shows the
# tools' rows in the panel. Everything the helper answers goes to driven.log beside this script.
# Usage: run-driven.sh <home> [capture]
HOME="${1:-/tmp/woa-test/home}"
export HOME
export WIRE_AGENT_HOME="$HOME/wire-agent"
export WIRESHARK_CONFIG_DIR="$HOME/.config/wireshark"
mkdir -p "$WIRE_AGENT_HOME" "$WIRESHARK_CONFIG_DIR"
printf 'gui.update.enabled: FALSE\ngui.welcome_page.show_recent: FALSE\n' > "$WIRESHARK_CONFIG_DIR/preferences"
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="$(cd "$HERE/../.." && pwd)"
HELPER="$APP/target/debug/wire-orchestrator-agent"
PORT="$WIRE_AGENT_HOME/window.port"
STAMP="$WIRE_AGENT_HOME/.driven"
touch "$STAMP"
(
  sleep 1
  i=0
  while [ $i -lt 40 ]; do
    if [ -f "$PORT" ] && [ "$PORT" -nt "$STAMP" ]; then break; fi
    sleep 1; i=$((i+1))
  done
  sleep 12
  call() { printf '{"jsonrpc":"2.0","id":%s,"method":"tools/call","params":{"name":"%s","arguments":%s}}\n' "$1" "$2" "$3"; }
  {
    printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}\n'
    call 2 wire_filter '{"filter":"dns"}'
    call 3 wire_mark '{"numbers":[4,9],"comment":"prova dal plugin"}'
    call 4 wire_conversations '{}'
    call 5 wire_packet '{"number":9,"bytes":false}'
    call 6 wire_status '{}'
  } | "$HELPER" mcp > "$HERE/driven.log" 2>&1
) &
exec /Applications/Wireshark.app/Contents/MacOS/Wireshark -r "${2:-$APP/tests/sample.pcapng}" 2>"$HOME/wireshark-stderr.log"
