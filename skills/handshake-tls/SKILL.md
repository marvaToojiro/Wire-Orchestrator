---
name: handshake-tls
description: "Legge la stretta di mano TLS — versioni offerte e scelta, suite, nome del server (SNI), ALPN, certificati, alert, ripresa di sessione. Usala per «la connessione HTTPS non parte», «errore di certificato», «che versione di TLS usa», «a quali siti si collega» quando il traffico è cifrato."
---

## Quando usarla
Quando una connessione cifrata fallisce o è lenta ad aprirsi, o quando serve sapere con chi parla un host senza poter leggere il contenuto.
Non serve per leggere i dati dentro TLS (skill `decifrare-tls`) né per riconoscere il programma client (skill `impronte-tls`).

## Procedura
1. `wire_names`: elenco dei server TLS visti (SNI) con il primo pacchetto. Poi `wire_expert_info {min_severity: "warning"}` per malformazioni e reset.
2. Client Hello: `wire_fields {fields: ["tcp.stream","ip.src","ip.dst","tls.handshake.extensions_server_name","tls.handshake.extensions.supported_version","tls.handshake.extensions_alpn_str"], filter: "tls.handshake.type == 1", limit: 200}`. Vedi che cosa offre ogni client: versioni, protocolli (`h2`, `http/1.1`), nome richiesto.
3. Server Hello: `wire_fields {fields: ["tcp.stream","tls.handshake.version","tls.handshake.extensions.supported_version","tls.handshake.ciphersuite","tls.handshake.extensions_alpn_str"], filter: "tls.handshake.type == 2", limit: 200}`. Se `supported_version` vale `0x0304` è TLS 1.3. Se è vuoto, la versione è `tls.handshake.version` (`0x0303` = 1.2, `0x0302` = 1.1, `0x0301` = 1.0).
4. Connessioni senza risposta: confronta i `tcp.stream` del passo 2 con quelli del passo 3. Per ogni flusso che ha il Client Hello ma non il Server Hello: `wire_packets {filter: "tcp.stream == N"}` e guarda che cosa segue (alert, RST, FIN, silenzio).
5. Alert: `wire_fields {fields: ["tcp.stream","ip.src","tls.alert_message.level","tls.alert_message.desc"], filter: "tls.alert_message", limit: 100}`. Chi lo manda (`ip.src`) dice chi ha rifiutato. Righe con campi vuoti sono alert cifrati: il motivo non si legge.
6. Certificati (TLS 1.2 e precedenti): `wire_fields {fields: ["tcp.stream","x509ce.dNSName","x509sat.printableString","x509sat.uTF8String","x509af.utcTime"], filter: "tls.handshake.type == 11", limit: 50}`. Per il dettaglio di una catena usa `wire_packet {number: N, bytes: false}`: soggetto, emittente, validità di ogni certificato, in ordine dal server verso la radice.
7. Ripresa di sessione: `wire_packets {filter: "tls.resumed"}` (segnata da Wireshark). In TLS 1.3 cerca la chiave precondivisa: `wire_packets {filter: "tls.handshake.type == 2 && tls.handshake.extension.type == 41"}`.
8. Tempi: nel flusso scelto guarda con `wire_packets {filter: "tcp.stream == N && tls.handshake"}` il tempo tra Client Hello e Server Hello e confrontalo con `tcp.analysis.initial_rtt`. Molto più del tempo di rete = server (o ispezione intermedia) lento.
9. `wire_filter {filter: "tcp.stream == N"}` per mostrare alla persona il caso, e `wire_mark` su Client Hello, Server Hello e alert.

## Filtri e campi
- `tls.handshake.type == 1` / `== 2` — Client Hello / Server Hello; `tls.handshake.type in {1, 2}` entrambi
- `tls.handshake.type == 11` — Certificate; `== 4` nuovo ticket di sessione; `== 13` richiesta di certificato al client; `== 16` Client Key Exchange (solo TLS ≤ 1.2)
- `tls.handshake.type == 1 && !tls.handshake.extensions_server_name` — Client Hello senza SNI
- `tls.handshake.extensions_server_name contains "example"` — connessioni verso un nome
- `tls.handshake.type == 2 && tls.handshake.extensions.supported_version == 0x0304` — sessioni TLS 1.3
- `tls.handshake.type == 2 && !tls.handshake.extensions.supported_version` — sessioni TLS 1.2 o più vecchie
- `tls.handshake.version < 0x0303` — Hello con versione sotto 1.2 (obsolete)
- `tls.handshake.ciphersuite`, `tls.handshake.extensions_alpn_str`, `tls.handshake.extensions_key_share_group`
- `tls.alert_message`, `tls.alert_message.level == 2` (fatale), `tls.alert_message.desc != 0`
- `tls.alert_message.desc == 40` stretta di mano fallita; `== 70` versione non supportata; `== 112` nome non riconosciuto; `tls.alert_message.desc in {42, 45, 46, 48}` problemi di certificato
- `tls.handshake.random == cf:21:ad:74:e5:9a:61:11:be:1d:8c:02:1e:65:b8:91:c2:a2:11:16:7a:bb:8c:5e:07:9e:09:e2:c8:a8:33:9c` — Hello Retry Request (il server chiede un altro gruppo di chiavi)
- `tls.resumed`, `tls.handshake.session_ticket`, `tls.handshake.session_id_length > 0`, `tls.handshake.extensions.psk.identity.selected`
- `x509ce.dNSName`, `x509sat.printableString`, `x509sat.uTF8String`, `x509af.utcTime`, `x509af.serialNumber`, `x509ce.cA`
- `tls.handshake.extension.type == 65037` — Encrypted Client Hello (il nome vero è nascosto)

## Come leggere i risultati
- TLS 1.2 in cattura: Client Hello, Server Hello, Certificate, Server Key Exchange, Server Hello Done, Client Key Exchange, Change Cipher Spec, poi dati cifrati. Il certificato è leggibile.
- TLS 1.3: dopo il Server Hello tutto è cifrato. Il certificato non si vede. I record sembrano dati applicativi e la versione nel record resta `0x0303`: guarda solo `supported_version`. Un Change Cipher Spec finto è normale (compatibilità).
- Alert più utili: 40 nessuna suite o parametro in comune; 70 versione rifiutata; 42/45/46/48 certificato non valido, scaduto, sconosciuto, autorità non fidata (di solito lo manda il client); 112 il server non conosce quel nome; 116 il server voleva un certificato dal client; 120 nessun protocollo ALPN in comune; 0 chiusura ordinata, non è un errore.
- Client Hello seguito da RST o FIN senza Server Hello: rifiuto del server o di un apparato intermedio (filtro sul nome, versione troppo vecchia). Client Hello mai confermato da ACK con Hello molto grande: sospetta un problema di MTU.
- Ripresa in TLS 1.2: stesso identificativo di sessione nel Server Hello, niente Certificate. Scadenza: in `x509af.utcTime` ogni certificato dà due date, inizio e fine; confronta la seconda con l'ora della cattura.
- SNI assente: client vecchi, connessioni fatte verso un indirizzo IP, oppure strumenti non-browser.

## Falsi positivi e limiti
- Alert cifrati dopo la stretta di mano sono quasi sempre la chiusura ordinata, non un guasto.
- Un apparato che ispeziona TLS (proxy aziendale, antivirus) presenta un proprio certificato: emittente interno uguale per tutti i siti non è per forza un attacco, ma va confermato con chi gestisce la rete.
- Con TLS 1.3 la cattura non può dire nulla su certificato e scadenza. Con Encrypted Client Hello il SNI visibile è un nome di facciata.
- La cattura mostra il certificato presentato, non se il client lo ha ritenuto valido: lo si deduce solo dall'alert o dal proseguire dei dati.
- Se la cattura parte dopo la stretta di mano non c'è niente da leggere: serve una nuova cattura dall'inizio della connessione.

## Fonti
- https://www.rfc-editor.org/rfc/rfc8446.txt — TLS 1.3: messaggi cifrati, `supported_versions`, Hello Retry Request, elenco degli alert, ripresa con chiave precondivisa
- https://wiki.wireshark.org/TLS — come Wireshark tratta TLS, ricomposizione TCP
- https://sharkfest.wireshark.org/retrospective/sfus/presentations24/02.pdf — che cosa cercare in Client/Server Hello, problemi di MTU e Hello Retry Request
- https://lekensteyn.nl/files/wireshark-tls-debugging-sharkfest19us.pdf — metodo di indagine sui problemi TLS
- https://www.rfc-editor.org/rfc/rfc9850.txt — ruolo del Client Hello Random
- https://www.wireshark.org/docs/dfref/t/tls.html — nomi dei campi
