# The design of the panel

How the agent of Wire Orchestrator Agent is made: the «Assistant» panel, the conversation, the
engines, the tools, the permissions, the command line, the preferences and the style. The
exact values are in `MECHANICS.md`. The panel exists in English and Italian; the names below
are the English ones.

## 1. Panel («Assistant»)

Header: handle, title «Assistant», new chat icon, separator, «···», collapse, close. Then the
row with the agent's dropdown and, when the agent answers, the model's; below it
**Connect** / **Stop** / **Retry**. The body is the conversation; in a new chat it is the
choice of the agent (list, «Add agent…», «Refresh») and the introductory text. At the bottom
the composer: message box, «+» (attach a file), permissions dropdown «Ask | Changes | All»,
round send/stop button, «Queue» while it works, «Attach view», «Attach selection», «Choose
the context» (marked packets, filter applied, stream of the selected packet), counter
«N changes» during the turn.

## 2. Elements of the conversation

The person's bubble (with the chips of the attached context, «Copy message», «12 s ago»), the
agent's prose in reduced Markdown (headings, lists, **bold**, `code`, blocks), collapsible
«Reasoning», tool rows grouped in a card (empty circle / spinning arc / green tick / red ×,
summary, «done|failed|running», «Details» with arguments and result), «Plan» card with the
steps, approval card (shield, «Allow the agent to do this?», Deny / Always allow / Allow
once), end of turn («Changes: N, a single undo step», «Undo these changes», «Answered in
21 s · cost»), queued messages («Queued», Edit, ×, «Send now»).

## 3. Engines

1. **Service with a key** (`api`): HTTP through curl, protocol Anthropic Messages or OpenAI
   compatible (chat). Presets: Anthropic (claude-sonnet-5-5), OpenAI, OpenRouter, Mistral,
   Google Gemini, DeepSeek, LM Studio (localhost:1234), Ollama (localhost:11434), «Your own
   server or another service (OpenAI compatible)»: a model server of your own, on this
   computer or on another, without a key if none is needed. The address can be written
   without `http://` and without `/v1` too: «Check» completes it and keeps the one that
   answers; it is then changed from the agent's card («Change the address»). When the
   settings open, the most common servers are looked for on the computer (LM Studio, Ollama,
   llama.cpp or LocalAI, vLLM, Jan, text-generation-webui, KoboldCpp) at their usual ports.
   Keys in the macOS keychain or from environment variables. Orchestrator loop with tools,
   `team` (hands a part to a sub agent) and `plan`.
2. **Installed agent** (`acp`): Agent Client Protocol (JSON-RPC over stdio) with Claude Code
   (`npx @agentclientprotocol/claude-agent-acp`), Codex (`@agentclientprotocol/codex-acp`),
   OpenCode (`opencode acp`), Gemini CLI (`gemini --experimental-acp`). The program's tools
   reach the agent as the MCP server «wire», which talks to the window on a local port.

## 4. Tools (21) and kit

`status, interfaces, capture_start, capture_stop, wait, open_file, save_file, filter, packets,
packet, follow_stream, conversations, endpoints, protocol_hierarchy, expert_info, names, io,
fields, stats, skill, mark`
(all with the `wire_` prefix). Kit: six read-only sub agents (inventory, dns, web-tls,
performance, anomalies, reporter), 34 analysis skills (folder `skills/`), four commands
(/summary, /problems, /defensive-check, /report); the sub agents can use only the thirteen
read-only tools.

## 5. Permissions, undo, queue

Permissions `ask | changes | all`: with «ask» every tool that changes the window asks (Deny /
Always allow / Allow once); «Always allow» ends up in Preferences › Always allowed. Before
every message the program takes a snapshot of the window (file or capture, filter, marks and
comments, selection) and «Undo these changes» puts it back as it was in one step. Messages
written while the agent works are queued (Enter) or interrupt and leave at once (⌘Enter).

## 6. Command line

`>_` below the packets. Commands: HELP, ASK, OPEN, CAPTURE, END, FILTER, GOTO, MARK, SAVE,
USE, PERMISSIONS, NEW, CLEAR, STOP (in Italian: AIUTO, AGENTE, APRI, CATTURA, FERMA, FILTRO,
VAI, SEGNA, SALVA, USA, PERMESSI, NUOVA, PULISCI, STOP; both sets are always accepted);
everything else (or «? question») goes to the agent. Completion of the first word (Tab,
arrows), history of the typed lines, «Command history» above the line with the same
conversation as the panel, blue dot when there is something not yet seen.

## 7. Preferences › Assistant

Header (Preferences, search, ×), sidebar (EXTEND › Assistant), page with «Assistant controls»
(Show the assistant, Collapse the reasoning, Language), «Permissions» (three cards), «Always
allowed», «Agents» (cards with Default / Check / Remove, model, key; installed agents; «Add
agent…» with service, name, address, protocol, key, model, Check/Add), «Wireshark» (path of
tshark), «Advanced» (steps per turn, extra instructions, log). Footer: Restore the page's
default values, Apply, Cancel, OK.

## 8. Languages

Two kinds of text. What the model reads (the system prompt, the skills, the commands, the sub
agents' roles, the tools' descriptions and results) is in English only. What the person reads
(panel, messages, errors, the command line's help) exists in Italian and English and follows
the `language` preference: `it`, `en`, or empty for the language Wireshark runs in (the
system's language outside Wireshark; English when it is neither Italian nor English). The
agent answers in the language the person writes in.

## 9. Style

The chat's palette: background #1e2128, card #272b34, border #3f4552, field #1c1f26, text
#dee2e8, dim #b4bbc8, accent #3a88ee, soft accent #2a466e, success #8fdb9a, error #f06460.
Type IBM Plex Sans (400/500/600), Plex Mono for code and arguments; labels 12.5 pt, messages
13 pt, captions 11.5 pt. Command line: canvas #22282f, bar #363f4d with border #555f70,
prompt `>_` in mono. (see MECHANICS.md)

## 10. Choices

The packets are not read by code of our own: tshark does it, the engine of Wireshark itself,
so the results match what the person sees in the window.
