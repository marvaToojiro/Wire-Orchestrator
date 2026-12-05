---
name: quic-e-http3
description: "Riconosce e analizza QUIC e HTTP/3 — versioni, nome del server nell'Initial, tempi della stretta di mano, chiusure, migrazione, ripiego su TCP, decifratura con file delle chiavi. Usala per «c'è traffico UDP 443», «il sito usa HTTP/3?», «QUIC è bloccato?», «perché il browser torna a TCP»."
---

## Quando usarla
Quando la cattura ha molto UDP sulla porta 443, o un sito è lento ad aprirsi e si sospetta che QUIC sia filtrato, o serve sapere con chi parla un host via HTTP/3.
Non serve per HTTPS su TCP (skill `handshake-tls`). Per il contenuto servono le chiavi, come per TLS.

## Procedura
1. `wire_protocol_hierarchy`: cerca `quic` sotto `udp` (e `http3` se è decifrato). Poi `wire_packets {filter: "udp.port == 443 && !quic", limit: 20}`: UDP 443 che Wireshark non riconosce come QUIC (altro protocollo, o connessione iniziata prima della cattura).
2. Versioni: `wire_fields {fields: ["quic.version"], filter: "quic.long.packet_type == 0", group: true}`. `0x00000001` è QUIC v1, `0x6b3343cf` è v2. Negoziazione di versione: `wire_packets {filter: "quic.version == 0"}` (il server elenca le versioni che accetta in `quic.supported_version`).
3. Con chi: `wire_fields {fields: ["quic.connection.number","ip.src","ip.dst","tls.handshake.extensions_server_name","tls.handshake.extensions_alpn_str"], filter: "quic && tls.handshake.type == 1", limit: 200}`. Il nome del server e l'ALPN (`h3`) si leggono senza chiavi: l'Initial è protetto con una chiave che chiunque può ricavare dal pacchetto.
4. Stretta di mano di una connessione: `wire_packets {filter: "quic.connection.number == N && quic.header_form == 1"}`. Ordine atteso: Initial del client, Initial del server, Handshake nei due versi, poi solo pacchetti corti. Tempo tra primo Initial del client e primo Initial del server = ritardo verso il server; tra primo Handshake del server e Handshake del client = ritardo verso il client.
5. Initial senza risposta: `wire_fields {fields: ["ip.dst","quic.connection.number"], filter: "quic.long.packet_type == 0 && quic && tls.handshake.type == 1", group: true}` e controlla per ogni connessione se esiste un pacchetto dal server. Stesso Initial ripetuto più volte e nessuna risposta = UDP 443 filtrato o server senza QUIC. Cerca anche `icmp.type == 3` verso il client.
6. Ripiego su TCP: `wire_packets {filter: "tcp.port == 443 && tcp.flags.syn == 1 && tcp.flags.ack == 0"}` verso lo stesso indirizzo, poco dopo gli Initial falliti. Il ritardo tra primo Initial e SYN è il tempo che la persona ha aspettato.
7. Chiusure ed errori leggibili: `wire_fields {fields: ["quic.connection.number","ip.src","quic.cc.error_code","quic.cc.error_code.tls_alert","quic.cc.reason_phrase"], filter: "quic.frame_type in {0x1c, 0x1d}"}`. Senza chiavi si vedono solo quelle mandate durante l'Initial. Retry: `wire_packets {filter: "quic.long.packet_type == 3"}`.
8. Migrazione: `wire_fields {fields: ["quic.connection.number","ip.src","udp.srcport"], filter: "quic.connection.number == N", group: true}`. Stessa connessione con porta o indirizzo del client che cambia = nuovo percorso (spesso un NAT che rinnova la porta). Guarda anche `wire_packets {filter: "quic.connection.unknown"}`.
9. Decifratura: stessa via di TLS (skill `decifrare-tls`, file `SSLKEYLOGFILE` nelle preferenze TLS). Verifica con `wire_packets {filter: "http3", limit: 5}`, poi `wire_fields {fields: ["quic.connection.number","http3.headers.method","http3.headers.authority","http3.headers.path","http3.headers.status"], filter: "http3.headers.method || http3.headers.status", limit: 200}`.
10. `wire_mark` su Initial, primo pacchetto del server, chiusura e SYN di ripiego.

## Filtri e campi
- `quic`, `udp.port == 443`, `udp.port == 443 && !quic`
- `quic.header_form == 1` / `== 0` — intestazione lunga (stretta di mano) / corta (dati)
- `quic.long.packet_type == 0` Initial, `== 1` 0-RTT, `== 2` Handshake, `== 3` Retry (numeri validi per QUIC v1)
- `quic.version == 0x00000001`, `quic.version == 0x6b3343cf`, `quic.version == 0`, `quic.supported_version`
- `quic.connection.number == 0` — tutti i pacchetti di una connessione (numero dato da Wireshark)
- `quic.dcid`, `quic.scid` — identificativi di connessione (destinazione, origine)
- `quic && tls.handshake.type == 1`, `quic && tls.handshake.type == 2` — Client Hello e Server Hello dentro QUIC
- `quic.frame_type in {0x1c, 0x1d}`, `quic.cc.error_code`, `quic.cc.error_code.tls_alert`, `quic.cc.error_code.app`, `quic.cc.reason_phrase` — chiusura della connessione e motivo
- `quic.connection.unknown` — pacchetto che Wireshark non sa attribuire (Initial mancante o connessione migrata)
- `quic.decryption_failed` — pacchetto che non si è potuto decifrare
- `quic.path_challenge.data`, `quic.path_response.data`, `quic.nci.connection_id` — verifica di un nuovo percorso e nuovi identificativi (solo con le chiavi)
- `tls.quic.parameter.max_idle_timeout` — tempo di inattività dichiarato (millisecondi)
- `http3`, `http3.frame_type`, `http3.headers.method`, `http3.headers.path`, `http3.headers.authority`, `http3.headers.status >= 400`, `http3.settings`
- `http.response.line contains "h3="`, `http2.header.name == "alt-svc"` — il server annuncia HTTP/3 su una connessione TCP
- `dns.qry.type == 65` — richieste DNS di tipo HTTPS (possono annunciare `h3`)
- Solo 5.0: `http3.time`, `http3.request_in`, `http3.stream.id`. Solo 4.6: `http3.frame_streamid`. Non usarli se non sai la versione.

## Come leggere i risultati
- Un browser di solito apre prima TCP, legge l'annuncio `alt-svc` (o il record DNS HTTPS) e poi passa a QUIC. TCP e QUIC verso lo stesso server insieme sono normali.
- Il datagramma con l'Initial del client è di almeno 1200 byte. Un Client Hello grande occupa più Initial: il nome può stare nel secondo.
- Errori di chiusura tra `0x0100` e `0x01ff` sono alert TLS: togli `0x100` e leggi il codice come nella skill `handshake-tls` (per esempio `0x0178` = nessun protocollo ALPN in comune).
- QUIC non ha un saluto di fine visibile: una connessione che smette di parlare è di solito scaduta per inattività.
- Senza chiavi `quic.decryption_failed` sui pacchetti Handshake è normale, non un guasto.

## Falsi positivi e limiti
- UDP 443 non è sempre QUIC, e QUIC può usare altre porte. Il vecchio QUIC di Google appare come `gquic`.
- Senza chiavi non si vedono: URL, intestazioni, codici HTTP, quasi tutte le chiusure, i nuovi identificativi di connessione.
- Una migrazione vera cambia identificativo: senza chiavi sembra una connessione nuova e sconosciuta, non collegabile alla precedente.
- Se manca l'Initial (cattura partita dopo) Wireshark non decifra nemmeno con le chiavi giuste.
- Con Encrypted Client Hello il nome letto nell'Initial è di facciata.
- `wire_follow_stream {protocol: "udp"}` mostra byte cifrati: non serve. `wire_conversations {layer: "udp"}` dà invece durata e volume di ogni connessione.
- Perdite e ritrasmissioni di QUIC non si vedono da fuori: numeri di pacchetto e conferme sono cifrati.

## Fonti
- https://www.rfc-editor.org/rfc/rfc9312.html — che cosa vede un osservatore: versione, identificativi, SNI nell'Initial, misura dei tempi, migrazione, ripiego su TCP
- https://www.rfc-editor.org/rfc/rfc9001.txt — chiavi dell'Initial ricavabili, tipi di pacchetto e messaggi TLS, alert come errori `0x01xx`
- https://www.rfc-editor.org/rfc/rfc9000.txt — negoziazione di versione, identificativi, migrazione e verifica del percorso, scadenza per inattività
- https://www.rfc-editor.org/rfc/rfc9114.txt — annuncio `alt-svc` con `h3`, ripiego sulle versioni TCP, tipi di frame HTTP/3
- https://sharkfest.wireshark.org/retrospective/sfus/presentations24/02.pdf — QUIC in Wireshark: SNI, `quic.connection.number`, chiavi
- https://wiki.wireshark.org/TLS — file delle chiavi usato anche per QUIC
- https://www.wireshark.org/docs/dfref/q/quic.html — nomi dei campi
