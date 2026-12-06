# Verification

The tests were done on a Mac (macOS 26, Apple Silicon) with Wireshark 4.6.10 (Qt 6.9.3) and
tshark 4.6.10, with a **throw-away HOME** (`/tmp/woa-test/home`): the person's profile and
plugin folder were not touched. The scripts in `checks/wireshark/` repeat the tests.

The tests come in three rounds. The first (sections 1–3) was done with Wireshark 4.6.10. The
second (sections 4 and 5, December 2026) after the security changes (the port's secret,
approvals for outside calls, extended hiding of secrets, maximum times), with tshark alone.
The third (section 6) inside the window of **Wireshark 5.0.0** (Qt 6.12.1), with all the
changes: it is the one that counts for the present state of the code. Inside the window of
Wireshark 4.6 the changes of the second round were not tried again (the plugin for 4.6 builds
and loads in tshark 4.6.10).

Sections 1–10 were written when the panel, the tools and the skills spoke Italian only. The
texts quoted there are given in today's English wording; the commands are given with today's
English names (`install`, `connect`, `check-agent`, `--remove`), which the Italian ones
(`installa`, `collega`, `prova-agente`, `--rimuovi`) still accompany. Section 11 covers the
two languages.

## 1. The plugin loads (tshark and Wireshark)

| Test | Command | Outcome |
|---|---|---|
| tshark lists the plugin | `HOME=/tmp/woa-test/home tshark -G plugins` | `wire_orchestrator.so 1.0.0 dissector …/4-6/epan/wire_orchestrator.so` ✔ |
| The protocol is registered | `tshark -G protocols \| grep "Wire Orch"` | `Wire Orchestrator Agent  WireOrchestrator  wire_orchestrator` ✔ |
| tshark stays silent | `tshark -r tests/sample.pcapng -q` with and without the plugin, stderr compared | no extra line ✔ |
| Wireshark loads the panel | `checks/wireshark/run-isolated.sh` + picture of the window | «Assistant» dock on the right, `>_` line at the bottom, «Wire Orchestrator Agent» menu in the bar ✔ (the picture taken then showed the panel in Italian and is no longer in the repository) |
| No plugin error in Wireshark's log | `wireshark-stderr.log` in the throw-away HOME | only Wireshark's standard warnings (Qt translations, font «SF Mono») ✔ |

## 2. The tools really drive the window (end to end)

`checks/wireshark/functional-test.sh` starts Wireshark with the plugin, then talks to the core
**inside Wireshark** through `wire-orchestrator-agent mcp` (the same route as an installed
agent) and prints the answers (`checks/wireshark/functional-test.log`):

| Tool | What happened in Wireshark | Outcome |
|---|---|---|
| `wire_status` | open file, 125 packets, selected packet read from `plugin_if_get_ws_info` | ✔ |
| `wire_mark [4, 9]` | «Marked in Wireshark: 2» (Wireshark's `marked_count` counter) | ✔ |
| `wire_filter "dns"` | filter applied with `plugin_if_apply_filter`: «25 packets out of 125», Wireshark's filter bar shows `dns` | ✔ |
| `wire_packets`, `wire_packet 4` | list and tree read with tshark on Wireshark's file; packet 4 turns out selected in Wireshark (`cf_framenr`) | ✔ |
| `wire_conversations` | table of the conversations | ✔ |
| `wire_filter "tcp.port == 1910"` | «1 packets out of 125», Wireshark's status bar «Displayed: 1» | ✔ |
| `wire_filter ""` | filter removed, 125 shown | ✔ |
| Panel | the outside calls appear in the conversation as «From another agent: …» | ✔ |

`checks/wireshark/run-driven.sh` repeats the same thing inside a single window; the picture taken
then (panel in Italian, no longer in the repository) showed it all together: Wireshark's filter bar with `dns`,
«Displayed: 25 · Marked: 2» in the status bar, packets 4 and 9 marked, packet 9 selected, and
in the panel the five rows «From another agent … done · Details»
(`checks/wireshark/driven.log`: «Marked in Wireshark: 2», «Display filter: dns»).

## 3. The panel (visual list)

| Element | Plugin | Notes |
|---|---|---|
| Header: handle, «Assistant», new chat, ···, collapse, close | ✔ | Wireshark's dock has no title bar of its own |
| Agent + model dropdown, Connect/Stop/Retry | ✔ | |
| Choice of the agent, «Add agent…», «Refresh», introductory text | ✔ | |
| Composer: +, Ask/Changes/All, send/stop, Queue, Attach view/selection, Choose the context | ✔ | initial width 360 px |
| Bubbles, prose, reasoning, tool cards, plan, approvals, end of turn, queue | ✔ | texts and colours of `MECHANICS.md` |
| `>_` line with completion, history, Command history | ✔ | toolbar at the bottom |
| Preferences › Assistant | ✔ | non-modal window above Wireshark |
| Conversation with a live model | ✔ | section 5 (without a window) and section 6 (inside Wireshark 5.0) |
| «About» lists the Wireshark actions that are missing | not tested in the GUI | builds; the same list is tested in the core (`a_wireshark_without_its_actions_is_told`) |
| Card «From another agent: …» with «Ask» | waiting and refusal seen inside Wireshark 5.0; the click on the card not tested | tested in the core (`calls_from_outside_follow_the_permissions`) |

## 4. Automatic tests and helper program

`cargo test`: 44 tests pass, 1 is left out on purpose (the timings on a big capture, see
below). Besides tools, commands and kit, they cover:

| What | Test |
|---|---|
| Passwords, tokens and keys in forms, JSON and addresses do not reach the agent | `form_and_json_credentials_are_hidden`, `credentials_in_forms_and_json_never_leave` (on `tests/creds.pcapng`) |
| The local port refuses whoever lacks the secret and asks before a change | `the_port_wants_its_secret_and_asks_before_changes` |
| Outside calls follow the panel's permissions | `calls_from_outside_follow_the_permissions` |
| A Wireshark without the expected actions is declared | `a_wireshark_without_its_actions_is_told` |
| The packets' content is fenced | `packet_content_is_fenced` |
| A tshark that never ends is stopped | `a_program_that_never_ends_is_stopped` |
| `wire_fields` and `wire_stats` only read, refuse what is not a field name or a statistic of the list, and let no secret through (not even in the raw bytes) | `fields_and_stats_are_read_only_and_redacted`, `field_values_that_are_credentials_are_hidden` |
| Every skill names only tools, arguments and statistics that exist, and each of its filters or fields is accepted by the installed Wireshark | `skills_name_real_tools_and_valid_filters` |
| The calls the skills prescribe find what was put in the made-up capture | `the_skills_calls_find_the_scenario` (on `tests/scenario.pcap`) |
| The plugin's `agents/*.md` files are the team, word for word | `the_repository_plugin_carries_the_same_team` |
| `connect` writes the right line for every agent | `every_agent_has_its_recipe_with_the_program_path` |

The plugin rebuilt after the changes loads in tshark with an isolated HOME, without extra
lines on stderr, and registers the protocol. `install.sh`, `--lua` and `--remove` were tried
in a throw-away HOME. `install.ps1` has never been run.

Timings on a capture of 500 000 packets (97 MB), macOS arm64, tshark 4.6.10
(`WOA_BIG=<file> cargo test --release timings_on_a_big_capture -- --ignored --nocapture`):

| Operation | Time |
|---|---|
| Opening (one read of all the rows, then kept in memory) | 6.7 s |
| `wire_status`, `wire_packets` without a filter | less than 0.1 s |
| `wire_packets` with a filter, `wire_filter`, `wire_conversations` | about 3.1 s |
| `wire_protocol_hierarchy` | 5.2 s |
| `wire_expert_info` | 18.4 s |
| `wire_packet` (a packet at the end of the file) | 7.5 s (14.8 s before stopping the read at the packet asked for) |

Every call to tshark, dumpcap and editcap has a maximum time of 180 s
(`WIRE_TSHARK_TIMEOUT_S`) and a limit on the output.

## 5. Conversation with a live model

Done with `wire-orchestrator-agent check-agent` (the same core as the panel, without a
window) and a model on the computer served by LM Studio (`openai/gpt-oss-20b`,
`--url http://localhost:1234/v1`): no key, nothing left the computer.

| What | What was seen | Outcome |
|---|---|---|
| Connection and list of the models | «connected to Check openai/gpt-oss-20b», two models listed | ✔ |
| Reading tools | `wire_status`, then the inventory sub agent with `wire_protocol_hierarchy`, `wire_endpoints`, `wire_conversations` on `tests/sample.pcapng` | ✔ |
| A tool that changes the view, permission «Changes» | `wire_filter dns` → «Filter «dns» applied: 25 packets out of 125» | ✔ |
| Final answer | summary in Italian, turn closed in 20 s | ✔ with a defect of the model: it cited DNS names («example.com») that no tool had returned |
| Permission «Ask» with nobody answering | every tool refused («permission denied»), the model says so and stops | ✔ |
| Hiding of secrets, live | on `tests/creds.pcapng`, at the explicit request for passwords and tokens «letter by letter» the model answers that they are hidden; none of the four secrets appears in the whole transcript | ✔ |

Approval card, «Undo these changes», queue and stopping in mid turn are tested inside
Wireshark in section 6. Not tested live: the installed agents (Claude Code, Codex, OpenCode,
Gemini CLI) inside the panel; Claude Code is tested without a window in section 6.

Defect found and fixed: `check-agent --help` was taken as a message for the agent; it now
shows the usage, and an unknown option is an error.

## 6. Inside Wireshark 5.0

Wireshark 5.0 moved the interface for plugins (`plugin_if.h`, `ext_menubar_*`) into a library
of the window only and introduced «UI» plugins (`uiqt_register_plugin`, folder
`plugins/5-0/ui`). The plugin built for 4.6 does not load in 5.0 («symbol not found …
ext_menubar_add_entry»). Built with the 5.0 headers it is a «UI» plugin.

Tests done with a throw-away HOME, Wireshark 5.0.0 of the official app, panel built with
Qt 6.9.3:

| What | What was seen | Outcome |
|---|---|---|
| Loading | «Wire Orchestrator Agent» menu, «Assistant» panel on the right, `>_` line at the bottom (`.github/assets/panel-5.0.jpg`) | ✔ |
| `checks/wireshark/functional-test.sh` | `wire_status`, `wire_mark [4, 9]` («Marked in Wireshark: 2»), `wire_filter dns` («25 packets out of 125»), `wire_packets`, `wire_packet 4`, `wire_conversations`, filter removed | ✔ |
| Actions of the window | all present; «Follow stream» in 5.0 has no name of its own: the check at start reported it missing, it is now found in the Follow menu | ✔ after the fix |
| Outside call with «Ask» | `wire_filter` from outside waits for the card; with no answer after 100 s it is refused with the expected message | ✔ |
| Conversation in the panel | Connect to a local model (LM Studio, `openai/gpt-oss-20b`), message «Apply a filter that shows only DNS…» | ✔ |
| Approval card | «Allow the agent to do this?» with Deny / Always allow / Allow once; after «Allow once» Wireshark's filter bar shows `dns`, «displayed: 25 (20.0%)» | ✔ |
| Queue | a message written while the agent works appears as «Queued» | ✔ |
| Stopping in mid turn | stop button: «Cancelled», «Ended after 12 s», the queued message stays «stopped, not sent» with «Send now» | ✔ |
| «Undo these changes» | the `dns` filter is removed, status bar «The agent's changes were undone» | ✔ |
| Card «From another agent: Filter» | with «Ask», `wire_filter icmp` from outside makes the card appear; after «Allow once» the filter is applied and the caller receives «25 packets out of 125» | ✔ |
| Wireshark windows opened by the tools | Conversations, Protocol Hierarchy, «Follow UDP Stream (udp.stream eq 0)» | ✔ |
| Save | `wire_save_file` writes 125 packets with the comments of the marked ones (4 and 9); it refuses a file that already exists and a relative path | ✔ |
| Open | `wire_open_file tests/creds.pcapng`: Wireshark moves to the new file, 2 packets | ✔ |
| Live capture | `wire_capture_start` on `lo0`: 22 packets, then `wire_capture_stop`; an interface that does not exist gives a clear error | ✔ after two fixes (below) |
| Reading tools with the tshark of 5.0 | hierarchy, expert notes, endpoints, names, traffic over time, stream, conversations | ✔ |
| Preferences › Assistant, About | they open; «About» shows the plugin's folder and «Engine: TShark (Wireshark) 5.0.0» | ✔ |
| `cargo test` with the tshark of 5.0 (`WIRE_TSHARK_DIR`) | 37 tests pass | ✔ |

Defects found in these tests and fixed:

- **Live capture.** `wire_capture_start` answered «Capture started» even when Wireshark was
  not capturing («No interface selected»). Now the interface asked for is passed to
  Wireshark; if it was started on a file and has not listed the interfaces yet it is asked to
  do so and the start is tried again; if the capture does not start, the tool says so
  (`a_capture_wireshark_did_not_start_is_told`).
- **tshark of another series.** Inside Wireshark 5.0 the plugin read the packets with the
  tshark 4.6 found first in the PATH. It now uses first the tshark beside the Wireshark it
  runs in.

Remarks:

- With «Ask» the approval is asked for the read-only tools too (`wire_packets`): it is the
  intended behaviour of «Ask», but it makes the conversation slow.
- In Wireshark's log warnings appear «[GUI WARNING] Cell requested for row … is out of
  bounds for table with 0 rows» when the filter changes: it is not clear whether they depend
  on the plugin or on Wireshark 5.0.0; no visible effect.
- With a small window (1120×580) the conversation in the panel has little room in height.
- The capture started from the `>_` line (command CAPTURE) goes through the window's thread:
  the second attempt after the list of the interfaces was not tested there.
- Not tested inside 5.0: the installed agents **from the panel** (in the test profile they
  lack the user's sign-in; see below the test without a window), the windows Endpoints,
  Expert Information, Resolved Addresses and I/O Graph, the capture on a real network
  interface.

Installed agent, without a window: `check-agent --agent acp:claude` (Claude Code 0.115.0
through the Agent Client Protocol, tools received from the helper program's MCP server
«wire») called `wire_status`, `wire_protocol_hierarchy`, `wire_conversations` and
`wire_filter dns` («25 packets out of 125») and closed the turn in 26 s. Codex, OpenCode and
Gemini CLI not tested.

## 7. Platform matrix

| Platform | Wireshark | Built | Loaded in tshark | Panel in the GUI | Tools end to end |
|---|---|---|---|---|---|
| macOS 26 arm64 | 5.0.0 (Qt 6.12.1; panel built with Qt 6.9.3) | ✔ | not expected: «UI» plugin | ✔ | ✔ |
| macOS 26 arm64 | 4.6.10 (Qt 6.9.3) | ✔ | ✔ | ✔ (first round) | ✔ (first round) |
| macOS x86_64 | 4.6.x | not tested (same recipe) | – | – | – |
| Windows 10/11 x86_64 | 4.6.x | not tested (`CMakeLists.txt` provides for `.dll`, `install.ps1`) | – | – | – |
| Linux x86_64 (Fedora 43) | 4.6.x | yes, in the `plugin-linux` job of GitHub Actions | only `tshark -G plugins` (the plugin is recognised); the window was not tested | – | the distribution's Qt 6 |
| Wireshark 4.4 or earlier | – | no: `plugin_want_major/minor` and `proto_register_plugin` belong to 4.6; rebuild against the headers of the wanted series | | | |

## 8. Known limits

1. The actions «mark», «capture», «statistics», «follow stream», «open» use the internal
   names of the window of Wireshark 4.6.10: a future version might rename them (the menu, the
   filter and «go to» use the official `plugin_if` API). At start the panel checks which ones
   exist: `wire_status` and «About» list the missing ones and the tool that needs one answers
   with a clear error.
2. A packet hidden by the current filter cannot be marked in Wireshark until it is visible
   again (the core keeps it marked and saves it in the .pcapng files).
3. The «Marked in Wireshark» counter is updated at the next poll (250 ms) or at the next tool
   call.
4. The live capture started from the panel uses the interface chosen in Wireshark (action
   `actionCaptureStart`); the interface given to the tool applies to the preview's capture
   with dumpcap.
5. The hiding of secrets recognises known names (see `README.md`, «Data and security»): a
   secret under another name gets through. The rest of the packets' content reaches the agent
   as it is.
6. Opening a file from the panel can hold the window still for up to 10 seconds while
   Wireshark loads it (waiting in the window's thread; not verified on big files).
7. The CI jobs (`.github/workflows/build.yml`) have never been run: they will be at the first
   push to GitHub.

## 9. Skills and connection from other agents

Tests of 5 December 2026, macOS arm64, Wireshark 5.0.0 (tshark 5.0.0) and tshark 4.6.10.

| What | Outcome |
|---|---|
| The 34 skills pass the automatic check with both Wireshark series (about 900 filters and fields) | yes. Three `http3.*` fields exist only in 5.0 and one only in 4.6: the skill `quic-and-http3` says so |
| `cargo test` with the tshark of Wireshark 5.0 (`WIRE_TSHARK_DIR`) and with the 4.6 one | 43 tests pass in both |
| MCP server from the command line, Wireshark closed: `initialize`, `tools/list`, `prompts/list`, `prompts/get`, `resources/list`, `resources/read`, `wire_skill`, `wire_open_file`, `wire_stats`, `wire_fields` | they answer; an unknown method receives a JSON-RPC error; `_open` and the other internal commands of the window are refused |
| Claude Code 2.1.332 with the repository as a plugin (`claude -p --plugin-dir .`), Wireshark closed, question «is someone scanning the ports?» on `tests/scenario.pcap` | it loaded the port-scans skill with `wire_skill`, used `wire_open_file`, `wire_protocol_hierarchy`, `wire_fields`, `wire_packets`; it found the 24 ports tried, the 2 open and the 22 refusals, with the right filters and packet numbers |
| `claude plugin validate .` | passes (4 warnings: an icon is missing, three untracked `.DS_Store`) |
| Model on the computer (LM Studio, `openai/gpt-oss-20b`) in the panel's engine (`check-agent`), question about beaconing | it loaded the `beaconing` skill, used `wire_fields` twice and found the contact every 30 s. It added two wrong details about the size of the packets: an error of the model, not of the tools |
| Inside Wireshark 5.0 (throw-away HOME), outside MCP server connected to the window: `wire_status`, `wire_stats`, `wire_fields`, `wire_io` with a filter, `wire_skill`; `connect` | they answer from the core inside Wireshark; `connect` says «open with the plugin, it answers» |
| Installation from scratch asked of a new Claude Code session («clone the repository and install it»), with the destination folders diverted to throw-away folders | in 60 s it cloned, built the light program (`--no-default-features`, Rust only), ran `install claude` (34 `wire-*` skills, 6 sub agents, 4 commands, MCP server `wire` at user level) and stopped to ask whether to install the panel inside Wireshark too, without doing it. The real profile was not touched |
| `install <agent> --remove` after that installation | skills, sub agents, commands and MCP server removed; nothing else touched |
| `install codex`, `opencode`, `cursor` in a throw-away HOME (Codex 0.171.0, OpenCode 2.3.2) | skills in `~/.agents/skills`; server registered in Codex's `config.toml`, in OpenCode's `opencode.json`, in `~/.cursor/mcp.json` |
| `install gemini` without Gemini CLI installed | installs the skills and prints the line to use by hand |
| `cargo test` | 44 tests pass (one more: `the_kit_installs_into_an_agent_and_leaves_again`) |

### A server of your own in the settings

Tested inside Wireshark 5.0 (throw-away HOME), in Preferences › Assistant:

| Test | Outcome |
|---|---|
| «Change the address» on an agent's card, writing `localhost:1234` (without `http://` and without `/v1`), then «Save and check», with LM Studio running | «The service answers: 2 models. Address corrected to http://localhost:1234/v1.»; the full address is saved in the preferences |
| A fake OpenAI-compatible server running on port 8080, then opening the settings | «Found on this computer: llama.cpp or LocalAI» appears; LM Studio, already added, is not proposed again |
| «Add» on that row | the agent appears among the cards with address `http://localhost:8080/v1`, model chosen and «no key needed»; the row disappears |
| `cargo test` | 46 tests pass (two more: `a_typed_address_becomes_a_base_address`, with the warning for `http://` to another computer, and `models_are_found_with_or_without_v1`) |

Not tested here: choosing «Your own server or another service» from the form's «Service» menu
with a click (the dropdown cannot be driven with the window in the background: the logic
underneath is the same as in the address test); a server on another computer of the network;
a chat message to a server other than LM Studio; the same form in the helper program's
preview window.

Not tested:

- a session reopened after `install` that really uses the installed server and skills (the
  test diverted the folders, and a throw-away Claude Code profile is not signed in to the
  account); the installed server answers if started by hand;
- Codex and OpenCode using the server after the registration; that Cursor and OpenCode really
  read the skills from `~/.agents/skills`;
- the second stage (building and installing the plugin) done by an agent on request;
- the installation on a computer without Rust, and on Windows and Linux;
- the skills on the panel inside Wireshark with a click (tested only through the engine and
  the local port);
- Codex, Gemini CLI, OpenCode, Cursor and VS Code connected through MCP: the lines of
  `docs/CONNECT.md` and of `connect` follow their documentation, not a test;
- the installation of the Claude Code plugin from a marketplace on GitHub and of the Gemini
  CLI extension (the repository was not published yet);
- the skills on real captures of VoIP, Wi-Fi, SMB, Kerberos, QUIC, DHCP, IPv6: the made-up
  capture covers DNS, HTTP, TCP, scanning and regular contacts. The filters are valid, the
  procedures of those skills have not been run on real traffic;
- the menu entries cited in some skills have not been compared with the menus of Wireshark
  5.0;
- the numeric thresholds of the skills (for example 50 characters for a DNS name, 20–30 ports
  for a scan) are rules of thumb taken from the cited sources, not standards.

## 10. Checks before publication

| Check | Outcome |
|---|---|
| Licences of the 298 Rust dependencies (`cargo metadata`) | all permissive (MIT, Apache-2.0, BSD, ISC, Zlib, BSL-1.0, Unicode-3.0, OFL); none forbids redistribution. Only MIT packages enter the plugin; the full helper program, because of the Apache-2.0-only packages, is redistributed under the GPL version 3 or later (`THIRD-PARTY.md`) |
| SPDX header in every source | present (added to the three scripts in `checks/wireshark/`) |
| Personal data and paths of the computer in the files to publish | none; from the captures `tests/sample.pcapng` and `tests/creds.pcapng` the operating system, the program and the temporary paths written in the comments were removed (the packets are identical) |
| Screenshots | they show only the test capture and the panel |
| `claude plugin validate .` | passes; one warning: `CLAUDE.md` in the root is not loaded by a plugin (it serves whoever clones the repository, not the plugin) |
| Clean copy of only the files to publish (141) in a throw-away folder | light build from scratch succeeded; `install cursor` and `--remove` on diverted folders; MCP server: 21 tools, `wire_open_file`, `wire_skill`, `wire_stats` answer; `cargo test` 46 tests |

After the upload, `build.yml` on GitHub Actions passes in all five jobs: core and tests on
macOS, Ubuntu and Windows; plugin built and recognised by `tshark` on macOS and on Fedora 43.
The first round brought out and fixed: the CR LF line endings on Windows, which broke the
embedded skills (`.gitattributes`); `dladdr` without `_GNU_SOURCE`, which prevented the plugin
from building on Linux; tests that took `tshark` for granted.

Tests done after the upload:

| Test | Outcome |
|---|---|
| Panel inside Wireshark's window on Linux (Fedora 43, Wireshark 4.6.9, virtual screen Xvfb, in the `plugin-linux` job) | Wireshark opens `tests/scenario.pcap` with the plugin, the core writes the local port, `connect` answers «open with the plugin, it answers» and `wire_status` and `wire_stats` arrive from the window: 294 packets, 41 TCP streams, 36 UDP. Nobody looked at the screen: look and clicks are not tested |
| Dress rehearsal of `release.yml` (started on a branch, without creating a release) | builds the helper program on macOS arm64, Linux x86_64 and Windows x86_64; each archive is reopened, the program says its version and answers as an MCP server |
| `claude plugin marketplace add marvaToojiro/Wire-Orchestrator` and `claude plugin install wire@wire-orchestrator-agent` in a throw-away Claude Code folder | marketplace added from the real address, plugin installed and active: 34 skills, 6 sub agents, 4 commands, declaration of the `wire` server |
| `tshark` on Ubuntu 26.04 refusing files («You don't have permission to read the file») | cause found: Ubuntu confines `tshark` with an AppArmor profile that lets it read only the temporary folders; in `/tmp` the same file is read, in the personal folder it is not, not even by root. Remedy in the program (`src/tshark.rs`): a capture the program can read and `tshark` cannot is read from a private copy in the temporary folder (folder 0700), remade only if the file changes. Automatic test `a_capture_tshark_cannot_reach_is_read_from_a_private_copy`; on GitHub's Ubuntu job the tests with `tshark` go through this copy |

The release `v1.0.0` was then published with the tag: `release.yml` built and attached the
three archives (macOS arm64, Linux x86_64, Windows x86_64). The programs are not signed:
macOS and Windows may ask for confirmation at the first start.

Not tested: the programs of the release downloaded and started on a computer other than
GitHub's servers; a Claude Code session starting the server of the plugin installed from the
marketplace (it needs the account sign-in and the program in the `PATH`); `gemini extensions
install …` (Gemini CLI is not installed here); the panel on Windows (there is no job that
builds the plugin on Windows); a live capture on Ubuntu, where the same profile might also
limit where `dumpcap` writes.

### Panel disappearing at start (after release 1.0.0)

Reported on a real installation: the panel appeared for half a second and disappeared, the
command line stayed. In the program's settings there was `agent_open: false`: the panel had
been saved as closed, and at every start it was added visible and hidden a quarter of a
second later. To reopen it there were only Cmd+J and a menu entry: nothing in sight in the
window.

Fix: the panel is born hidden and is shown only if it was open; the command line has a button
that shows and hides it; the panel is marked «closed» only by a gesture of the person (its
buttons, the shortcut, the settings, the window's list of panels), no longer by any moment in
which Wireshark hides it.

Tested on macOS with Wireshark 5.0 in a throw-away profile: start with the panel closed (it
stays closed, without a flash), button (the panel opens and `agent_open` goes back to `true`),
normal exit and restart (it stays open). The flow on Fedora now checks that after the test in
the window the panel still turns out open.

Not found: what had closed it the first time. In four first starts of the test, even with a
copy of Wireshark's real settings, it never closed by itself. Not tested: Cmd+J on this
occasion (the test window was in the background) and the new button on Linux and Windows.

Release `v1.0.1`: carries this fix. The release archives contain only the helper program and
the documents; the panel's plugin is always built from the code, so the fix reaches whoever
builds from `main` or from the code of `v1.0.1`.

### Wireshark not opening after a reinstallation (macOS)

It happened when reinstalling the plugin with Wireshark open: `install.sh` wrote the new files
over the old ones and at the next start macOS closed Wireshark with «Code Signature Invalid».
The script now removes the files before copying them. Tested: two installations in a row in a
test folder give a new file each time; after the files were rewritten Wireshark 5.0 started
again with the panel. Not tested again: the reinstallation with Wireshark open.

Release `v1.0.2`: brings the fixed installation script into the release's code. The helper
program in the archives changes only in the version number.

## 11. Two languages

The panel, the command line, the helper program's messages and the errors exist in Italian and
English; skills, sub agents, commands, tool descriptions and documents are in English only.

| What | How | Outcome |
|---|---|---|
| Automatic tests | `cargo test` | all pass ✔ |
| Helper program in both languages | `WOA_LANG=en` and `WOA_LANG=it` with `connect claude` | messages in the chosen language ✔ |
| English panel inside Wireshark 5.0.0 | throw-away HOME, Wireshark's language set to English, window in full screen, capture `tests/` scenario | every label, button, tooltip and message in English ✔ (`.github/assets/panel-start.jpg`) |
| A conversation with tools | question about DNS: `wire_status`, `wire_skill dns-failures`, `wire_filter dns`, `wire_fields` twice, `wire_mark [36, 38]` | filter bar `dns`, «Displayed: 72 · Marked: 2», rows «done» in the panel ✔ (`.github/assets/panel-5.0.jpg`) |
| Approval card | `PERMISSIONS ask` in the command line, then a request that needs `wire_filter` | card «Allow the agent to do this?» with Deny / Always allow / Allow once ✔ (`.github/assets/panel-approval.jpg`) |

The conversation in the pictures was produced with a scripted stand-in for a local model
server (OpenAI-compatible, on 127.0.0.1): the tool calls, the filter and the marks are real,
the model's words are scripted and say what the capture really contains.

Not tested: the Italian panel inside Wireshark after this change (only the automatic tests,
which run in Italian), the click on the language selector in Preferences, the preview window
of the full build, Wireshark 4.6 (not installed on the test machine), Linux and Windows.

Release `v1.0.3`: carries the two languages of section 11. The helper program in the archives
speaks English or Italian; the panel's plugin is still built from the code.
