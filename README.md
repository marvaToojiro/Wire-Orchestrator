# Wire Orchestrator Agent

Un agente orchestratore per l'analisi di rete **dentro Wireshark**: un plugin che aggiunge alla
finestra ufficiale di Wireshark il pannello «Assistente» (chat con un modello o con un agente
installato, strumenti che guidano la finestra, permessi, annullamento in un passo, coda dei
messaggi) e la riga di comando `>_` sotto i pacchetti. Il progetto del pannello è descritto in
`docs/PROGETTO.md`.

![Il pannello dentro Wireshark 4.6](checks/wireshark/plugin-in-wireshark.png)

![Gli strumenti al lavoro: filtro «dns» applicato, pacchetti 4 e 9 segnati, le righe nel pannello](checks/wireshark/plugin-with-tools.png)

## Installazione in breve (macOS, Wireshark 4.6 già installato)

1. Apri il Terminale nella cartella del progetto (`app/`, oppure la copia sulla Scrivania
   `~/Desktop/wire-orchestrator-agent` dopo averci messo dentro i file compilati).
2. Scrivi `./install.sh` e premi Invio: copia il plugin (già compilato in `build/` o in `dist/`)
   nella cartella personale dei plugin, `~/.local/lib/wireshark/plugins/4-6/epan`, e controlla
   che tshark lo riconosca. Niente viene toccato dentro Wireshark.app.
3. Riavvia Wireshark: compare il menu **Wire Orchestrator Agent**, il pannello «Assistente» a
   destra (⌘J) e la riga `>_` in basso. Per toglierlo: `./install.sh --rimuovi`.

Se la cartella non contiene i file compilati (per esempio una copia scaricata da GitHub), prima
va costruito come spiegato sotto o in `docs/INSTALLAZIONE.md`; su questo Mac il bundle pronto è
in `app/dist/`.

## Che cosa fa

- **Pannello «Assistente»** a destra dei pacchetti (⌘J / Ctrl+J): scegli l'agente, Connetti,
  scrivi; l'agente usa 18 strumenti (`wire_status`, `wire_filter`, `wire_packets`, `wire_packet`,
  `wire_follow_stream`, `wire_conversations`, `wire_endpoints`, `wire_protocol_hierarchy`,
  `wire_expert_info`, `wire_names`, `wire_io`, `wire_mark`, `wire_capture_start/stop`,
  `wire_wait`, `wire_interfaces`, `wire_open_file`, `wire_save_file`) e tu vedi in Wireshark
  quello che fa: filtri applicati, pacchetto selezionato, pacchetti segnati, finestre delle
  statistiche e dei flussi.
- **Permessi** Chiedi / Modifiche / Tutto, «Consenti sempre» per strumento, **Annulla queste
  modifiche** per ogni messaggio, **coda** dei messaggi mentre lavora, piano, ragionamento
  ripiegabile.
- **Motori**: un servizio con la tua chiave (Anthropic, OpenAI, OpenRouter, Mistral, Gemini,
  DeepSeek), un modello sul computer (LM Studio, Ollama) o un agente installato via Agent Client
  Protocol (Claude Code, Codex, OpenCode, Gemini CLI) che riceve gli strumenti come server MCP
  «wire», con sei sotto agenti di sola lettura, due skill e quattro comandi (/riassunto,
  /problemi, /controllo-difensivo, /resoconto).
- **Riga di comando** `>_`: AIUTO, AGENTE, APRI, CATTURA, FERMA, FILTRO, VAI, SEGNA, SALVA, USA,
  PERMESSI, NUOVA, PULISCI, STOP; tutto il resto va all'agente. «Cronologia comandi» sopra la riga.
- **Preferenze › Assistente** (menu Wire Orchestrator Agent › Impostazioni IA…): controlli,
  autorizzazioni, sempre consentito, agenti, Wireshark (percorso di tshark), avanzate.

## Come è fatto

```
wireshark-plugin/plugin.c        il plugin epan (API ufficiale, niente Qt): protocollo + menu; nella GUI carica il pannello
wireshark-plugin/ui/             il pannello Qt: dock «Assistente», riga di comando, preferenze (woa_*.cpp)
src/                             il nucleo Rust: motori (api, acp), strumenti su tshark, kit, stato, permessi, annullamento;
                                 src/ffi.rs è l'interfaccia C che il pannello usa (JSON dentro, JSON fuori)
src/window.rs, main.rs           il programma di aiuto: anteprima del pannello (--screenshot), `mcp` (server per gli agenti), `prova-agente`
wireshark/wire_orchestrator.lua  ponte Lua minimo (menu Strumenti) per chi non può installare plugin nativi
install.sh / install.ps1         installazione e rimozione nella cartella personale dei plugin
docs/                            progetto, fattibilità, installazione, verifica
```

Il plugin tace in tshark; nella GUI si accorge che Qt è caricato e aggiunge il pannello alla
`QMainWindow` di Wireshark, usando `epan/plugin_if.h` per filtro, vai al pacchetto e stato del
file, e le azioni della finestra (segna, cattura, statistiche, segui il flusso, apri) per il resto.
Dettagli e limiti in `docs/FATTIBILITA.md`.

## Costruire e installare

Vedi `docs/INSTALLAZIONE.md`. In breve (macOS, Wireshark 4.6.10):

```sh
cargo build --release --no-default-features
cmake -S wireshark-plugin -B build -DCMAKE_PREFIX_PATH="$PWD/.qt/6.9.3/macos" \
      -DWIRESHARK_INCLUDE_DIR=/opt/homebrew/include/wireshark -DWIRESHARK_APP=/Applications/Wireshark.app
cmake --build build -j8
./install.sh              # ./install.sh --rimuovi per togliere
```

## Verifica

`docs/VERIFICA.md`: prove fatte (tshark, GUI con HOME isolata, strumenti pilotati dall'esterno),
matrice delle piattaforme, limiti noti. `checks/wireshark/functional-test.sh` rifà la prova
end-to-end.

## Dati e sicurezza

L'agente manda al servizio o all'agente che **tu** hai scelto solo quello che serve alla
domanda: il testo del messaggio, il contesto che alleghi (vista, selezione, segnati, filtro,
flusso) e i risultati degli strumenti; mai l'intera cattura. Le chiavi stanno nel portachiavi
(macOS) o in un file 0600; non finiscono nel registro. Credenziali riconosciute nei pacchetti
(Authorization, cookie, password nei form) vengono oscurate prima di mostrarle all'agente.

## Licenza

Copyright (C) 2026 gli autori di Wire Orchestrator Agent.

Questo programma è software libero: puoi ridistribuirlo e modificarlo secondo i termini della
GNU General Public License, versione 2 o (a tua scelta) successiva, pubblicata dalla Free
Software Foundation. È distribuito SENZA ALCUNA GARANZIA; il testo completo è in `LICENSE`.
I caratteri in `assets/fonts` hanno la licenza SIL Open Font License (i file `OFL-*.txt`). Componenti di
terzi e loro licenze: `THIRD-PARTY.md`.

Wireshark è un marchio registrato del rispettivo titolare. Questo progetto è indipendente: non
è affiliato al progetto Wireshark né alla Wireshark Foundation, e non è approvato da loro.
