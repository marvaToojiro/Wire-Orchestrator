# Prove

`cargo test` esegue tutto. Serve un Wireshark installato: le prove usano `tshark` e `dftest`
per controllare gli strumenti e ogni filtro citato nelle skill.

| File | Che cos'è |
|---|---|
| `scenario.pcap` | cattura inventata, 294 pacchetti con soli indirizzi di documentazione (192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24): errori DNS, nomi da tunnel, un server lento, ritrasmissioni, finestra zero, una scansione di 24 porte, un contatto regolare ogni 30 s |
| `make_scenario.py` | lo script che la genera: `python3 tests/make_scenario.py` |
| `creds.pcapng` | due richieste HTTP con credenziali finte, per le prove dell'oscuramento |
| `sample.pcapng` | 125 pacchetti casuali di cinque tipi, per le prove di caricamento |

Nessuna cattura contiene traffico reale. `WOA_WRITE=1 cargo test` riscrive i file `agents/*.md`
a partire da `src/kit.rs`.
