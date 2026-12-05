---
name: primo-inquadramento
description: "Primo giro su una cattura che non conosci, per capire che cosa contiene, dove è stata presa e se è completa. Usala quando la persona dice «dai un'occhiata a questa cattura», «che cosa c'è qui dentro», «da dove comincio» o prima di ogni analisi più mirata."
---

## Quando usarla
All'inizio di ogni lavoro su un file o su una cattura appena fermata, quando non sai ancora che cosa cercare.
Serve anche quando i numeri non tornano e sospetti che la cattura sia incompleta o presa nel punto sbagliato.
Non serve se la persona ha già indicato un flusso o un pacchetto preciso: vai alla skill specifica.

## Procedura
1. `wire_status`: annota numero di pacchetti, durata (primo e ultimo tempo) e conteggi degli avvisi esperti. Pochi secondi o poche centinaia di pacchetti limitano ogni conclusione.
2. `wire_protocol_hierarchy`: quali protocolli ci sono e in che proporzione. Le percentuali sommate superano il 100 %, è normale: ogni pacchetto conta per tutti i suoi livelli. Tanto `data` sotto TCP o UDP vuol dire traffico che Wireshark non riconosce (porta insolita, cifrato, o flusso preso a metà).
3. `wire_conversations {layer: "ip", sort: "bytes", limit: 15}`, poi `layer: "tcp"` e `layer: "udp"`: chi parla con chi, quanto e per quanto tempo. Guarda se i byte vanno in tutti e due i versi.
4. `wire_endpoints {layer: "ip", sort: "bytes"}` e `wire_names`: dai un nome agli indirizzi più attivi.
5. `wire_expert_info {min_severity: "note"}`: leggi i gruppi, non i singoli pacchetti. Separa gli avvisi che parlano della cattura (segmenti non catturati) da quelli che parlano della rete (ritrasmissioni, finestra zero, reset).
6. Dove è stata presa. `wire_stats {kind: "ip_ttl"}` oppure `wire_fields {fields: ["ip.src", "ip.ttl"], filter: "tcp.flags.syn == 1", group: true}`: chi parte con TTL 64, 128 o 255 esatti non ha attraversato router, quindi sta sullo stesso segmento del punto di cattura (o è la macchina che cattura). Ogni router toglie 1.
7. Conferma con i tempi della stretta di mano: `wire_fields {fields: ["tcp.stream", "tcp.flags.str", "frame.time_relative", "tcp.time_delta"], filter: "tcp.flags.syn == 1 || tcp.time_relative < 1", limit: 60}`. Attesa lunga tra SYN e SYN/ACK e ACK immediato: sei vicino al client. SYN/ACK immediato e ACK che tarda: sei vicino al server. Due attese simili: sei in mezzo.
8. Cattura fatta sulla macchina stessa: `wire_packets {filter: "frame.len > 1514"}` (pacchetti più grandi di quanto la rete trasporta: la scheda li spezza dopo la cattura) e `wire_packets {filter: "eth && frame.len < 60"}` (trame in uscita senza riempimento). Compaiono in un solo verso: quel verso parte dalla macchina che cattura.
9. Un lato o due: in `wire_conversations` a livello TCP, conversazioni con dati in un verso solo e zero nell'altro indicano una cattura a senso unico (specchio di porta configurato per una direzione, percorso asimmetrico). Lo conferma `wire_packets {filter: "tcp.analysis.ack_lost_segment"}` in grande numero.
10. Completezza: `wire_packets {filter: "frame.cap_len < frame.len", limit: 5}` (pacchetti troncati dal limite di cattura), `tcp.analysis.lost_segment` (buchi nei numeri di sequenza), `wire_fields {fields: ["tcp.completeness.str"], filter: "tcp", group: true}` (quante conversazioni hanno inizio e fine). Chiudi dicendo alla persona, in tre righe: che cosa c'è, dove è stata presa, che cosa manca.

## Filtri e campi
- `frame.cap_len < frame.len` — pacchetto salvato solo in parte (snaplen): il contenuto oltre il taglio non c'è.
- `tcp.analysis.ack_lost_segment` — un ACK conferma dati che la cattura non ha: li ha persi chi catturava, non la rete.
- `tcp.analysis.lost_segment` — salto in avanti nei numeri di sequenza: perdita vera oppure cattura incompleta.
- `tcp.completeness` — somma di SYN 1, SYN/ACK 2, ACK 4, dati 8, FIN 16, RST 32. `tcp.completeness == 7` è la sola stretta di mano; `tcp.completeness.str` dà le stesse cose in lettere.
- `ip.ttl`, `ipv6.hlim` — salti rimasti; servono a stimare la distanza dal mittente.
- `frame.len > 1514`, `eth && frame.len < 60` — segni di cattura locale.
- `frame.interface_name` — interfaccia di ogni pacchetto, se il file la registra (pcapng).
- `vlan`, `gre`, `vxlan`, `erspan` — incapsulamenti che rivelano uno specchio remoto o un tunnel.
- `_ws.malformed` — pacchetti che Wireshark non riesce a leggere fino in fondo.

## Come leggere i risultati
- Molti «ACKed unseen segment» con poche ritrasmissioni: la cattura ha perso pacchetti. Le percentuali di perdita calcolate dopo non valgono.
- «Previous segment not captured» seguito dalla ritrasmissione dello stesso tratto: perdita reale, avvenuta prima del punto di cattura.
- `tcp.completeness.str` quasi sempre senza SYN: la cattura è partita a connessioni già aperte. Mancano MSS, scala della finestra e iRTT; le finestre calcolate sono inaffidabili.
- Ogni pacchetto compare due volte a pochi microsecondi, con lo stesso `ip.id`: specchio di porta che copia ingresso e uscita, o due VLAN. Non sono ritrasmissioni.
- TTL del client pieno e TTL del server ridotto: cattura dal lato client; il contrario per il lato server.

## Falsi positivi e limiti
- I pacchetti scartati durante la cattura sono scritti solo nelle proprietà del file. Chiedi alla persona di aprire Statistiche › Proprietà del file di cattura e leggere la riga dei pacchetti scartati (dropped) per interfaccia; il formato pcap classico non la conserva.
- Gli avvisi «not captured» all'inizio del file sono normali: la cattura è partita a metà dei flussi.
- Il controllo dei checksum è spento per impostazione predefinita; checksum «sbagliati» in uscita su una cattura locale sono un effetto della scheda, non un guasto.
- Il TTL di partenza si deduce (64, 128, 255 sono i valori comuni): un apparato può usarne altri.
- Uno specchio di porta altera i tempi di poco e sotto carico scarta pacchetti: non confondere i suoi buchi con perdite di rete.

## Fonti
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatSummary.html — che cosa mostrano le proprietà del file di cattura.
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatHierarchy.html — colonne della gerarchia e perché le percentuali superano 100.
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatConversations.html — conversazioni, inizio e durata.
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — significato degli avvisi TCP e di `tcp.completeness`.
- https://wiki.wireshark.org/CaptureSetup/Ethernet — punti di cattura (host, specchio, tap) e loro difetti.
- https://wiki.wireshark.org/CaptureSetup/Offloading — trame giganti e checksum nelle catture locali.
- https://blog.packet-foo.com/2014/05/the-drawbacks-of-local-packet-captures/ — segni di una cattura fatta sulla macchina.
- https://osqa-ask.wireshark.org/questions/43100/how-to-locate-wireshark-location-using-trace-file — TTL e tempi della stretta di mano per localizzare la cattura.
