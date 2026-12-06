#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-or-later
# End-to-end check of the plugin inside the real Wireshark: start Wireshark with a throw-away
# HOME (run-isolated.sh), then drive the agent's core living inside it through the MCP helper
# (`wire-orchestrator-agent mcp`, the same path an installed agent uses) and print every answer.
# Wireshark is killed by an alarm after 90 s at the latest, and explicitly at the end.
# Usage: functional-test.sh [home] > checks/wireshark/functional-test.log
H="${1:-/tmp/woa-test/home}"
APP="$(cd "$(dirname "$0")/../.." && pwd)"
HELPER="$APP/target/debug/wire-orchestrator-agent"
export WIRE_AGENT_HOME="$H/wire-agent"
mkdir -p "$WIRE_AGENT_HOME"
PORT="$WIRE_AGENT_HOME/window.port"
STAMP="$WIRE_AGENT_HOME/.started"
touch "$STAMP"
sleep 1
perl -e 'alarm 90; exec @ARGV' "$APP/checks/wireshark/run-isolated.sh" "$H" &
WS=$!
echo "Wireshark pid $WS"
i=0
while [ $i -lt 40 ]; do
  if [ -f "$PORT" ] && [ "$PORT" -nt "$STAMP" ]; then break; fi
  sleep 1; i=$((i+1))
done
if [ ! "$PORT" -nt "$STAMP" ]; then echo "port file never appeared"; kill $WS 2>/dev/null; exit 1; fi
echo "port file after ${i}s: $(cat "$PORT")"
sleep 8
call() { printf '{"jsonrpc":"2.0","id":%s,"method":"tools/call","params":{"name":"%s","arguments":%s}}\n' "$1" "$2" "$3"; }
{
  printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}\n'
  call 2 wire_status '{}'
  call 3 wire_mark '{"numbers":[4,9],"comment":"prova dal plugin"}'
  call 4 wire_status '{}'
  call 5 wire_filter '{"filter":"dns"}'
  call 6 wire_status '{}'
  call 7 wire_packets '{"limit":3}'
  call 8 wire_packet '{"number":4,"bytes":false}'
  call 9 wire_conversations '{}'
  call 10 wire_filter '{"filter":"tcp.port == 1910"}'
  call 11 wire_status '{}'
  call 12 wire_filter '{"filter":""}'
  call 13 wire_status '{}'
} | "$HELPER" mcp 2>"$WIRE_AGENT_HOME/mcp-stderr.log" | while IFS= read -r line; do
  printf '%s\n' "$line" | cut -c1-900
  echo
done
sleep 2
# (No whole-screen picture here: it would show whatever else is on the desktop. The window-only
# picture is taken with a window-only capture, see docs/VERIFICATION.md.)
echo "--- mcp stderr:"; cat "$WIRE_AGENT_HOME/mcp-stderr.log"
echo "--- wireshark stderr:"; grep -v "ApplePersistence\|translations\|font family" "$H/wireshark-stderr.log"
kill $WS 2>/dev/null
wait $WS 2>/dev/null
echo "done"
