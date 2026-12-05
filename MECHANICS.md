# Meccaniche di Wire Orchestrator Agent

Valori che governano il comportamento e l'aspetto, con il punto del codice che li fissa;
«Wireshark» = intestazioni e prove su Wireshark 5.0.0 e 4.6.10.

## Pannello

| Meccanica | Valore | Fonte |
|---|---|---|
| Larghezza iniziale del dock | 360 px (min 330, max 560 nell'anteprima) | `src/dock.rs`, `src/state.rs` |
| Scorciatoia mostra/nascondi | ⌘J (Ctrl+J) | `src/dock.rs`, `src/state.rs` |
| Nuova chat | ⌘⇧L, con conferma se la conversazione non è vuota | `src/dock.rs`, `src/state.rs` |
| Aggiornamento del pannello | ogni 250 ms (poll del nucleo); ridisegno del transcript solo quando cambia la sua impronta | scelta: pari al repaint dell'anteprima egui |
| Permessi | `ask` (Chiedi) / `wire` (Modifiche) / `all` (Tutto); predefinito Chiedi | `src/dock.rs`, `src/state.rs` |
| Strumenti che chiedono con «Modifiche» | solo quelli non-`wire_*` (comandi dell'agente installato) | `src/dock.rs`, `src/state.rs` |
| Annullamento | una fotografia per messaggio (file/cattura, filtro, segni e commenti, selezione), un passo | `src/dock.rs`, `src/state.rs` |
| Coda | Invio → in coda; ⌘Invio → arresta e invia subito | `src/dock.rs`, `src/state.rs` |
| Passi per turno | 0 = predefinito del motore (`api::DEFAULT_STEPS`); 1..200 | `src/dock.rs`, `src/state.rs` |
| Ragionamento | ripiegato per impostazione predefinita | `src/dock.rs`, `src/state.rs` |

## Strumenti (nucleo su tshark)

| Meccanica | Valore | Fonte |
|---|---|---|
| Strumenti | 21 `wire_*` + `squadra` + `piano` | `src/tools.rs`, `src/kit.rs` |
| Sotto agenti | 6 di sola lettura, con i 13 strumenti di lettura | `src/tools.rs`, `src/kit.rs` |
| Skill | 34, file `skills/<nome>/SKILL.md` incorporati alla compilazione; nelle istruzioni solo l'elenco, il testo con `wire_skill` | `build.rs`, `src/kit.rs` |
| `wire_fields` | da 1 a 8 campi, predefinito 100 righe, massimo 1000; `group` conta le combinazioni | `src/tools.rs` |
| `wire_stats` | 22 statistiche di tshark, elenco chiuso | `src/tools.rs` (`STATS`) |
| Filtri di `wire_packets`, `wire_fields`, `wire_io` | tshark in due passate (`-2`), come la finestra di Wireshark | `src/tshark.rs` |
| Server MCP | strumenti, skill come risorse `wire://skill/<nome>`, comandi come prompt; da solo se Wireshark è chiuso | `src/bridge.rs` |
| `wire_packets` | predefinito 60 righe, massimo 500 | `src/tools.rs`, `src/kit.rs` |
| `wire_follow_stream` | massimo 16 000 byte predefinito | `src/tools.rs`, `src/kit.rs` |
| `wire_wait` | al massimo 60 s | `src/tools.rs`, `src/kit.rs` |
| Campi letti da tshark | `-T fields` con separatori `\u{1f}`/`\u{1e}`; albero con `-T pdml`; byte con `-T json -x` | Wireshark: `tshark -G`/man |
| Oscuramento | Authorization, Cookie, Set-Cookie, righe PASS/AUTH/LOGIN, chiavi password/passwd/pwd/secret/token/api_key (anche dentro un nome) in form, JSON e indirizzi | scelta di sicurezza (`src/redact.rs`) |
| Delimitazione dei dati | uscita di `wire_packet` e `wire_follow_stream` tra «⟦dati dai pacchetti⟧» e «⟦fine dei dati⟧» | scelta di sicurezza (`src/tools.rs`) |
| Tempo massimo di tshark, dumpcap, editcap | 180 s (`WIRE_TSHARK_TIMEOUT_S`), uscita fino a 512 MB | `src/tshark.rs` |
| Porta locale | 127.0.0.1, segreto di sessione in `window.port` (0600); approvazione dal pannello entro 100 s | `src/bridge.rs`, `src/state.rs` |

## Wireshark (plugin)

| Meccanica | Valore | Fonte |
|---|---|---|
| Serie di Wireshark | 5.0 (plugin «UI», `uiqt_register_plugin`, cartella `5-0/ui`) e 4.6 (plugin «epan», cartella `4-6/epan`); `plugin_want_major/minor` dalle intestazioni | Wireshark `ws_version.h`, `tshark -G folders` |
| Tipo di plugin | dissettore (`WS_PLUGIN_DESC_DISSECTOR`), protocollo `wire_orchestrator` | Wireshark `wsutil/plugins.h`, verificato con `tshark -G plugins` |
| Riconoscimento della GUI | `dlsym(RTLD_DEFAULT, "_ZN12QApplication4execEv")` (macOS/Linux), `GetModuleHandle("Qt6Widgets.dll")` (Windows) | scelta; verificato: tshark tace, la GUI carica il pannello |
| Qt del pannello | 6.9.3, quello dentro Wireshark.app (`@executable_path/../Frameworks`) | Wireshark `otool -L Wireshark` |
| Stato della finestra | `plugin_if_get_ws_info` (file, conteggio, frame), `plugin_if_get_capture_file` (filtro, segnati, mostrati) | Wireshark `epan/plugin_if.h`, `cfile.h` |
| Filtro / vai a | `plugin_if_apply_filter(filter, true)`, `plugin_if_goto_frame(n)` | Wireshark `plugin_if.h` |
| Segna / cattura / statistiche / flussi / salva | azioni `actionEditMarkSelected`, `actionCaptureStart/Stop`, `actionStatisticsConversations/Endpoints/ProtocolHierarchy/IOGraph/ResolvedAddresses`, `actionAnalyzeExpertInfo`, `actionAnalyzeFollowTCPStream/UDPStream`, `actionFileSaveAs`; apertura con lo slot `openCaptureFile` | Wireshark: nomi nella `QMainWindow` di 4.6.10 (non API stabile, vedi FATTIBILITA) |
| Porta del nucleo | TCP su 127.0.0.1, porta libera, scritta in `window.port` nella cartella delle impostazioni | `src/bridge.rs` |

## Stile (tavolozza e caratteri del pannello)

| Meccanica | Valore | Fonte |
|---|---|---|
| Sfondo pannello / scheda / campo | #1e2128 / #272b34 / #1c1f26 | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Bordo / righello | #3f4552 / #353b47 | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Testo / attenuato / tenue | #dee2e8 / #b4bbc8 / #949ba8 | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Accento / accento morbido / testo selezionato | #3a88ee / #2a466e / #9cc7f5 | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Riuscito / errore / avviso | #8fdb9a (#2c4a33) / #f06460 (#6e3236) / #ecaa46 | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Carattere | IBM Plex Sans 400/500/600; Plex Mono per codice; messaggi 13 pt, etichette 12,5 pt, didascalie 11,5 pt, piccole 11 pt | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Riga di comando | tela #22282f, barra #363f4d bordo #555f70 alta 26 px, larghezza 60 % (360..760), prompt `>_` mono 12,5 pt, suggerimento #878d96 | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Pulsante invia | cerchio Ø30 px accento, freccia; «stop» quadrato 9 px | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
| Segno di stato strumenti | Ø15 px: cerchio vuoto, arco che gira (40 ms), spunta verde, × rossa | `src/style.rs`, `wireshark-plugin/ui/woa_style.cpp` |
