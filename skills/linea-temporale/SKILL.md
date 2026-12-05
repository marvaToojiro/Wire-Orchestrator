---
name: linea-temporale
description: "Ricostruisce la linea temporale di un incidente da una cattura (primo contatto, risoluzione DNS, connessione, trasferimento), correlando i flussi dello stesso host e segnando le prove con numero di pacchetto e orario. Da usare quando qualcuno chiede «che cosa è successo e in che ordine?», «ricostruisci la sequenza», «quando è iniziato?», «fammi la cronologia per il rapporto»."
---

## Quando usarla
C'è già un sospetto (un host, un dominio, un orario, un allarme) e serve mettere i fatti in ordine con le prove.
Non serve per capire se c'è un problema: prima si trova l'anomalia con le altre skill, poi la si ordina qui.
La cattura deve coprire il periodo: ciò che è successo prima del primo pacchetto non si può ricostruire.

## Procedura
1. `wire_status`: annota nome del file, numero di pacchetti, orario del primo e dell'ultimo pacchetto. È la finestra dentro cui vale tutta la ricostruzione. Chiedi alla persona in che fuso lavora: riporta gli orari in UTC, o dichiara il fuso.
2. Identifica il protagonista: `wire_endpoints {layer: "ip"}` per trovare l'host interno. Poi dagli un nome: `wire_fields {fields: ["dhcp.option.hostname", "dhcp.hw.mac_addr", "dhcp.option.requested_ip_address"], filter: "dhcp.option.dhcp == 3"}`; in mancanza `wire_packets {filter: "nbns"}` e `wire_fields {fields: ["kerberos.CNameString"], filter: "kerberos.CNameString", group: true}` per l'utente. Usa IP, MAC e nome insieme: uno solo non basta.
3. Vista d'insieme in ordine di tempo: `wire_packets {filter: "(http.request or tls.handshake.type eq 1 or (tcp.flags.syn eq 1 and tcp.flags.ack eq 0) or dns) and !(ssdp) and ip.addr == <host>", limit: 300}`. È l'ossatura: ogni riga è una risoluzione, un tentativo di connessione o una richiesta.
4. `wire_io {interval_s: 60, filter: "ip.addr == <host>"}`: trova i momenti in cui il traffico cambia (picchi, inizio di attività regolare). Stringi l'intervallo attorno ai picchi.
5. Per ogni destinazione importante costruisci la catena. Risoluzione: `wire_fields {fields: ["frame.time_utc", "dns.qry.name", "dns.a"], filter: "dns.flags.response == 1 && dns.a == <ip>"}`. Primo contatto: `wire_packets {filter: "ip.dst == <ip> && tcp.flags.syn == 1 && tcp.flags.ack == 0", limit: 5}`. Il primo SYN deve venire dopo la risposta DNS: se non c'è una risoluzione prima, l'indirizzo era già noto all'host (cache, o scritto nel programma) e va detto.
6. Che cosa è passato: `wire_conversations {layer: "tcp", sort: "start"}` dà per ogni flusso inizio, durata e byte nei due versi. Molti byte verso l'esterno indicano caricamento, verso l'interno scaricamento. Per il contenuto in chiaro `wire_follow_stream {protocol: "tcp", stream: <n>, max_bytes: 4000}`; per le richieste `wire_stats {kind: "http_requests"}`.
7. Fine dei flussi: `wire_packets {filter: "tcp.stream == <n> && (tcp.flags.fin == 1 || tcp.flags.reset == 1)"}`. Annota chi chiude e come.
8. Correlazione: cerca il legame tra eventi vicini nel tempo. Un file scaricato alle 10:02 e una nuova connessione verso un dominio mai visto alle 10:03 dallo stesso host sono probabilmente causa ed effetto. Cerca gli stessi indicatori (dominio, IP, nome nel certificato) su altri host con `wire_names` e `wire_packets {filter: "ip.addr == <ip>"}`.
9. Per ogni evento della sequenza `wire_mark {numbers: [n], comment: "T1 10:02:07 UTC — prima risoluzione di <dominio>"}`. Numera gli eventi (T1, T2…) e scrivi nel commento che cosa prova quel pacchetto. Con `wire_filter {filter: "frame.comment"}` la persona vede solo i pacchetti segnati.
10. Consegna la tabella: orario UTC, numero di pacchetto, sorgente → destinazione, evento, prova o deduzione. Separa i fatti osservati dalle ipotesi. Proponi `wire_save_file` in `.pcapng` per conservare i commenti.

## Filtri e campi
- `frame.number`, `frame.time_utc`, `frame.time_relative`, `frame.time_epoch` — numero, orario UTC, secondi dall'inizio, orario in secondi assoluti.
- `frame.time_relative >= 10 && frame.time_relative <= 20` — una finestra di tempo; `frame.time >= "2024-01-01 10:00:00"` — da un orario in poi (nel fuso del computer che analizza).
- `ip.addr == 10.0.0.5`, `eth.addr == 00:11:22:33:44:55` — tutto ciò che riguarda un host.
- `tcp.flags.syn == 1 && tcp.flags.ack == 0` — tentativi di connessione; `tcp.flags.fin == 1 || tcp.flags.reset == 1` — chiusure.
- `tcp.stream == 5`, `udp.stream == 5` — un flusso; `tcp.time_relative` — tempo dall'inizio del flusso; `tcp.completeness` — se il flusso è stato visto dall'apertura alla chiusura.
- `dns.qry.name`, `dns.a`, `dns.aaaa`, `dns.a == 10.0.0.9` — nome chiesto e indirizzi ottenuti; chi ha risolto verso un certo IP.
- `http.request`, `http.host`, `http.request.full_uri`, `http.request.method == "POST"`, `http.user_agent`, `http.response.code` — richieste in chiaro.
- `tls.handshake.type == 1`, `tls.handshake.extensions_server_name` — inizio di sessione cifrata e nome del server richiesto.
- `tcp.len > 0` — solo pacchetti con dati; `frame.len` — dimensione.
- `dhcp.option.hostname`, `nbns`, `kerberos.CNameString` — nome dell'host e dell'utente.
- `frame.comment` — pacchetti con commento (quelli segnati).

## Come leggere i risultati
Una sequenza tipica: l'host ottiene l'indirizzo (DHCP) → risolve un nome → apre la connessione → fa una richiesta e riceve un file → poco dopo parla con destinazioni nuove, a volte a intervalli regolari → eventualmente carica dati.
- L'orario di un evento è quello del pacchetto che lo prova: il SYN per la connessione, la richiesta per l'azione, l'ultimo pacchetto con dati per la fine del trasferimento.
- Un flusso «incompleto» (senza apertura) era già in corso quando è partita la cattura: l'inizio vero è precedente e ignoto.
- Tentativi di connessione senza risposta sono eventi anche loro: dicono che cosa l'host ha provato a fare.
- Scrivi «osservato» quando un pacchetto lo mostra, «dedotto» quando lo ricavi dall'ordine dei fatti.

## Falsi positivi e limiti
- Vicinanza nel tempo non è causa: aggiornamenti, telemetria e sincronizzazioni girano sempre e cadono per caso accanto a tutto.
- Gli orari sono quelli dell'orologio della macchina che ha catturato. Se era sbagliato o nel fuso sbagliato, tutta la linea è spostata: confrontala con un evento di orario noto prima di incrociarla con altri registri.
- Wireshark mostra gli orari nel fuso di chi guarda; il file di norma li conserva in UTC. Due persone in fusi diversi vedono ore diverse per lo stesso pacchetto.
- Catture unite da più punti possono avere pacchetti fuori ordine o doppi: verifica l'ordine con i numeri di sequenza TCP, non solo con l'orario.
- Nelle sessioni cifrate si vede quando, con chi e quanto, non che cosa. Estrarre i file trasferiti richiede che la persona usi File → Export Objects in Wireshark.
- La cattura vede solo la rete: che cosa è stato eseguito sull'host va confermato con i registri dell'host.

## Fonti
- https://unit42.paloaltonetworks.com/using-wireshark-display-filter-expressions/ — filtro d'insieme (richieste web, SYN, DNS) e ordine di revisione del traffico.
- https://unit42.paloaltonetworks.com/using-wireshark-identifying-hosts-and-users/ — identificare host e utente con DHCP, NBNS, Kerberos.
- https://unit42.paloaltonetworks.com/wireshark-tutorial-emotet-infection/ — esempio di ricostruzione in sequenza di un'infezione con orari.
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTimestamps.html — origine e precisione degli orari.
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTimezones.html — UTC nel file, ora locale a schermo, orologi sbagliati.
- https://www.wireshark.org/docs/wsug_html_chunked/ChWorkTimeFormatsSection.html — formati di visualizzazione del tempo.
