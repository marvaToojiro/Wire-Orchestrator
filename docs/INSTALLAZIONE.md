# Costruire, installare, rimuovere

## In breve, senza compilare

Se hai già i file compilati (nella cartella `build/` dopo cmake, oppure in un archivio prodotto
dalla CI che contiene `wire_orchestrator.so`, `wire_orchestrator_ui/` e `install.sh`), basta:

```sh
cd <cartella del progetto o del bundle>
./install.sh            # installa per il tuo utente e controlla con tshark
```

poi riavvia Wireshark. `./install.sh --rimuovi` lo toglie. Lo script non chiede la password e
non tocca Wireshark.app: scrive solo nella tua cartella personale dei plugin.

## Che cosa viene installato

Nella cartella personale dei plugin di Wireshark (mai dentro Wireshark.app):

```
~/.local/lib/wireshark/plugins/5-0/ui/              (macOS, Linux; Wireshark 5.0)
~/.local/lib/wireshark/plugins/4-6/epan/            (macOS, Linux; Wireshark 4.6)
%APPDATA%\Wireshark\plugins\5.0\ui\  o  \4.6\epan\   (Windows)
  wire_orchestrator.so|.dll                          il plugin (API ufficiale, nessun Qt)
  wire_orchestrator_ui/libwire_orchestrator_ui.*     il pannello Qt con il nucleo Rust dentro
  wire_orchestrator_ui/wire-orchestrator-agent       il programma di aiuto (se è stato compilato)
```

Le impostazioni e il registro dell'agente vanno in
`~/Library/Application Support/Wire Orchestrator Agent` (macOS), `%APPDATA%\Wire Orchestrator
Agent` (Windows), `~/.config/wire-orchestrator-agent` (Linux). Le chiavi dei servizi stanno nel
portachiavi (macOS) o in `keys.json` con permessi 0600.

## Requisiti per costruire

- Rust (cargo) 1.85 o più recente.
- CMake 3.20+, un compilatore C/C++ (Xcode CLT, MSVC, gcc/clang).
- Le intestazioni della **stessa serie** del Wireshark installato. Per la 5.0, finché non c'è un
  pacchetto di sviluppo, bastano i sorgenti scompattati di quella versione
  (`wireshark-5.0.x.tar.xz` da wireshark.org): si leggono solo le intestazioni, non si compila
  Wireshark. Per la 4.6 (`ws_version.h` e `epan/`): su macOS `brew install wireshark`
  le mette in `/opt/homebrew/include/wireshark`; su Linux il pacchetto `wireshark-dev`; su Windows
  la cartella `include` del pacchetto di sviluppo di Wireshark.
- Qt 6, di una versione **non più recente** di quella con cui è costruito il Wireshark installato
  (4.6.10 → Qt 6.9.3; Wireshark 5.0.0 usa Qt 6.12.1, e il pannello compilato con Qt 6.9.3 ci
  gira: provato).
  Su macOS, in un ambiente virtuale (il Python di Homebrew rifiuta i pacchetti installati fuori):
  `python3 -m venv .aqt-venv && .aqt-venv/bin/pip install aqtinstall && .aqt-venv/bin/python -m aqt install-qt mac desktop 6.9.3 --outputdir .qt`.
  Il pannello si collega ai framework dentro Wireshark.app: Qt serve solo per compilare.
- GLib (`glib-2.0`), già presente con Wireshark/Homebrew.

## Costruire

```sh
cargo build --release --no-default-features        # il nucleo: target/release/libwire_orchestrator_core.a
cargo build --release                              # il programma di aiuto: target/release/wire-orchestrator-agent
cmake -S wireshark-plugin -B build \
      -DCMAKE_PREFIX_PATH="$PWD/.qt/6.9.3/macos" \
      -DWIRESHARK_INCLUDE_DIR=/opt/homebrew/include/wireshark \
      -DWIRESHARK_APP=/Applications/Wireshark.app
cmake --build build -j8
```

Risultato: `build/wire_orchestrator.so` e `build/wire_orchestrator_ui/libwire_orchestrator_ui.dylib`.

Per **Wireshark 5.0** la riga di cmake diventa:

```sh
cmake -S wireshark-plugin -B build \
      -DCMAKE_PREFIX_PATH="$PWD/.qt/6.9.3/macos" \
      -DWIRESHARK_SOURCE_DIR=/percorso/di/wireshark-5.0.0 \
      -DWIRESHARK_APP=/Applications/Wireshark.app
```

Con le intestazioni della 5.0 il plugin diventa un plugin «UI» (cartella `5-0/ui`): lo carica solo
la finestra di Wireshark, tshark non lo vede. Un plugin costruito per una serie non si carica
nell'altra.

Linux: `-DWIRESHARK_INCLUDE_DIR=/usr/include/wireshark`, Qt della distribuzione in
`CMAKE_PREFIX_PATH`. Windows: generatore Visual Studio, `-DCMAKE_PREFIX_PATH=C:\Qt\6.9.3\msvc2022_64`,
`-DWIRESHARK_INCLUDE_DIR=<wireshark-dev>\include`, `-DWIRESHARK_LINK_LIBS=<wireshark-dev>\lib\wireshark.lib;<...>\wsutil.lib`,
poi `cmake --build build --config Release`.

Il programma di aiuto (`cargo build --release`, con la finestra di anteprima e il server MCP per
gli agenti installati) si costruisce con le funzionalità predefinite:
`target/release/wire-orchestrator-agent`. Anche `cargo build --release --no-default-features`
ne lascia uno, più leggero: ha il server MCP, `installa`, `collega` e `prova-agente`, ma non la
finestra di anteprima (che serve al ponte Lua e a `--screenshot`). Per questo, nell'ordine dei
comandi qui sopra, quello completo viene per ultimo. Serve solo per gli agenti installati (Claude Code,
Codex, OpenCode, Gemini CLI) e per il ponte Lua; i servizi con chiave e i modelli sul computer
funzionano anche senza.

## Installare

```sh
./install.sh            # macOS e Linux
.\install.ps1           # Windows (PowerShell)
```

Lo script cerca Wireshark in `/Applications`, in `~/Applications` e poi nel PATH, copia i due
file e, se c'è, il programma di aiuto nella cartella personale dei plugin della versione trovata
e, con la 4.6, controlla che `tshark -G plugins` elenchi `wire_orchestrator` (con la 5.0 lo si
vede in Aiuto › Informazioni su Wireshark › Plugin). Riavvia Wireshark: compare
il menu **Wire Orchestrator Agent** (Mostra o nascondi il pannello, Nuova chat, Cronologia comandi,
Impostazioni IA…, Informazioni), il pannello «Assistente» a destra (⌘J) e la riga `>_` in basso.
Se vedi la riga ma non il pannello, clicca la stella a destra nella riga di comando.

Per una prova senza toccare il proprio profilo: `./install.sh --dest /tmp/prova/.local/lib/wireshark/plugins/4-6/epan`
e `HOME=/tmp/prova /Applications/Wireshark.app/Contents/MacOS/Wireshark` (è quello che fa
`checks/wireshark/run-isolated.sh`).

## Senza plugin nativo: il ponte Lua

Dove non si può installare un plugin nativo, `./install.sh --lua` (`.\install.ps1 -Lua`) copia
solo `wireshark/wire_orchestrator.lua` nella cartella dei plugin Lua e scrive accanto
`agent_path.txt` con il percorso del programma di aiuto. In Wireshark compare la voce
Strumenti › Wire Orchestrator Agent, che apre l'agente in una finestra accanto: in questa
modalità filtri e segni non si applicano da soli alla finestra di Wireshark.

## Rimuovere

```sh
./install.sh --rimuovi
.\install.ps1 -Rimuovi
```

Toglie il plugin, il programma di aiuto e il ponte Lua dalla cartella dei plugin. Le impostazioni dell'agente (e le chiavi nel
portachiavi, voce «Wire Orchestrator Agent») restano finché non le cancelli tu.

## Collegare un agente installato (Claude Code, Codex, OpenCode, Gemini CLI)

Il pannello li trova da solo se sono nel PATH; gli strumenti arrivano loro come server MCP
«wire» (`wire-orchestrator-agent mcp`), che parla con il nucleo dentro Wireshark sulla porta
locale. Porta e segreto di sessione sono scritti in `window.port` (permessi 0600) nella cartella
delle impostazioni: chi non ha il segreto viene rifiutato. Il programma di aiuto viene cercato
in quest'ordine: variabile `WIRE_AGENT_HELPER`, accanto al pannello (dove lo mette
`install.sh`), PATH. Se manca, il pannello lo dice al momento di collegare l'agente.

Un agente avviato fuori dal pannello (per esempio Claude Code dal terminale con il server MCP
«wire» configurato a mano) può leggere liberamente; per filtri, segni, catture, apri e salva
valgono i permessi scelti nel pannello, e con «Chiedi» compare la scheda «Da un altro agente».
