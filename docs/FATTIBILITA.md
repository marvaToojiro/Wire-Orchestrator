# Fattibilità: come mettere l'agente dentro Wireshark

Obiettivo: il pannello e le funzioni dell'orchestratore **dentro la finestra ufficiale di
Wireshark**, come plugin installabile, su macOS, Windows e Linux.

## Versioni considerate

| | Versione | Dove |
|---|---|---|
| Wireshark (app) | 4.6.10, Qt 6.9.3, Lua 5.4.7 | `/Applications/Wireshark.app` |
| tshark (Homebrew) | 4.6.10, Lua 5.5.1 | `/opt/homebrew/bin/tshark`, intestazioni in `/opt/homebrew/include/wireshark` |
| API dei plugin | `plugin_version`, `plugin_want_major/minor`, `plugin_register`, `plugin_describe` (4.6: registrazione via `proto_register_plugin`) | `wsutil/plugins.h`, `epan/proto.h` |
| Ponte verso la GUI | `epan/plugin_if.h`: `ext_menubar_*`, `ext_toolbar_*`, `plugin_if_apply_filter`, `plugin_if_goto_frame`, `plugin_if_get_ws_info`, `plugin_if_get_frame_data`, `plugin_if_get_capture_file` | idem |

## Le strade possibili

| Strada | Pannello dentro Wireshark? | Filtro / vai a / segna | Cattura, statistiche | Stabilità | Esito |
|---|---|---|---|---|---|
| **A. Plugin Lua** | No (solo TextWindow e dialoghi) | filtro sì; vai a / segna no | Dumper sì; niente timer, niente percorso del file aperto | API ufficiale, stabile | Scartata come soluzione principale (resta `wireshark/wire_orchestrator.lua` come ponte minimo) |
| **B. Plugin epan in C + ext_toolbar** | No: la toolbar ufficiale ha solo pulsanti, caselle, stringhe, selettori | sì (plugin_if) | solo via menu | API ufficiale | Insufficiente per la chat |
| **C. Programma compagno** | No (finestra a parte) | tramite Lua / socket | sì (tshark, dumpcap) | stabile | Scartata dalla persona: non è «dentro Wireshark» |
| **D. Plugin epan in C che, nella GUI, carica una libreria Qt** | **Sì**: `QDockWidget` nella `QMainWindow` di Wireshark + barra in basso | filtro e vai a: plugin_if; segna: azione `actionEditMarkSelected`; file: slot `openCaptureFile` | cattura: `actionCaptureStart/Stop`; statistiche: `actionStatistics*`, `actionAnalyzeExpertInfo`; flussi: `actionAnalyzeFollow*` | la parte Qt poggia su nomi interni della finestra (non API stabile): verificata su 4.6.10 | **Scelta** |

### Perché D è praticabile

- Il plugin (`wire_orchestrator.so`) è un normale plugin dissettore scritto solo con l'API
  pubblica: non collega Qt e, in tshark, registra il protocollo e tace (verificato:
  `tshark -G plugins` lo elenca, nessuna riga in più su stderr).
- Nella GUI il plugin si accorge che Qt è caricato nel processo (`dlsym` di
  `QApplication::exec`) e carica `wire_orchestrator_ui/libwire_orchestrator_ui.dylib`, che si
  collega ai framework Qt **dell'app stessa** (`@executable_path/../Frameworks`): niente seconda
  copia di Qt, stessa versione per costruzione. Per questo si compila contro lo stesso Qt 6.9.3
  con cui è costruito Wireshark 4.6.10 (scaricato con `aqtinstall`, non quello di Homebrew che è
  più nuovo).
- La libreria aspetta la finestra principale, aggiunge il dock «Assistente» a destra e la riga di
  comando come toolbar in basso; il nucleo in Rust (stesso codice dell'anteprima) è dentro la
  libreria come `staticlib` con un'interfaccia C (JSON).
- Gli strumenti dell'agente leggono la cattura aperta con tshark/editcap/dumpcap (il motore di
  Wireshark) sul file che Wireshark dice di avere aperto (`plugin_if_get_ws_info`).

### Limiti noti (documentati, non nascosti)

1. Nomi interni (`actionEditMarkSelected`, `actionCaptureStart`, `openCaptureFile`…): se una
   futura versione li cambia, quelle azioni smettono di funzionare; il resto (menu, filtro, vai a)
   resta sull'API ufficiale. La matrice in `docs/VERIFICA.md` dice su quali versioni è provato.
2. Il plugin va ricompilato per ogni serie di Wireshark (4.6 → cartella `4-6/epan`, 5.0 →
   `5-0/ui`); `plugin_want_major/minor` lo fanno rifiutare dalle altre. Dalla 5.0 l'interfaccia
   per i plugin (`plugin_if.h`) è in una libreria della sola finestra, e il plugin è di tipo «UI».
3. Segnare un pacchetto usa la selezione: un pacchetto nascosto dal filtro corrente non si può
   segnare finché non torna visibile (il nucleo lo segna comunque nel proprio registro e lo
   propone al salvataggio).
4. La cattura dal vivo dentro Wireshark parte con l'interfaccia scelta in Wireshark; la cattura
   con dumpcap del nucleo resta disponibile per l'anteprima e il server MCP.
5. Windows e Linux: la stessa architettura (DLL / .so, `GetModuleHandle("Qt6Widgets.dll")` o
   `dlsym`), ma qui si è potuto costruire e provare solo macOS arm64.

## Piattaforme

| Piattaforma | Costruito | Provato | Note |
|---|---|---|---|
| macOS 26 arm64, Wireshark 4.6.10 | sì | sì (tshark e GUI, HOME isolata) | Qt 6.9.3 via aqtinstall |
| Windows x86_64 | no (CMake pronto: `.dll`, `install.ps1`) | no | serve Wireshark 4.6 + Qt 6.9.3 msvc e Visual Studio |
| Linux x86_64 | no (CMake pronto: `.so`, `install.sh`) | no | serve `wireshark-dev` 4.6 e Qt 6 della stessa serie della distribuzione |
