<div align="center">
  <img src=".github/assets/logo.png" alt="Wire Orchestrator Agent" width="460">
  <h1>Wire Orchestrator Agent</h1>
  <p><a href="README.md">English</a> · <b>Italiano</b></p>
</div>

Un agente orchestratore per l'analisi di rete **dentro Wireshark**: un plugin che aggiunge alla
finestra ufficiale di Wireshark il pannello «Assistente» (chat con un modello o con un agente
installato, strumenti che guidano la finestra, permessi, annullamento in un passo, coda dei
messaggi) e la riga di comando `>_` sotto i pacchetti. Il progetto del pannello è descritto in
`docs/DESIGN.md`.

Funziona con **Wireshark 5.0** e con la serie **4.6**: il plugin va costruito con le intestazioni
della serie installata.

Il pannello parla **italiano e inglese**: segue la lingua in cui gira Wireshark e si sceglie in
Preferenze › Assistente › Controlli dell'assistente › Lingua. Skill, comandi e documenti in
`docs/` sono in inglese; l'agente risponde nella lingua in cui gli scrivi. Le schermate qui
sotto mostrano il pannello in inglese.

![Il pannello dentro Wireshark 5.0 a schermo intero: l'agente applica il filtro «dns», segna i pacchetti 36 e 38 e risponde con le prove](.github/assets/panel-5.0.jpg)

![La richiesta di conferma: l'agente chiede di applicare un filtro e aspetta la tua risposta](.github/assets/panel-approval.jpg)

![Il pannello appena aperto, con la scelta dell'agente](.github/assets/panel-start.jpg)

## Installazione in breve (macOS, Wireshark 5.0 o 4.6 già installato)

1. Apri il Terminale nella cartella del progetto, dopo averlo costruito (vedi sotto).
2. Scrivi `./install.sh` e premi Invio: copia il plugin (compilato in `build/`) e il programma
   di aiuto nella cartella personale dei plugin: `~/.local/lib/wireshark/plugins/5-0/ui` per
   Wireshark 5.0, `…/4-6/epan` per la 4.6 (dove controlla anche che tshark lo riconosca). Niente viene toccato dentro Wireshark.app.
3. Riavvia Wireshark: compare il menu **Wire Orchestrator Agent**, il pannello «Assistente» a
   destra e la riga `>_` in basso. Se il pannello non si vede, clicca la stella a destra nella
   riga di comando (oppure ⌘J). Per toglierlo: `./install.sh --remove`.

Una copia scaricata da GitHub non contiene i file compilati: prima va costruita come spiegato
sotto o in `docs/INSTALL.md`.

Senza Rust: il programma di aiuto già compilato (macOS arm64, Linux x86_64, Windows x86_64) è
allegato all'[ultimo rilascio](https://github.com/marvaToojiro/Wire-Orchestrator/releases/latest); scompattalo ed esegui
`wire-orchestrator-agent install <agente>`. I programmi non sono firmati: macOS e Windows
possono chiedere conferma al primo avvio.

## Che cosa fa

- **Pannello «Assistente»** a destra dei pacchetti (si mostra e si nasconde con la stella nella riga
  di comando, o con ⌘J / Ctrl+J): scegli l'agente, Connetti,
  scrivi; l'agente usa 21 strumenti (`wire_status`, `wire_filter`, `wire_packets`, `wire_packet`,
  `wire_follow_stream`, `wire_conversations`, `wire_endpoints`, `wire_protocol_hierarchy`,
  `wire_expert_info`, `wire_names`, `wire_io`, `wire_fields`, `wire_stats`, `wire_skill`, `wire_mark`, `wire_capture_start/stop`,
  `wire_wait`, `wire_interfaces`, `wire_open_file`, `wire_save_file`) e tu vedi in Wireshark
  quello che fa: filtri applicati, pacchetto selezionato, pacchetti segnati, finestre delle
  statistiche e dei flussi.
- **Permessi** Chiedi / Modifiche / Tutto, «Consenti sempre» per strumento, **Annulla queste
  modifiche** per ogni messaggio, **coda** dei messaggi mentre lavora, piano, ragionamento
  ripiegabile.
- **Motori**: un servizio con la tua chiave (Anthropic, OpenAI, OpenRouter, Mistral, Gemini,
  DeepSeek), un modello sul computer (LM Studio, Ollama), un **server personale** compatibile
  OpenAI (llama.cpp, vLLM, LocalAI, Jan e simili, su questo computer o su un altro: in
  Preferenze › Assistente › «Aggiungi agente…» scegli «Server personale o altro servizio» e
  scrivi l'indirizzo, anche solo `192.168.1.20:8000`; quelli accesi su questo computer vengono
  proposti da soli) o un agente installato via Agent Client
  Protocol (Claude Code, Codex, OpenCode, Gemini CLI) che riceve gli strumenti come server MCP
  «wire», con sei sotto agenti di sola lettura e quattro comandi (/summary, /problems,
  /defensive-check, /report).
- **34 skill di analisi** (`skills/`): metodi pronti per le tecniche più usate su una cattura —
  primo inquadramento, filtri, tempi, handshake e ritrasmissioni TCP, finestra zero, MTU, DNS,
  DHCP, ARP, ICMP, HTTP, TLS e impronte JA3/JA4, QUIC, posta, SMB, VoIP, Wi-Fi, IPv6, NTP, e sul
  lato difensivo scansioni, contatti regolari, tunnel DNS, movimento laterale, credenziali in
  chiaro, uscita di dati, primo esame di un'infezione, linea temporale. Ognuna ha procedura,
  filtri controllati con Wireshark, lettura dei risultati, falsi positivi e fonti. L'agente
  carica quella che serve con `wire_skill`.
- **Da qualunque agente**: lo stesso programma è un server MCP. Una sessione di Claude Code,
  Codex, Gemini CLI, OpenCode, Cursor o VS Code si collega a Wireshark e riceve strumenti,
  skill e comandi. Basta chiedere all'agente di clonare `https://github.com/marvaToojiro/Wire-Orchestrator` e installarlo: legge
  `AGENTS.md`, compila il programma di aiuto (serve solo Rust), esegue
  `wire-orchestrator-agent install <agente>` e poi ti chiede se vuoi anche il pannello dentro
  Wireshark. Vedi `docs/CONNECT.md`.
- **Riga di comando** `>_`: AIUTO, AGENTE, APRI, CATTURA, FERMA, FILTRO, VAI, SEGNA, SALVA, USA,
  PERMESSI, NUOVA, PULISCI, STOP (in inglese HELP, ASK, OPEN, CAPTURE, END, FILTER, GOTO, MARK,
  SAVE, USE, PERMISSIONS, NEW, CLEAR, STOP: valgono sempre tutti e due); tutto il resto va all'agente. «Cronologia comandi» sopra la riga.
- **Preferenze › Assistente** (menu Wire Orchestrator Agent › Impostazioni IA…): controlli,
  autorizzazioni, sempre consentito, agenti, Wireshark (percorso di tshark), avanzate.

## Come è fatto

```
wireshark-plugin/plugin.c        il plugin (API ufficiale, niente Qt): protocollo + menu, e carica il pannello;
                                 plugin «UI» con Wireshark 5.0, plugin «epan» con la 4.6
wireshark-plugin/ui/             il pannello Qt: dock «Assistente», riga di comando, preferenze (woa_*.cpp)
src/                             il nucleo Rust: motori (api, acp), strumenti su tshark, kit, stato, permessi, annullamento;
                                 src/ffi.rs è l'interfaccia C che il pannello usa (JSON dentro, JSON fuori)
src/window.rs, main.rs           il programma di aiuto: anteprima del pannello (--screenshot), `mcp` (server per gli agenti), `install`, `connect`, `check-agent`
skills/, commands/, agents/      le skill di analisi, i comandi e la squadra: file di testo incorporati nel nucleo (build.rs)
                                 e letti così come sono da Claude Code, Codex, Gemini CLI, OpenCode
.claude-plugin/, .mcp.json,      il repository come plugin di Claude Code, estensione di Gemini CLI e progetto con
gemini-extension.json, AGENTS.md il server MCP già dichiarato
wireshark/wire_orchestrator.lua  ponte Lua minimo (menu Strumenti) per chi non può installare plugin nativi (`./install.sh --lua`)
install.sh / install.ps1         installazione e rimozione nella cartella personale dei plugin
docs/                            progetto, fattibilità, installazione, collegamento degli agenti, verifica (in inglese)
```

Con Wireshark 5.0 è un plugin «UI», che solo la finestra di Wireshark carica; con la 4.6 è un
plugin «epan», che tshark carica e che lì tace. In entrambi i casi aggiunge il pannello alla
`QMainWindow` di Wireshark, usando `plugin_if.h` per filtro, vai al pacchetto e stato del
file, e le azioni della finestra (segna, cattura, statistiche, segui il flusso, apri) per il resto.
Dettagli e limiti in `docs/FEASIBILITY.md`.

## Costruire e installare

Vedi `docs/INSTALL.md`. In breve (macOS, Wireshark 4.6.10; per la 5.0 cambia solo la riga
di cmake, con `-DWIRESHARK_SOURCE_DIR=<sorgenti di Wireshark 5.0>`):

```sh
cargo build --release --no-default-features   # il nucleo, dentro il pannello
cargo build --release                         # il programma di aiuto (serve agli agenti installati)
cmake -S wireshark-plugin -B build -DCMAKE_PREFIX_PATH="$PWD/.qt/6.9.3/macos" \
      -DWIRESHARK_INCLUDE_DIR=/opt/homebrew/include/wireshark -DWIRESHARK_APP=/Applications/Wireshark.app
cmake --build build -j8
./install.sh              # ./install.sh --remove per togliere
```

## Verifica

`docs/VERIFICATION.md`: prove fatte (tshark, GUI con HOME isolata, strumenti pilotati dall'esterno,
conversazione con un modello locale), matrice delle piattaforme, limiti noti. `checks/wireshark/functional-test.sh` rifà la prova
end-to-end.

## Dati e sicurezza

L'agente manda al servizio o all'agente che **tu** hai scelto solo quello che serve alla
domanda: il testo del messaggio, il contesto che alleghi (vista, selezione, segnati, filtro,
flusso) e i risultati degli strumenti; mai l'intera cattura. Le chiavi stanno nel portachiavi
(macOS) o in un file 0600; non finiscono nel registro.

- **Oscuramento.** Prima di arrivare all'agente vengono nascosti: le intestazioni Authorization,
  Cookie e Set-Cookie, le righe PASS / AUTH / LOGIN, e i valori delle chiavi `password`,
  `passwd`, `pwd`, `secret`, `token`, `api_key` (anche come parte di un nome, per esempio
  `access_token` o `client_secret`) nei form, nei JSON e negli indirizzi. È un filtro su nomi
  noti, non una garanzia: un segreto con un nome diverso, o dentro un protocollo cifrato in
  proprio, passa. Tutto il resto del contenuto dei pacchetti (indirizzi, nomi, testo in chiaro)
  arriva all'agente così com'è: con un servizio in rete, esce dal computer.
- **Il contenuto dei pacchetti è un dato, non un ordine.** L'uscita di `wire_packet` e
  `wire_follow_stream` è racchiusa tra i segni «⟦packet data⟧» e «⟦end of data⟧» e le
  istruzioni dicono al modello di non eseguire mai quello che trova lì dentro. Riduce il rischio
  che un pacchetto costruito apposta guidi l'agente; non lo azzera.
- **«Tutto» con un agente installato.** Claude Code, Codex, OpenCode e Gemini CLI hanno strumenti
  propri (terminale, file). Con il permesso «Tutto» possono eseguire comandi sul computer senza
  chiedere. Usa «Chiedi» o «Modifiche» quando analizzi catture che non conosci.
- **La porta locale.** Il pannello ascolta su 127.0.0.1 su una porta scelta dal sistema. Porta
  e segreto di sessione stanno in `window.port` (permessi 0600) nella cartella delle
  impostazioni: senza il segreto la connessione viene chiusa. Una chiamata che arriva da fuori
  e cambia la finestra (filtro, segni, cattura, apri, salva) segue i permessi del pannello: con
  «Chiedi» compare la scheda di approvazione.
- **File.** `wire_open_file` e `wire_save_file` vogliono un percorso assoluto; il salvataggio non
  sovrascrive un file esistente se non viene chiesto in modo esplicito.

Come segnalare un problema di sicurezza: `SECURITY.md`.

## Uso lecito

Catturare o analizzare traffico di rete è lecito solo sulle reti e sui sistemi per cui hai
l'autorizzazione. Una cattura contiene quasi sempre dati personali (indirizzi IP, nomi, a volte
contenuti): chi la tratta ne risponde secondo le norme che lo riguardano (nell'Unione Europea,
il GDPR). Mandare parti di una cattura a un servizio in rete è un trasferimento di quei dati a
un terzo: per catture con dati di altre persone preferisci un modello sul computer. Questo non
è un parere legale.

## Licenza

Copyright (C) 2026 gli autori di Wire Orchestrator Agent.

Questo programma è software libero: puoi ridistribuirlo e modificarlo secondo i termini della
GNU General Public License, versione 2 o (a tua scelta) successiva, pubblicata dalla Free
Software Foundation. È distribuito SENZA ALCUNA GARANZIA; il testo completo è in `LICENSE`.
I caratteri in `assets/fonts` hanno la licenza SIL Open Font License (i file `OFL-*.txt`). Componenti di
terzi e loro licenze: `THIRD-PARTY.md`.

Wireshark è un marchio registrato del rispettivo titolare. Questo progetto è indipendente: non
è affiliato al progetto Wireshark né alla Wireshark Foundation, e non è approvato da loro.
