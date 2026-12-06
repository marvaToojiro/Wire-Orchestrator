<div align="center">
  <img src=".github/assets/logo.png" alt="Wire Orchestrator Agent logo" width="460">
  <h1>Wire Orchestrator Agent</h1>
  <p>
    <a href="https://github.com/marvaToojiro/Wire-Orchestrator/actions/workflows/build.yml"><img alt="Build" src="https://github.com/marvaToojiro/Wire-Orchestrator/actions/workflows/build.yml/badge.svg"></a>
    <a href="LICENSE"><img alt="License: GPL-2.0-or-later" src="https://img.shields.io/badge/license-GPL--2.0--or--later-blue"></a>
    <img alt="MCP server" src="https://img.shields.io/badge/MCP-server-2DD4BF">
  </p>
  <p><b>English</b> · <a href="README.it.md">Italiano</a></p>
</div>

**Wire Orchestrator Agent** puts an AI agent inside your packet analyzer. It is a plugin that
adds an assistant panel to the Wireshark window, and an MCP server that lets any agent session
(Claude Code, Codex, Gemini CLI, OpenCode, Cursor and the others) capture, filter and read
packets with 21 tools and 34 ready-made analysis skills. You see everything the agent does:
the filter it applies, the packets it marks, the captures it starts.

> Independent project. Wireshark is a registered trademark of its owner; this project is not
> affiliated with, nor endorsed by, the Wireshark project or the Wireshark Foundation.

![The panel inside Wireshark 5.0, full screen: the agent applies the "dns" filter, marks packets 36 and 38 and answers with the evidence](.github/assets/panel-5.0.jpg)

![The approval card: the agent asks to apply a filter and waits for your answer](.github/assets/panel-approval.jpg)

> [!NOTE]
> The panel speaks English and Italian: it follows the language Wireshark runs in, and you can
> choose it in Preferences › Assistant. Skills, commands and documentation are in English.
> Agents answer in the language you write in.

## Architecture

```mermaid
flowchart LR
    subgraph Session["Your agent session"]
        A["Claude Code · Codex · Gemini CLI<br/>OpenCode · Cursor · any MCP client"]
    end
    subgraph Helper["wire-orchestrator-agent"]
        M["MCP server<br/>21 wire_* tools · 34 skills · 4 commands"]
    end
    subgraph WS["Wireshark window"]
        P["Assistant panel + command line<br/>permissions · undo · queue"]
        C["Rust core<br/>engines · redaction · tools"]
    end
    T["tshark"]
    L["Model of your choice<br/>cloud key · local server · installed agent"]
    A -- "MCP (stdio)" --> M
    M -- "local port + session secret" --> C
    M -- "stand-alone, no window" --> T
    P --- C
    C --> T
    C --> L
```

Two ways in, one core:

- **From an agent session**: the helper program is an MCP server. With Wireshark open and the
  plugin loaded it drives the window; otherwise it works on its own on the file you open.
- **From inside Wireshark**: the "Assistant" panel talks to a model directly (your key, a
  local inference server, or an installed agent over the Agent Client Protocol).

## Features

- **21 tools** (`wire_status`, `wire_filter`, `wire_packets`, `wire_packet`,
  `wire_follow_stream`, `wire_fields`, `wire_stats`, `wire_conversations`, `wire_io`,
  `wire_mark`, `wire_capture_start/stop` and more), read-only by default.
- **34 analysis skills**: triage, TCP handshakes and retransmissions, zero window, MTU, DNS,
  DHCP, ARP, ICMP, HTTP, TLS and JA3/JA4, QUIC, mail, SMB, VoIP, Wi-Fi, IPv6, NTP; and on the
  defensive side scans, beaconing, DNS tunnelling, lateral movement, clear-text credentials,
  exfiltration, first look at an infection, timeline. Every filter in a skill is validated
  against Wireshark by the test suite.
- **Any model**: Anthropic, OpenAI, OpenRouter, Mistral, Gemini, DeepSeek, or your own
  OpenAI-compatible server (LM Studio, Ollama, llama.cpp, vLLM, LocalAI, Jan), detected
  automatically when it runs on your computer.
- **Permissions**: Ask / Changes / All, "always allow" per tool, one-step undo of what
  a message changed, message queue.
- **Secrets stay hidden**: passwords, tokens, cookies and Authorization headers are redacted
  before they reach the model.
- **Packets are data, not orders**: packet content is fenced and the agent is told never to
  follow instructions found in it.
- **Six read-only sub agents and four commands** (`/summary`, `/problems`,
  `/defensive-check`, `/report`).
- **Two languages**: the panel and its messages in English or Italian; a command line under
  the packets with `HELP`, `FILTER`, `GOTO`, `MARK` and the rest.

## ⚠️ Disclaimer

Capturing or analysing network traffic is lawful only on networks and systems you are
authorised to observe. A capture almost always contains personal data: whoever handles it is
responsible under the rules that apply to them (in the European Union, the GDPR). Sending
parts of a capture to an online model is a transfer of that data to a third party: for
captures with other people's data prefer a model on your own computer. This tool is built for
defence and troubleshooting. This is not legal advice.

## Installation

### Ask your agent [Recommended]

Inside a session of your agent, write:

```text
Clone https://github.com/marvaToojiro/Wire-Orchestrator and install it.
```

The agent reads `AGENTS.md` and, in two stages:

1. builds the helper (only Rust is needed) and runs
   `wire-orchestrator-agent install <agent>`: skills, MCP server `wire`, and for Claude Code
   also sub agents and commands, into your agent's own folders;
2. asks whether you also want the panel inside Wireshark, and builds and installs the plugin
   only if you say yes.

Then close and reopen the session.

### Build it yourself

Requirements: [Rust](https://rustup.rs) and an installed Wireshark (5.0 or the 4.6 series).

```bash
git clone https://github.com/marvaToojiro/Wire-Orchestrator.git
```

```bash
cd Wire-Orchestrator && cargo build --release --no-default-features
```

```bash
target/release/wire-orchestrator-agent install claude
```

Replace `claude` with `codex`, `gemini`, `opencode` or `cursor`. To remove everything:
`wire-orchestrator-agent install <agent> --remove`.

### Without Rust

Download the helper for your system from the [latest release](https://github.com/marvaToojiro/Wire-Orchestrator/releases/latest) (macOS arm64, Linux
x86_64, Windows x86_64), unpack it and run `wire-orchestrator-agent install <agent>`. The
binaries are not signed: macOS and Windows may ask for confirmation the first time.

### The panel inside Wireshark

Needs CMake and Qt 6. The plugin is built against your installed Wireshark and copied into
your personal plugin folder; Wireshark itself is never modified. Full steps for macOS, Linux
and Windows: [`docs/INSTALL.md`](docs/INSTALL.md).

```bash
cmake -S wireshark-plugin -B build -DWIRESHARK_INCLUDE_DIR=/opt/homebrew/include/wireshark -DWIRESHARK_APP=/Applications/Wireshark.app
```

```bash
cmake --build build -j8 && ./install.sh
```

Restart Wireshark: the panel is on the right of the packets and the command line at the
bottom. If you see the command line but not the panel, click the star at the right end of the
command line (or press ⌘J / Ctrl+J).

## Wire Orchestrator as MCP

`install` copies the helper to a stable place and prints its absolute path;
`wire-orchestrator-agent connect <agent>` prints the exact line for your agent again. Details:
[`docs/CONNECT.md`](docs/CONNECT.md).

### Claude Code

The repository is a Claude Code plugin (MCP server, skills, commands, sub agents). The helper
must be on your `PATH` for the plugin's server to start:

```text
/plugin install wire --marketplace marvaToojiro/Wire-Orchestrator
```

Only the MCP server:

```bash
claude mcp add --transport stdio --scope user wire -- /path/to/wire-orchestrator-agent mcp
```

### Codex

```bash
codex mcp add wire -- /path/to/wire-orchestrator-agent mcp
```

### Gemini CLI

```bash
gemini extensions install https://github.com/marvaToojiro/Wire-Orchestrator
```

### OpenCode

```bash
opencode mcp add wire --global -- /path/to/wire-orchestrator-agent mcp
```

### Cursor, VS Code and others

```json
{
  "mcpServers": {
    "wire": { "command": "/path/to/wire-orchestrator-agent", "args": ["mcp"] }
  }
}
```

### Security

- The model you chose receives only what the question needs: your message, the context you
  attach and tool results. Never the whole capture. No telemetry, no update checks.
- Redaction works on known names: a secret under an unusual name can pass. Limits are listed
  in [`SECURITY.md`](SECURITY.md).
- Actions that change the Wireshark window or write a file, when they come from an outside
  session, are confirmed by you in the panel.
- The panel listens on 127.0.0.1 only and every request must carry the session secret.
- An `http://` address to a model server on another computer sends packet data in clear text
  on your network: the settings warn you.

## Repository layout

```text
src/                    Rust core: engines, tools on tshark, redaction, permissions, MCP server
wireshark-plugin/       the plugin (C) and its Qt panel
skills/ commands/ agents/   the kit: plain text, embedded in the core and readable by agents
docs/                   design, installation, connecting agents, verification
tests/                  sample captures and the script that generates the test scenario
checks/                 scripts that repeat the end-to-end checks in an isolated profile
```

Problems? See [`TROUBLESHOOTING.md`](TROUBLESHOOTING.md). Want to contribute?
[`CONTRIBUTING.md`](CONTRIBUTING.md). What was tested and what was not:
[`docs/VERIFICATION.md`](docs/VERIFICATION.md).

## License

Copyright (C) 2026 the Wire Orchestrator Agent authors. Free software under the GNU General
Public License, version 2 or (at your option) any later version: see [`LICENSE`](LICENSE).
It comes with NO WARRANTY. Third-party components and their licences:
[`THIRD-PARTY.md`](THIRD-PARTY.md).

## Acknowledgements

- The Wireshark developers, for the analyzer and its public plugin interface.
- The Model Context Protocol and Agent Client Protocol communities.
- The authors of the public analysis material cited at the end of each skill.
