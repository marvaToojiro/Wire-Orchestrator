# Verifica

Tutte le prove sono state fatte su questo computer (macOS 26, Apple Silicon) con Wireshark 4.6.10
(app in `/Applications`, Qt 6.9.3) e tshark 4.6.10, con una **HOME usa e getta**
(`/tmp/woa-test/home`): il profilo e la cartella dei plugin della persona non sono stati toccati.
Gli script in `checks/wireshark/` ripetono le prove.

## 1. Il plugin si carica (tshark e Wireshark)

| Prova | Comando | Esito |
|---|---|---|
| tshark elenca il plugin | `HOME=/tmp/woa-test/home tshark -G plugins` | `wire_orchestrator.so 1.0.0 dissector …/4-6/epan/wire_orchestrator.so` ✔ |
| Il protocollo è registrato | `tshark -G protocols \| grep "Wire Orch"` | `Wire Orchestrator Agent  WireOrchestrator  wire_orchestrator` ✔ |
| tshark resta silenzioso | `tshark -r tests/sample.pcapng -q` con e senza plugin, stderr a confronto | nessuna riga in più ✔ |
| Wireshark carica il pannello | `checks/wireshark/run-isolated.sh` + foto della finestra | dock «Assistente» a destra, riga `>_` in basso, menu «Wire Orchestrator Agent» nella barra ✔ (`checks/wireshark/plugin-in-wireshark.png`) |
| Nessun errore del plugin nel log di Wireshark | `wireshark-stderr.log` nella HOME usa e getta | solo gli avvisi standard di Wireshark (traduzioni Qt, font «SF Mono») ✔ |

## 2. Gli strumenti guidano davvero la finestra (end-to-end)

`checks/wireshark/functional-test.sh` avvia Wireshark con il plugin, poi parla con il nucleo
**dentro Wireshark** attraverso `wire-orchestrator-agent mcp` (la stessa strada di un agente
installato) e stampa le risposte (`checks/wireshark/functional-test.log`):

| Strumento | Che cosa è successo in Wireshark | Esito |
|---|---|---|
| `wire_status` | file aperto, 125 pacchetti, pacchetto selezionato letti da `plugin_if_get_ws_info` | ✔ |
| `wire_mark [4, 9]` | «Segnati in Wireshark: 2» (contatore `marked_count` di Wireshark) | ✔ |
| `wire_filter "dns"` | filtro applicato con `plugin_if_apply_filter`: «25 pacchetti su 125», la barra del filtro di Wireshark mostra `dns` | ✔ |
| `wire_packets`, `wire_packet 4` | elenco e albero letti con tshark sul file di Wireshark; il pacchetto 4 risulta selezionato in Wireshark (`cf_framenr`) | ✔ |
| `wire_conversations` | tabella delle conversazioni | ✔ |
| `wire_filter "tcp.port == 1910"` | «1 pacchetti su 125», barra di stato di Wireshark «Displayed: 1» | ✔ |
| `wire_filter ""` | filtro tolto, mostrati 125 | ✔ |
| Pannello | le chiamate esterne compaiono nella conversazione come «Da un altro agente: …» | ✔ |

`checks/wireshark/run-driven.sh` ripete la stessa cosa dentro un'unica finestra e la foto
`checks/wireshark/plugin-with-tools.png` la mostra tutta insieme: barra del filtro di Wireshark
con `dns`, «Displayed: 25 · Marked: 2» nella barra di stato, pacchetti 4 e 9 segnati, pacchetto 9
selezionato, e nel pannello le cinque righe «Da un altro agente … completato · Dettagli»
(`checks/wireshark/driven.log`: «Segnati in Wireshark: 2», «Filtro di visualizzazione: dns»).

## 3. Il pannello (lista visiva)

| Elemento | Plugin | Note |
|---|---|---|
| Intestazione: maniglia, «Assistente», nuova chat, ···, riduci, chiudi | ✔ | il dock di Wireshark non ha barra del titolo propria |
| Tendina agente + modello, Connetti/Arresta/Riprova | ✔ | |
| Scelta dell'agente, «Aggiungi agente…», «Aggiorna», testo introduttivo | ✔ | |
| Compositore: +, Chiedi/Modifiche/Tutto, invia/arresta, Metti in coda, Allega vista/selezione, Scegli il contesto | ✔ | larghezza iniziale 360 px |
| Bolle, prosa, ragionamento, schede strumenti, piano, approvazioni, fine turno, coda | ✔ | testi e colori di `MECHANICS.md` |
| Riga `>_` con completamento, storia, Cronologia comandi | ✔ | toolbar in basso |
| Preferenze › Assistente | ✔ | finestra non modale sopra Wireshark |
| Conversazione con un modello dal vivo | non provata qui | nessuna chiave né agente installato in questa sessione |

## 4. Programma di aiuto

`cargo build && cargo test`: 29 prove passano (strumenti su tshark, comandi, kit, oscuramento).
`target/debug/wire-orchestrator-agent --screenshot shots/agent.png` disegna l'anteprima del
pannello senza prendere il fuoco.

## 5. Matrice delle piattaforme

| Piattaforma | Wireshark | Costruito | Caricato in tshark | Pannello nella GUI | Strumenti end-to-end |
|---|---|---|---|---|---|
| macOS 26 arm64 | 4.6.10 (Qt 6.9.3) | ✔ | ✔ | ✔ |
| macOS x86_64 | 4.6.x | non provato (stessa ricetta) | – | – | – |
| Windows 10/11 x86_64 | 4.6.x | non provato (`CMakeLists.txt` prevede `.dll`, `install.ps1`) | – | – | – |
| Linux x86_64 (Ubuntu/Fedora) | 4.6.x | non provato (`.so`, `install.sh`) | – | – | – |
| Wireshark 4.4 o precedenti | – | no: `plugin_want_major/minor` e `proto_register_plugin` sono della 4.6; ricompilare contro le intestazioni della serie voluta | | | |

## 6. Limiti noti

1. Le azioni «segna», «cattura», «statistiche», «segui il flusso», «apri» usano i nomi interni
   della finestra di Wireshark 4.6.10: una versione futura potrebbe rinominarli (il menu, il
   filtro e «vai a» usano l'API ufficiale `plugin_if`).
2. Un pacchetto nascosto dal filtro corrente non si può segnare in Wireshark finché non torna
   visibile (il nucleo lo tiene segnato e lo salva nei .pcapng).
3. Il contatore «Segnati in Wireshark» si aggiorna al poll successivo (250 ms) o alla chiamata
   di strumento successiva.
4. La cattura dal vivo avviata dal pannello usa l'interfaccia scelta in Wireshark (azione
   `actionCaptureStart`); l'interfaccia indicata allo strumento vale per la cattura con dumpcap
   dell'anteprima.
5. Non pubblicato su GitHub da qui: non ci sono `gh` né credenziali sul computer; il repository
   è pronto in `app/` (`git init`, `.gitignore`, LICENSE, README, workflow CI) e una copia
   pulita (solo i file versionati) è sulla Scrivania in `~/Desktop/wire-orchestrator-agent`:
   da lì `git remote add origin <url> && git push -u origin main` lo pubblica.
