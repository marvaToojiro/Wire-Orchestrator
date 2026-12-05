# Contribuire

Grazie per l'interesse. Qualche regola, poche e semplici.

## Prima di cominciare

- Per un difetto o una proposta apri una segnalazione e descrivi che cosa succede, che cosa ti
  aspettavi e su quale sistema (Wireshark, sistema operativo, motore).
- Per un problema di sicurezza segui `SECURITY.md`, non una segnalazione pubblica.
- Non allegare catture con dati di altre persone: usa `tests/sample.pcapng` o una cattura
  costruita apposta (`text2pcap`).

## Costruire e provare

```sh
cargo test                                       # il nucleo: deve passare per intero
cargo build --release --no-default-features      # il nucleo dentro il pannello
cargo build --release                            # il programma di aiuto
cmake -S wireshark-plugin -B build …             # il plugin: vedi docs/INSTALLAZIONE.md
```

Per provare il plugin non installarlo nel tuo profilo: usa una HOME usa e getta, come fa
`checks/wireshark/run-isolated.sh`.

## Regole del codice

- Il plugin (`wireshark-plugin/plugin.c`) usa solo l'API pubblica di Wireshark. Dove il pannello
  usa nomi interni della finestra (`woa_host.cpp`), il nome va aggiunto anche al controllo
  `caps()`, così la sua assenza viene dichiarata.
- I testi per la persona sono in italiano, semplici e diretti. I commenti del codice in inglese.
- Ogni correzione di comportamento o di sicurezza ha una prova che fallisce senza la correzione.
- Uno strumento che cambia la finestra o scrive un file passa dai permessi
  (`tools::needs_permission`). Tutto ciò che legge contenuto dei pacchetti passa
  dall'oscuramento (`src/redact.rs`).
- Ogni file nuovo comincia con la riga `SPDX-License-Identifier: GPL-2.0-or-later`.
- Una dipendenza nuova deve avere una licenza compatibile con la GPL e va aggiunta a
  `THIRD-PARTY.md`. Il nucleo dentro il pannello resta con poche dipendenze.

## Aggiungere o cambiare una skill

Una skill è una cartella `skills/<nome>/SKILL.md` (nome minuscolo con trattini, uguale al campo
`name`). Il formato è quello delle altre: `description` tra virgolette che dice che cosa fa e
quando usarla, poi «Quando usarla», «Procedura» (passi che nominano gli strumenti `wire_*`),
«Filtri e campi», «Come leggere i risultati», «Falsi positivi e limiti», «Fonti».

- Scrivi con parole tue e cita le fonti come indirizzi: niente testo copiato.
- `cargo test` controlla che la skill nomini solo strumenti e argomenti che esistono e che ogni
  filtro e campo tra accenti gravi sia accettato dal Wireshark installato.
- Una skill non chiede mai di leggere o riportare il valore di una password o di un token.
- Taglio difensivo: analisi della propria rete o di una rete su cui si è autorizzati.

I comandi sono i file `commands/<nome>.md`. La squadra dei sub agent sta in `src/kit.rs`: dopo
una modifica riscrivi `agents/*.md` con `WOA_WRITE=1 cargo test`. La cattura di prova
`tests/scenario.pcap` si rigenera con `python3 tests/make_scenario.py`.

## Licenza dei contributi

Il progetto è distribuito con la GNU General Public License, versione 2 o successiva. Mandando
un contributo dichiari di averne il diritto e accetti che sia distribuito con la stessa licenza.
Firma i commit con `git commit -s` (Developer Certificate of Origin,
<https://developercertificate.org>). Non copiare codice da Wireshark o da altri progetti senza
indicarne la provenienza e la licenza.
