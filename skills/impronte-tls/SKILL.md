---
name: impronte-tls
description: "Calcola e confronta le impronte TLS dei client e dei server (JA3, JA3S, JA4) per raggruppare i programmi uguali e trovare quello insolito. Usala per «che programma fa queste connessioni cifrate», «c'è un client strano», «questo traffico HTTPS è di un browser o di altro»."
---

## Quando usarla
Quando il traffico è cifrato e si vuole capire quali programmi lo generano, o cercare un client che non somiglia agli altri (strumento automatico, malware, apparato).
Non serve se il traffico è in chiaro (basta lo user agent, skill `http`) e non dice nulla sul contenuto.

## Procedura
1. `wire_status` e `wire_protocol_hierarchy`: verifica che ci sia `tls` (o `quic`). Le impronte nascono solo dai Client Hello e Server Hello: se la cattura parte a connessioni già aperte non ce ne sono.
2. Impronte dei client, dalla più frequente: `wire_fields {fields: ["tls.handshake.ja4"], filter: "tls.handshake.type == 1", group: true}`. Poche impronte con molti conteggi sono i programmi abituali. Guarda in fondo: quelle con 1–3 comparse sono i candidati insoliti.
3. Chi usa che cosa: `wire_fields {fields: ["ip.src","tls.handshake.ja4"], filter: "tls.handshake.type == 1", group: true}`. Un host con un'impronta che nessun altro ha, o con molte impronte diverse, va guardato.
4. Per ogni impronta rara: `wire_fields {fields: ["frame.time_relative","ip.src","ip.dst","tls.handshake.extensions_server_name","tls.handshake.extensions_alpn_str"], filter: "tls.handshake.ja4 == \"<impronta>\"", limit: 100}`. Destinazioni, nomi e ritmo delle connessioni dicono se è un aggiornamento o qualcosa che chiama a intervalli regolari.
5. Leggi l'impronta JA4 a pezzi (vedi sotto). Per capire perché due impronte differiscono: `wire_fields {fields: ["tls.handshake.ja4_r"], filter: "tls.handshake.ja4 == \"<impronta>\"", limit: 1}` mostra le liste in chiaro di suite ed estensioni.
6. Coppia client–server: `wire_fields {fields: ["ip.dst","tls.handshake.ja3s"], filter: "tls.handshake.type == 2", group: true}` e, per un flusso, `wire_fields {fields: ["tls.handshake.ja3","tls.handshake.ja3s"], filter: "tcp.stream == N && tls.handshake.type in {1, 2}"}`. Lo stesso server risponde in modo uguale allo stesso client: la coppia è più specifica della sola impronta client.
7. Confronto con JA3: `wire_fields {fields: ["tls.handshake.ja4","tls.handshake.ja3"], filter: "tls.handshake.type == 1", group: true}`. Una JA4 con decine di JA3 diverse è un browser moderno che mescola le estensioni: è normale.
8. Mostra il gruppo alla persona con `wire_filter {filter: "tls.handshake.ja4 == \"<impronta>\""}` e segna con `wire_mark` i Client Hello del client insolito, con l'impronta nel commento.

## Filtri e campi
- `tls.handshake.ja4` — impronta JA4 del Client Hello (Wireshark 4.2 e successivi; presente in 4.6 e 5.0)
- `tls.handshake.ja4_r` — la stessa in forma leggibile, non riassunta
- `tls.handshake.ja3`, `tls.handshake.ja3_full` — JA3 (MD5) e stringa da cui è calcolata
- `tls.handshake.ja3s`, `tls.handshake.ja3s_full` — impronta del Server Hello
- `tls.handshake.ja4 == "t13d1516h2_8daaf6152771_e5627efa2ab1"` — tutti i Client Hello con quell'impronta
- `tls.handshake.ja4 matches "^t13i"` — client TLS 1.3 senza SNI
- `tls.handshake.ja4 matches "^t1[01]"` — client che arrivano al massimo a TLS 1.0 o 1.1
- `tls.handshake.ja4 matches "^q"` — Client Hello dentro QUIC
- `tls.handshake.ja4 matches "^.{8}00_"` — client senza ALPN (di rado un browser)
- `dtls.handshake.ja4` — stessa impronta per DTLS
- In Wireshark non esiste un campo JA4S: per il lato server c'è solo `tls.handshake.ja3s`.

## Come leggere i risultati
- JA3: MD5 di versione, suite, estensioni, curve e formati, nell'ordine in cui il client li manda. JA3S: lo stesso su versione, suite ed estensioni del Server Hello.
- JA4 ha tre parti `a_b_c`. La parte `a` si legge: `t` TCP, `q` QUIC, `d` DTLS; due cifre di versione (`13`, `12`); `d` se c'è il SNI, `i` se manca; numero di suite; numero di estensioni; primo e ultimo carattere del primo ALPN (`h2`, `h1` per `http/1.1`, `00` nessuno). `b` è il riassunto delle suite ordinate, `c` quello delle estensioni ordinate più gli algoritmi di firma.
- Esempio: `t13d1516h2_…` = TLS 1.3 su TCP, con SNI, 15 suite, 16 estensioni, ALPN `h2`: profilo da browser.
- Stessa `a` e `c` ma `b` che cambia sempre: un client che ruota le suite per sfuggire. Si può cercare con `matches` sulle sole parti stabili.
- Segnali che meritano attenzione: impronta unica nella rete, niente SNI e niente ALPN, versione massima vecchia, connessioni regolari verso un solo indirizzo.

## Falsi positivi e limiti
- Un'impronta identifica la libreria TLS e la sua configurazione, non il programma. Programmi diversi con la stessa libreria (per esempio quella di sistema di Windows, o Python) collidono; un malware che usa la libreria di sistema ha l'impronta di mezzo ufficio.
- Dal 2023 i browser basati su Chromium mescolano l'ordine delle estensioni: la JA3 cambia a ogni connessione e non raggruppa più. JA4 ordina le liste e resta stabile. Usa JA4 per raggruppare, JA3 solo per confronti con elenchi storici.
- I valori GREASE (segnaposto casuali) sono esclusi da JA3 e JA4: non spiegano le differenze.
- Le impronte cambiano quando il programma o la libreria si aggiornano. Un'impronta «nuova» dopo un aggiornamento è normale.
- Un'impronta si può imitare apposta. Coincidere con un elenco di impronte malevole è un indizio da confermare con destinazione, nome e comportamento, non una prova.
- Dietro un proxy che termina TLS si vede l'impronta del proxy, uguale per tutti.
- Solo la JA4 del client è libera (BSD); le altre della famiglia JA4+ hanno una licenza più stretta e Wireshark non le calcola.

## Fonti
- https://github.com/salesforce/ja3 — definizione di JA3 e JA3S, trattamento di GREASE, usi previsti
- https://engineering.salesforce.com/tls-fingerprinting-with-ja3-and-ja3s-247362855967/ — uso della coppia JA3+JA3S, collisioni tra programmi con la stessa libreria
- https://github.com/FoxIO-LLC/ja4/blob/main/technical_details/JA4.md — specifica di JA4 (parti a, b, c, forma `_r`)
- https://github.com/FoxIO-LLC/ja4 — motivi di JA4, ricerca per parti, licenze
- https://fastly.com/blog/a-first-look-at-chromes-tls-clienthello-permutation-in-the-wild — effetto del rimescolamento delle estensioni su JA3
- https://www.wireshark.org/docs/dfref/t/tls.html — campi JA3 (da 3.6) e JA4 (da 4.2) in Wireshark
