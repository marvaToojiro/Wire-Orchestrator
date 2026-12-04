# Costruire, installare, rimuovere

## In breve, senza compilare

Se hai già i due file compilati (nella cartella `build/` dopo cmake, oppure nel bundle `dist/`
che contiene `wire_orchestrator.so`, `wire_orchestrator_ui/libwire_orchestrator_ui.dylib` e
`install.sh`), basta:

```sh
cd <cartella del progetto o del bundle>
./install.sh            # installa per il tuo utente e controlla con tshark
```

poi riavvia Wireshark. `./install.sh --rimuovi` lo toglie. Lo script non chiede la password e
non tocca Wireshark.app: scrive solo nella tua cartella personale dei plugin.

## Che cosa viene installato

Nella cartella personale dei plugin di Wireshark (mai dentro Wireshark.app):

```
~/.local/lib/wireshark/plugins/4-6/epan/            (macOS, Linux)
%APPDATA%\Wireshark\plugins\4.6\epan\                (Windows)
  wire_orchestrator.so|.dll                          il plugin (API ufficiale, nessun Qt)
  wire_orchestrator_ui/libwire_orchestrator_ui.*     il pannello Qt con il nucleo Rust dentro
```

Le impostazioni e il registro dell'agente vanno in
`~/Library/Application Support/Wire Orchestrator Agent` (macOS), `%APPDATA%\Wire Orchestrator
Agent` (Windows), `~/.config/wire-orchestrator-agent` (Linux). Le chiavi dei servizi stanno nel
portachiavi (macOS) o in `keys.json` con permessi 0600.

## Requisiti per costruire

- Rust (cargo) 1.85 o più recente.
- CMake 3.20+, un compilatore C/C++ (Xcode CLT, MSVC, gcc/clang).
- Le intestazioni di Wireshark 4.6 (`ws_version.h` e `epan/`): su macOS `brew install wireshark`
  le mette in `/opt/homebrew/include/wireshark`; su Linux il pacchetto `wireshark-dev`; su Windows
  la cartella `include` del pacchetto di sviluppo di Wireshark.
- Qt 6 **della stessa versione con cui è costruito il Wireshark installato** (4.6.10 → Qt 6.9.3).
  Su macOS: `pip3 install aqtinstall && aqt install-qt mac desktop 6.9.3 --outputdir .qt`.
  Il pannello si collega ai framework dentro Wireshark.app: Qt serve solo per compilare.
- GLib (`glib-2.0`), già presente con Wireshark/Homebrew.

## Costruire

```sh
cd app
cargo build --release --no-default-features        # il nucleo: target/release/libwire_orchestrator_core.a
cmake -S wireshark-plugin -B build \
      -DCMAKE_PREFIX_PATH="$PWD/.qt/6.9.3/macos" \
      -DWIRESHARK_INCLUDE_DIR=/opt/homebrew/include/wireshark \
      -DWIRESHARK_APP=/Applications/Wireshark.app
cmake --build build -j8
```

Risultato: `build/wire_orchestrator.so` e `build/wire_orchestrator_ui/libwire_orchestrator_ui.dylib`.

Linux: `-DWIRESHARK_INCLUDE_DIR=/usr/include/wireshark`, Qt della distribuzione in
`CMAKE_PREFIX_PATH`. Windows: generatore Visual Studio, `-DCMAKE_PREFIX_PATH=C:\Qt\6.9.3\msvc2022_64`,
`-DWIRESHARK_INCLUDE_DIR=<wireshark-dev>\include`, `-DWIRESHARK_LINK_LIBS=<wireshark-dev>\lib\wireshark.lib;<...>\wsutil.lib`,
poi `cmake --build build --config Release`.

Il programma di aiuto (`cargo build`, con la finestra di anteprima e il server MCP per gli agenti
installati) si costruisce con le funzionalità predefinite: `target/debug/wire-orchestrator-agent`.

## Installare

```sh
./install.sh            # macOS e Linux
.\install.ps1           # Windows (PowerShell)
```

Lo script copia i due file nella cartella personale dei plugin della versione di Wireshark
trovata e controlla che `tshark -G plugins` elenchi `wire_orchestrator`. Riavvia Wireshark: compare
il menu **Wire Orchestrator Agent** (Mostra o nascondi il pannello, Nuova chat, Cronologia comandi,
Impostazioni IA…, Informazioni), il pannello «Assistente» a destra (⌘J) e la riga `>_` in basso.

Per una prova senza toccare il proprio profilo: `./install.sh --dest /tmp/prova/.local/lib/wireshark/plugins/4-6/epan`
e `HOME=/tmp/prova /Applications/Wireshark.app/Contents/MacOS/Wireshark` (è quello che fa
`checks/wireshark/run-isolated.sh`).

## Rimuovere

```sh
./install.sh --rimuovi
.\install.ps1 -Rimuovi
```

Toglie i due file dalla cartella dei plugin. Le impostazioni dell'agente (e le chiavi nel
portachiavi, voce «Wire Orchestrator Agent») restano finché non le cancelli tu.

## Collegare un agente installato (Claude Code, Codex, OpenCode, Gemini CLI)

Il pannello li trova da solo se sono nel PATH; gli strumenti arrivano loro come server MCP
«wire» (`wire-orchestrator-agent mcp`), che parla con il nucleo dentro Wireshark sulla porta
scritta in `window.port` nella cartella delle impostazioni. Il programma di aiuto deve quindi
essere nel PATH (o indicato nelle impostazioni dell'agente) per questo uso.
