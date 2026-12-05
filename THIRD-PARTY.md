# Componenti di terzi

Wire Orchestrator Agent è distribuito con la GNU General Public License, versione 2 o successiva
(`LICENSE`). Questo file elenca ciò che non è degli autori e con quale licenza entra nei programmi.

## Wireshark

Il plugin (`wire_orchestrator.so` e `wire_orchestrator_ui`) si compila con le intestazioni di
Wireshark e si carica nel suo processo. Wireshark è distribuito con la licenza
GPL-2.0-or-later; per questo anche il plugin lo è. Nessun file di Wireshark è copiato in questo
repository né nei pacchetti compilati.

## Qt

Il pannello usa Qt 6 (LGPL-3.0) collegandosi dinamicamente alle librerie Qt già presenti dentro
Wireshark. Qt non viene ridistribuito.

## Caratteri

| Carattere | Dove | Licenza |
|---|---|---|
| IBM Plex Sans, IBM Plex Mono | dentro il pannello e il programma di aiuto | SIL OFL 1.1 (`assets/fonts/OFL-IBMPlex.txt`) |
| Figtree | dentro il programma di aiuto | SIL OFL 1.1 (`assets/fonts/OFL-Figtree.txt`) |
| JetBrains Mono | dentro il programma di aiuto | SIL OFL 1.1 (`assets/fonts/OFL-JetBrainsMono.txt`) |

## Librerie Rust

Dentro il plugin (nucleo costruito con `--no-default-features`): `serde`, `serde_core`,
`serde_json`, `itoa`, `memchr`, `zmij` e, solo in compilazione, `serde_derive`, `syn`, `quote`,
`proc-macro2`, `unicode-ident`. Tutte offrono la licenza MIT (o Unlicense), compatibile con la
GPL versione 2.

Dentro il programma di aiuto (`wire-orchestrator-agent`, che non si collega a Wireshark): egui,
eframe e le loro dipendenze, circa 300 pacchetti. Quasi tutti sono «MIT OR Apache-2.0»; alcuni
sono solo Apache-2.0, che è compatibile con la GPL versione 3 ma non con la sola versione 2: il
programma di aiuto compilato si ridistribuisce quindi secondo la GPL versione 3 o successiva.
L'elenco completo con le versioni si ottiene con `cargo metadata` o `cargo license`.
Le altre licenze presenti tra quei pacchetti, tutte permissive: BSD-2-Clause e BSD-3-Clause
(`arrayref`, `tiny-skia`), ISC (`libloading`), Zlib (`foldhash`, `slotmap`, `zlib-rs`), BSL-1.0
(`clipboard-win`, `error-code`, solo su Windows), Unicode-3.0 (`unicode-ident`). I caratteri
predefiniti di egui (`epaint_default_fonts`) hanno le licenze SIL OFL 1.1 e Ubuntu Font Licence
1.0. Nessun pacchetto ha una licenza che vieta la ridistribuzione o la limita all'uso non
commerciale.

## Marchi

Wireshark è un marchio registrato del rispettivo titolare; questo progetto è indipendente, non
è affiliato al progetto Wireshark né alla Wireshark Foundation, non è approvato da loro e non ne
usa il logo. Le schermate in
`.github/assets/` mostrano la finestra di Wireshark solo per documentare il plugin.
