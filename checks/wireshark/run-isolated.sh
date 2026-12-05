#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-or-later
# Start the installed Wireshark with a throw-away HOME that holds only this plugin (the person's
# own Wireshark profile and plugins are never touched), opening the sample capture.
# Usage: run-isolated.sh <home> [capture]
HOME="${1:-/tmp/woa-test/home}"
export HOME
export WIRE_AGENT_HOME="$HOME/wire-agent"
export WIRESHARK_CONFIG_DIR="$HOME/.config/wireshark"
mkdir -p "$WIRE_AGENT_HOME" "$WIRESHARK_CONFIG_DIR"
# No update checks, no "recent" surprises: a plain first-run profile.
printf 'gui.update.enabled: FALSE\ngui.welcome_page.show_recent: FALSE\n' > "$WIRESHARK_CONFIG_DIR/preferences"
# Wireshark's own messages (and the plugin's) go to a log beside the throw-away profile.
exec /Applications/Wireshark.app/Contents/MacOS/Wireshark -r "${2:-$(dirname "$0")/../../tests/sample.pcapng}" 2>"$HOME/wireshark-stderr.log"
