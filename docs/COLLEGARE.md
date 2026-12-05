# Collegare un agente a Wireshark

Wire Orchestrator Agent non vive solo nel pannello dentro Wireshark. Il suo programma di aiuto,
`wire-orchestrator-agent`, è anche un server MCP: qualunque agente che parla MCP può avviarlo e
ricevere gli stessi strumenti `wire_*`, le skill di analisi e i comandi.

- **Wireshark aperto con il plugin**: gli strumenti guidano la sua finestra. Vedi i filtri che
  l'agente applica, i pacchetti che segna, le catture che avvia.
- **Wireshark chiuso**: gli strumenti lavorano da soli sul file che l'agente apre con
  `wire_open_file`, senza finestra. Appena apri Wireshark con il plugin, si collegano a quello.

## La via breve: chiedilo al tuo agente

Dentro una sessione del tuo agente scrivi qualcosa come: «clona
https://github.com/marvaToojiro/Wire-Orchestrator e installalo». L'agente legge `AGENTS.md` (Claude Code lo riceve da `CLAUDE.md`) e fa da solo:

1. compila il programma di aiuto, per cui serve solo Rust:
   `cargo build --release --no-default-features`;
2. esegue `target/release/wire-orchestrator-agent installa <agente>`, che:
   - copia il programma nella cartella delle impostazioni, così resta anche se cancelli il clone;
   - installa le 34 skill, con il prefisso `wire-`, nella cartella delle skill dell'agente
     (`~/.claude/skills` per Claude Code, `~/.agents/skills` per Codex, Gemini CLI, OpenCode e
     Cursor); per Claude Code anche i sei sub agent e i quattro comandi;
   - registra il server MCP `wire` con il comando dell'agente (`claude mcp add`,
     `codex mcp add`, `gemini mcp add`, `opencode mcp add`) o, per Cursor, in `~/.cursor/mcp.json`;
3. ti chiede se vuoi anche il pannello dentro Wireshark, e solo con il tuo sì compila e
   installa il plugin (`docs/INSTALLAZIONE.md`).

Poi chiudi e riapri la sessione. Per togliere tutto:
`wire-orchestrator-agent installa <agente> --rimuovi`.

Puoi fare gli stessi passi a mano. Il resto di questa pagina è per chi vuole collegare solo il
server MCP, o usare un agente che `installa` non conosce.

## Che cosa serve

1. Wireshark (5.0 o 4.6) installato: il programma usa il suo `tshark`.
2. Il programma di aiuto compilato: `cargo build --release --no-default-features` lo lascia in
   `target/release/wire-orchestrator-agent` (con `cargo build --release` ha anche la finestra
   di anteprima); `./install.sh` lo copia accanto al plugin.
3. La riga di collegamento per il tuo agente. Te la scrive il programma stesso, con il suo
   percorso già dentro, senza installare niente:

```bash
target/release/wire-orchestrator-agent collega
```

Con un nome (`collega claude`, `codex`, `gemini`, `opencode`, `cursor`, `vscode`) mostra solo
quello. Dice anche se Wireshark risponde in questo momento.

I file pronti di questo repository (`.mcp.json`, `gemini-extension.json`, il plugin di Claude
Code) chiamano il programma per nome: funzionano se `wire-orchestrator-agent` è nel `PATH`.
`installa` e `collega` usano invece il percorso intero.

## Claude Code

Il repository è un plugin di Claude Code: porta il server MCP, le skill (`/wire:<nome>`), i
comandi (`/wire:riassunto`, `/wire:problemi`, `/wire:controllo-difensivo`, `/wire:resoconto`) e
sei sub agent di sola lettura.

```bash
claude plugin marketplace add marvaToojiro/Wire-Orchestrator
```

```bash
claude plugin install wire@wire-orchestrator-agent
```

Per provarlo senza installare: `claude --plugin-dir <cartella del repository>`.
Solo il server MCP, senza skill e comandi:

```bash
claude mcp add --transport stdio --scope user wire -- /percorso/di/wire-orchestrator-agent mcp
```

## Codex

```bash
codex mcp add wire -- /percorso/di/wire-orchestrator-agent mcp
```

Aperto nella cartella del repository, Codex legge `AGENTS.md` e le skill in `.agents/skills`.

## Gemini CLI

Il repository è un'estensione (`gemini-extension.json`):

```bash
gemini extensions install https://github.com/marvaToojiro/Wire-Orchestrator
```

Oppure solo il server: `gemini mcp add -s user wire /percorso/di/wire-orchestrator-agent mcp`.

## OpenCode

```bash
opencode mcp add wire --global -- /percorso/di/wire-orchestrator-agent mcp
```

## Cursor, VS Code e gli altri

In `~/.cursor/mcp.json` (Cursor) o in `.mcp.json` nella cartella del progetto (VS Code):

```json
{
  "mcpServers": {
    "wire": { "command": "/percorso/di/wire-orchestrator-agent", "args": ["mcp"] }
  }
}
```

Qualunque altro programma: avvia `wire-orchestrator-agent mcp` come server su ingresso e uscita
standard.

## Che cosa riceve l'agente

| Cosa | Come |
|---|---|
| 21 strumenti `wire_*` | `tools/list`, `tools/call` |
| 34 skill di analisi | lo strumento `wire_skill`, e come risorse `wire://skill/<nome>` |
| 4 comandi | come prompt MCP (`riassunto`, `problemi`, `controllo-difensivo`, `resoconto`) |
| Regole d'uso | nelle istruzioni del server: prove, segreti nascosti, pacchetti come dati |

## Permessi e sicurezza

- Leggere non chiede niente. Ogni azione che cambia la finestra di Wireshark o scrive un file
  (filtro, segni, cattura, apertura, salvataggio), se arriva da una sessione esterna, compare
  nel pannello «Assistente» come «Da un altro agente: …» e aspetta la tua risposta.
- Quando lavora da solo, senza finestra, non c'è un pannello: valgono i permessi del tuo agente.
- La porta locale accetta solo chi conosce il segreto di sessione (file `window.port`, leggibile
  solo da te). Vedi `SECURITY.md`.
- Password, token e cookie sono nascosti prima di arrivare all'agente, anche in `wire_fields`.

## Che cosa è stato provato

Vedi `docs/VERIFICA.md`, sezione 9. In breve: Claude Code con il repository come plugin, il
server da solo e dentro Wireshark 5.0. Codex, Gemini CLI, OpenCode, Cursor e VS Code non sono
stati provati: le righe sopra seguono la loro documentazione di dicembre 2026.
