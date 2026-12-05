---
name: http
description: "Analizza il traffico HTTP/1.x in chiaro — richieste, risposte, errori, tempi di risposta, host e URI più richiesti, user agent, redirect, file trasferiti. Usala per «perché il sito è lento», «che cosa ha scaricato questo PC», «ci sono errori HTTP», «quali siti ha visitato»."
---

## Quando usarla
Quando nella cattura c'è HTTP leggibile (porta 80, proxy, API interne) e la persona chiede di errori, lentezza, download o siti visitati.
Non serve per HTTPS ancora cifrato: lì si vedono solo i nomi (skill `handshake-tls`); se la persona ha le chiavi usa prima `decifrare-tls`.

## Procedura
1. `wire_protocol_hierarchy`: controlla che `http` ci sia e quanto pesa. Se manca ma c'è molto TCP su porte insolite, guarda un flusso con `wire_follow_stream {protocol: "tcp", stream: N}`: se inizia con `GET` o `POST` è HTTP su una porta non standard (chiedi alla persona: Analizza › Decodifica come… › HTTP).
2. `wire_stats {kind: "http"}`: metodi e codici di risposta. Annota quanti 4xx e 5xx rispetto al totale. Poi `wire_stats {kind: "http_requests"}` (host e URI più richiesti) e `wire_stats {kind: "http_servers"}`.
3. Elenco compatto delle richieste: `wire_fields {fields: ["ip.src","http.host","http.request.method","http.request.uri","http.user_agent"], filter: "http.request", limit: 200}`. Per i client: stessi campi con `group: true` e solo `["ip.src","http.user_agent"]`.
4. Errori: `wire_fields {fields: ["tcp.stream","http.request_in","http.response.code","http.server"], filter: "http.response.code >= 400"}`. Per ogni riga leggi la richiesta che ha causato l'errore con `wire_packet {number: <valore di http.request_in>}`.
5. Lentezza: `wire_fields {fields: ["tcp.stream","http.request_in","http.response.code","http.time","http.content_length"], filter: "http.time > 1", limit: 100}`. `http.time` sta nella risposta e misura i secondi dalla richiesta. Confrontalo con `tcp.analysis.initial_rtt` dello stesso flusso (`wire_fields` con filtro `tcp.stream == N && tcp.analysis.initial_rtt`): se la rete impiega 20 ms e la risposta 3 s, il tempo è del server.
6. Richieste senza risposta: `wire_packets {filter: "http.request && !http.response_in"}`. Sono timeout, catture troncate o connessioni chiuse.
7. Redirect: `wire_fields {fields: ["http.request_in","http.response.code","http.location"], filter: "http.location"}`. Segui la catena host per host.
8. Oggetti trasferiti: `wire_fields {fields: ["http.request_in","http.content_type","http.content_length","http.content_encoding"], filter: "http.response && http.content_length > 100000"}`. Per il tipo vero guarda l'inizio del corpo con `wire_follow_stream {protocol: "tcp", packet: N, max_bytes: 2000}`: `MZ` = eseguibile Windows, `PK` = zip o documento Office, `%PDF` = PDF.
9. Se serve il file su disco, chiedi alla persona: File › Esporta oggetti › HTTP…, selezionare la riga (colonne: pacchetto, host, tipo di contenuto, dimensione, nome file) e Salva. L'agente non può esportare. Avvisa di non aprire file sospetti: se ne calcola l'hash e basta.
10. `wire_mark {numbers: [...], comment: "..."}` sui pacchetti che provano la conclusione (richiesta, risposta lenta, download).

## Filtri e campi
- `http.request` / `http.response` — solo richieste / solo risposte
- `http.response.code >= 400`, `http.response.code >= 500` — errori del client / del server
- `http.response.code in {301, 302, 303, 307, 308}` e `http.location` — redirect e destinazione
- `http.time > 1` — risposte arrivate dopo più di 1 s
- `http.request && !http.response_in` — richieste rimaste senza risposta
- `http.request_in`, `http.response_in` — numero del pacchetto dell'altra metà dello scambio
- `http.host`, `http.request.uri`, `http.request.full_uri`, `http.request.method`, `http.referer`
- `http.user_agent`, `http.request && !http.user_agent` — client dichiarato; richieste senza user agent
- `http.content_type`, `http.content_length`, `http.content_encoding`, `http.transfer_encoding`, `http.server`
- `http.request.method in {"PUT", "POST"}` — invii di dati verso il server
- `http.request.uri matches "\\.(exe|dll|zip|ps1)$"` — download dal nome sospetto
- `http.authorization || http.cookie || http.set_cookie`, `http.authbasic`, `http.www_authenticate` — dove passano credenziali (il valore arriva oscurato: riporta solo pacchetto e tipo)
- `http.x_forwarded_for` — indirizzo originale dietro un proxy
- `tcp.stream == 3 && http` — tutto l'HTTP di una connessione

## Come leggere i risultati
- 4xx: la richiesta è sbagliata o non autorizzata (404 risorsa assente, 401/403 accesso negato). 5xx: il server ha fallito (500 errore interno, 502/504 un proxy non ha avuto risposta dal server dietro, 503 sovraccarico).
- Soglie pratiche per `http.time`: sotto 0,2 s normale, sopra 1 s una persona lo nota, parecchi secondi è un problema. Sono regole empiriche: conta il confronto con le altre risposte dello stesso server.
- `http.time` alto con rete veloce = server lento. `http.time` alto insieme a `tcp.analysis.retransmission` nello stesso flusso = perdita in rete. Download grande e lento con `http.time` basso = il ritardo è nel trasferimento, non nell'elaborazione.
- Tipo dichiarato diverso dai primi byte (per esempio `image/png` che inizia con `MZ`) è un segnale serio: un server ostile mente sul tipo.
- User agent di script (`curl`, `python-requests`, `PowerShell`) da un PC d'ufficio, o assente, merita uno sguardo; da solo non prova nulla.

## Falsi positivi e limiti
- Molti 304 e 404 su `favicon.ico` sono normali. Molti 301/302 verso `https://` sono il passaggio a HTTPS.
- Aggiornamenti di sistema e antivirus scaricano file grandi ed eseguibili in chiaro: controlla l'host prima di allarmare.
- `http.time` manca se richiesta o risposta non sono nella cattura.
- `http.content_length` viene dall'intestazione: con `Transfer-Encoding: chunked` manca. Il corpo può essere compresso (`gzip`).
- Se la cattura parte a metà o perde segmenti, Wireshark non ricompone la risposta e l'oggetto non compare in Esporta oggetti.
- Catturando dietro un proxy o un bilanciatore si vede il proxy, non il client o il server veri.
- HTTP/2 e HTTP/3 usano altri campi (`http2.*`, `http3.*`): vedi `decifrare-tls` e `quic-e-http3`.

## Fonti
- https://www.wireshark.org/docs/wsug_html_chunked/ChIOExportSection.html — finestra Esporta oggetti e sue colonne
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatHTTP.html — statistiche HTTP (contatore, richieste, distribuzione del carico)
- https://unit42.paloaltonetworks.com/using-wireshark-exporting-objects-from-a-pcap/ — procedura di esportazione, confronto tra tipo dichiarato e reale, cautele
- https://wiki.wireshark.org/Hyper_Text_Transfer_Protocol — porte tipiche, filtri di base
- https://osqa-ask.wireshark.org/questions/4900/http-response-time-filter/ — significato di `http.time`
- https://qacafe.com/resources/slow-application-troubleshooting-with-packet-captures — ricerca delle risposte lente con `http.time`
- https://www.wireshark.org/docs/dfref/h/http.html — nomi dei campi
