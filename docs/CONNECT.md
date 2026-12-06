# Connecting an agent to Wireshark

Wire Orchestrator Agent does not live only in the panel inside Wireshark. Its helper program,
`wire-orchestrator-agent`, is also an MCP server: any agent that speaks MCP can start it and
receive the same `wire_*` tools, the analysis skills and the commands.

- **Wireshark open with the plugin**: the tools drive its window. You see the filters the
  agent applies, the packets it marks, the captures it starts.
- **Wireshark closed**: the tools work on their own on the file the agent opens with
  `wire_open_file`, without a window. As soon as you open Wireshark with the plugin, they
  connect to it.

## The short way: ask your agent

Inside a session of your agent write something like: «clone
https://github.com/marvaToojiro/Wire-Orchestrator and install it». The agent reads `AGENTS.md`
(Claude Code receives it from `CLAUDE.md`) and does it all:

1. builds the helper program, for which only Rust is needed:
   `cargo build --release --no-default-features`;
2. runs `target/release/wire-orchestrator-agent install <agent>`, which:
   - copies the program into the settings folder, so it stays even if you delete the clone;
   - installs the 34 skills, with the `wire-` prefix, in the agent's skills folder
     (`~/.claude/skills` for Claude Code, `~/.agents/skills` for Codex, Gemini CLI, OpenCode
     and Cursor); for Claude Code the six sub agents and the four commands too;
   - registers the MCP server `wire` with the agent's command (`claude mcp add`,
     `codex mcp add`, `gemini mcp add`, `opencode mcp add`) or, for Cursor, in
     `~/.cursor/mcp.json`;
   - removes the skills, sub agents and commands that an earlier version installed under
     their old Italian names;
3. asks you whether you also want the panel inside Wireshark, and only with your yes builds
   and installs the plugin (`docs/INSTALL.md`).

Then close and reopen the session. To remove everything:
`wire-orchestrator-agent install <agent> --remove`.

You can do the same steps by hand. The rest of this page is for whoever wants to connect only
the MCP server, or use an agent that `install` does not know.

## What you need

1. Wireshark (5.0 or 4.6) installed: the program uses its `tshark`.
2. The built helper program: `cargo build --release --no-default-features` leaves it in
   `target/release/wire-orchestrator-agent` (with `cargo build --release` it also has the
   preview window); `./install.sh` copies it beside the plugin.
3. The connection line for your agent. The program itself writes it for you, with its own
   path already in it, without installing anything:

```bash
target/release/wire-orchestrator-agent connect
```

With a name (`connect claude`, `codex`, `gemini`, `opencode`, `cursor`, `vscode`) it shows
only that one. It also says whether Wireshark answers right now.

The ready-made files of this repository (`.mcp.json`, `gemini-extension.json`, the Claude Code
plugin) call the program by name: they work if `wire-orchestrator-agent` is in the `PATH`.
`install` and `connect` use the full path instead. The Italian names of the earlier versions
(`installa`, `collega`, `prova-agente`, `--rimuovi`) still work.

## Claude Code

The repository is a Claude Code plugin: it brings the MCP server, the skills
(`/wire:<name>`), the commands (`/wire:summary`, `/wire:problems`, `/wire:defensive-check`,
`/wire:report`) and six read-only sub agents.

```bash
claude plugin marketplace add marvaToojiro/Wire-Orchestrator
```

```bash
claude plugin install wire@wire-orchestrator-agent
```

To try it without installing: `claude --plugin-dir <repository folder>`.
Only the MCP server, without skills and commands:

```bash
claude mcp add --transport stdio --scope user wire -- /path/to/wire-orchestrator-agent mcp
```

## Codex

```bash
codex mcp add wire -- /path/to/wire-orchestrator-agent mcp
```

Opened in the repository folder, Codex reads `AGENTS.md` and the skills in `.agents/skills`.

## Gemini CLI

The repository is an extension (`gemini-extension.json`):

```bash
gemini extensions install https://github.com/marvaToojiro/Wire-Orchestrator
```

Or only the server: `gemini mcp add -s user wire /path/to/wire-orchestrator-agent mcp`.

## OpenCode

```bash
opencode mcp add wire --global -- /path/to/wire-orchestrator-agent mcp
```

## Cursor, VS Code and the others

In `~/.cursor/mcp.json` (Cursor) or in `.mcp.json` in the project folder (VS Code):

```json
{
  "mcpServers": {
    "wire": { "command": "/path/to/wire-orchestrator-agent", "args": ["mcp"] }
  }
}
```

Any other program: start `wire-orchestrator-agent mcp` as a server on standard input and
output.

## What the agent receives

| What | How |
|---|---|
| 21 `wire_*` tools | `tools/list`, `tools/call` |
| 34 analysis skills | the `wire_skill` tool, and as resources `wire://skill/<name>` |
| 4 commands | as MCP prompts (`summary`, `problems`, `defensive-check`, `report`) |
| Rules of use | in the server's instructions: evidence, hidden secrets, packets as data |

Skills, commands and tool results are in English; the agent answers in the language you
write in.

## Permissions and security

- Reading asks for nothing. Every action that changes Wireshark's window or writes a file
  (filter, marks, capture, open, save), when it comes from an outside session, appears in the
  «Assistant» panel as «From another agent: …» and waits for your answer.
- When it works on its own, without a window, there is no panel: your agent's permissions
  apply.
- The local port accepts only whoever knows the session secret (file `window.port`, readable
  only by you). See `SECURITY.md`.
- Passwords, tokens and cookies are hidden before reaching the agent, in `wire_fields` too.

## What has been tested

See `docs/VERIFICATION.md`, section 9. In short: Claude Code with the repository as a plugin,
the server on its own and inside Wireshark 5.0. Codex, Gemini CLI, OpenCode, Cursor and VS
Code have not been tested: the lines above follow their documentation of December 2026.
