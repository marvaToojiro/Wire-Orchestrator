---
name: decifrare-tls
description: "Guida la decifratura di TLS quando la persona ha le chiavi (file SSLKEYLOGFILE o segreti dentro il pcapng), verifica che funzioni e poi legge HTTP e HTTP/2 in chiaro. Usala per «ho il file delle chiavi», «voglio vedere dentro l'HTTPS», «perché Wireshark non decifra»."
---

## Quando usarla
Quando serve il contenuto di connessioni TLS e la persona controlla il client o il server (può produrre le chiavi di sessione).
Non serve se bastano nomi, versioni e certificati (skill `handshake-tls`). Senza chiavi non si decifra nulla: dillo subito, non cercare alternative.

## Procedura
1. `wire_protocol_hierarchy`: se sotto `tls` compaiono già `http` o `http2`, la decifratura è attiva (segreti incorporati nel pcapng o file già impostato). Conferma con `wire_packets {filter: "tls && (http || http2)", limit: 5}` e salta al passo 7.
2. Controlla che la stretta di mano sia in cattura: `wire_fields {fields: ["tcp.stream","tls.handshake.extensions_server_name"], filter: "tls.handshake.type == 1", limit: 200}`. Una connessione senza Client Hello non si decifra, anche con le chiavi giuste.
3. Chiedi alla persona che cosa ha. (a) File delle chiavi: un file di testo scritto dal programma quando è avviato con la variabile d'ambiente `SSLKEYLOGFILE` (Firefox, Chrome, Edge, curl; non Safari). (b) Solo la chiave privata RSA del server: vai al passo 5. (c) Niente: serve una nuova cattura, con `SSLKEYLOGFILE` impostata prima di aprire il programma e la cattura avviata prima della connessione.
4. Con il file delle chiavi, chiedi alla persona di fare nella finestra: Modifica › Preferenze (su macOS: menu Wireshark › Preferenze) › Protocols › TLS › campo «(Pre)-Master-Secret log filename» › Sfoglia, scegliere il file, OK. In alternativa: clic destro su un pacchetto TLS › Preferenze protocollo. Per tenere chiavi e cattura insieme: Modifica › Inietta segreti TLS, poi salvare in pcapng. Non chiedere mai di incollare il contenuto del file: sono segreti.
5. Chiave privata RSA: funziona solo se lo scambio di chiavi è RSA. Controlla la suite scelta: `wire_fields {fields: ["tcp.stream","tls.handshake.ciphersuite","tls.handshake.extensions.supported_version"], filter: "tls.handshake.type == 2", group: true}` e leggi il nome con `wire_packet` su un Server Hello. Serve un nome `TLS_RSA_WITH_…` e un Client Key Exchange (`tls.handshake.type == 16`). Se il nome contiene `ECDHE` o `DHE`, o è TLS 1.3, o la sessione è ripresa: la chiave privata non basta, servono le chiavi di sessione. Se va bene: Modifica › Preferenze › RSA Keys › aggiungere il file.
6. Dopo che la persona ha confermato, verifica: `wire_protocol_hierarchy` deve mostrare `http`, `http2` (o altro protocollo applicativo) sotto `tls`; `wire_packets {filter: "tls && (http || http2)"}` deve dare righe. Conta quanti flussi sono decifrati: `wire_fields {fields: ["tcp.stream"], filter: "tls && (http || http2)", group: true}` contro i flussi del passo 2.
7. HTTP/1.x decifrato: usa i passi della skill `http` (gli stessi campi `http.*`).
8. HTTP/2 decifrato: `wire_fields {fields: ["tcp.stream","http2.streamid","http2.headers.method","http2.headers.authority","http2.headers.path"], filter: "http2.headers.method", limit: 200}`; risposte con `wire_fields {fields: ["tcp.stream","http2.streamid","http2.headers.status","http2.headers.content_type"], filter: "http2.headers.status"}`. Richiesta e risposta si abbinano per `tcp.stream` più `http2.streamid`. Errori: `http2.headers.status >= 400`, `http2.rst_stream.error`, `http2.goaway.error`.
9. Per leggere un messaggio usa `wire_packet {number: N, bytes: false}`. `wire_follow_stream` segue il TCP e mostra i byte ancora cifrati: per vedere il flusso in chiaro chiedi alla persona Analizza › Segui › Flusso TLS (o HTTP/2). Per i file: File › Esporta oggetti › HTTP….
10. Se non decifra o decifra a metà, vedi «Come leggere i risultati». Segna con `wire_mark` i pacchetti in chiaro che contano.

## Filtri e campi
- `tls && (http || http2)` — traffico applicativo decifrato: la prova che funziona
- `tls && http2`, `http2.magic` — connessioni HTTP/2 e loro inizio
- `tls.handshake.type == 1` — Client Hello (deve esserci per ogni flusso da decifrare)
- `tls.handshake.type == 16` — Client Key Exchange (richiesto per la via con chiave RSA)
- `tls.handshake.type == 2 && tls.handshake.ciphersuite in {0x002f, 0x0035, 0x003c, 0x003d, 0x009c, 0x009d}` — Server Hello con scambio RSA (le suite `TLS_RSA_WITH_AES…` più comuni)
- `tls.handshake.extensions.supported_version == 0x0304` — TLS 1.3
- `tls.resumed` — sessione ripresa
- `tls.record.content_type == 23`, `tls.app_data` — record di dati applicativi ancora cifrati
- `http2.headers.method`, `http2.headers.path`, `http2.headers.authority`, `http2.headers.status`, `http2.headers.user_agent`, `http2.headers.content_type`
- `http2.streamid == 1`, `http2.type == 3` (RST_STREAM), `http2.type == 7` (GOAWAY), `http2.rst_stream.error`, `http2.goaway.error`
- `http2.time > 1`, `http2.request.full_uri` — tempo di risposta e indirizzo completo
- `tcp.analysis.lost_segment || tcp.analysis.out_of_order` — buchi che possono fermare la decifratura

## Come leggere i risultati
- Il file delle chiavi ha una riga per segreto, legata al valore casuale del Client Hello. TLS 1.2: una riga `CLIENT_RANDOM`. TLS 1.3: quattro righe (due per la stretta di mano, due per i dati). Wireshark usa solo le righe delle connessioni che vede.
- Niente decifrato: il file è di un'altra sessione o di un altro programma, il Client Hello manca, oppure il percorso non è stato salvato.
- Solo alcuni flussi decifrati: gli altri sono di programmi che non scrivono le chiavi, o iniziati prima della cattura.
- Decifratura che si ferma a metà flusso: segmenti persi o fuori ordine. Chiedi di attivare Preferenze › Protocols › TCP › «Reassemble out-of-order segments».
- TLS 1.3 con sole righe di handshake: si vede il certificato ma non i dati.
- In HTTP/2 le intestazioni sono compresse con uno stato che parte dall'inizio della connessione: se l'inizio manca, i nomi delle intestazioni possono non comparire.

## Falsi positivi e limiti
- Non si decifra: scambio DHE/ECDHE o TLS 1.3 avendo solo la chiave privata del server; qualunque sessione senza i suoi segreti; client che non esportano chiavi (app con libreria propria, molti dispositivi).
- Vedere `http` nella gerarchia non basta: deve stare sotto `tls`. HTTP in chiaro sulla porta 80 c'è anche senza decifratura.
- Cookie, token e password restano oscurati anche dopo la decifratura: riporta dove sono, non il valore.
- Il file delle chiavi e un pcapng con i segreti incorporati permettono a chiunque di leggere quelle sessioni: avvisa la persona prima che li condivida (File › Esporta chiavi di sessione TLS serve a dare solo le chiavi di quella cattura).
- L'agente non può impostare le preferenze né sapere quale file è stato caricato: lo deduce solo dal risultato.

## Fonti
- https://wiki.wireshark.org/TLS — metodi di decifratura, preferenza del file delle chiavi, limiti della chiave RSA, segreti nel pcapng, filtro di verifica
- https://www.rfc-editor.org/rfc/rfc9850.txt — formato del file SSLKEYLOGFILE, etichette, rischi
- https://sharkfest.wireshark.org/retrospective/sfus/presentations24/02.pdf — come produrre il file, Inietta segreti TLS, ricomposizione fuori ordine, RSA contro (EC)DHE
- https://lekensteyn.nl/files/wireshark-tls-debugging-sharkfest19us.pdf — cattura e chiavi per analizzare HTTP/2
- https://unit42.paloaltonetworks.com/wireshark-tutorial-decrypting-https-traffic/ — procedura passo passo e che cosa appare dopo
- https://www.wireshark.org/docs/wsug_html_chunked/ChIOExportSection.html — Esporta chiavi di sessione TLS, Esporta oggetti
- https://wiki.wireshark.org/HTTP2 — HTTP/2 in Wireshark
