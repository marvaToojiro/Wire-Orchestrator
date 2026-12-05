---
name: chi-parla-di-piu
description: "Trova chi consuma più banda, verso dove, con quale protocollo e in quali momenti. Usala quando la persona chiede «chi sta saturando la linea», «chi parla di più», «top talkers», «che cosa occupa la banda» o vuole una linea di base del traffico normale."
---

## Quando usarla
Rete lenta per tutti, linea satura, bolletta dati inattesa, oppure bisogno di una fotografia del traffico normale da confrontare in futuro.
Non serve per capire perché una singola connessione è lenta: lì usa `rete-o-applicazione`.

## Procedura
1. `wire_status`: annota la durata D della cattura in secondi. Tutti i volumi vanno divisi per D per diventare velocità: bit/s medi = byte × 8 / D.
2. `wire_endpoints {layer: "ip", sort: "bytes", limit: 15}`: i primi per byte totali, con inviati e ricevuti separati. Ripeti con `layer: "ipv6"` se la gerarchia mostra IPv6. Calcola la quota di ciascuno sul totale.
3. `wire_conversations {layer: "ip", sort: "bytes", limit: 15}`: le coppie. Un indirizzo può essere primo perché parla con molti (server, proxy, resolver) o per una sola coppia pesante: qui si vede.
4. `wire_conversations {layer: "tcp", sort: "bytes", limit: 15}` e `layer: "udp"`: le singole connessioni con le porte. La porta bassa o nota indica il servizio. `wire_stats {kind: "ip_destinations"}` riassume destinazioni e porte.
5. `wire_protocol_hierarchy`: quota di byte per protocollo. `wire_names` per dare un nome (DNS, SNI, host HTTP) agli indirizzi in cima alla lista.
6. `wire_io {interval_s: 1}` (per catture lunghe scegli un intervallo che dia 50–200 righe): cerca picchi e gradini. Annota inizio e fine di ogni picco.
7. Per ogni picco: `wire_filter {filter: "frame.time_relative >= 120 && frame.time_relative < 130"}` con i tuoi tempi, poi `wire_conversations {layer: "ip", sort: "bytes", only_displayed: true}` e `wire_protocol_hierarchy {only_displayed: true}`: chi e che cosa c'era in quel momento.
8. Per seguire un solo indirizzo nel tempo: `wire_filter {filter: "ip.addr == 192.0.2.10"}` e `wire_io {interval_s: 1, only_displayed: true}`. Traffico piatto e continuo: copia, backup, streaming. Raffiche regolari: sincronizzazioni o controlli periodici.
9. `wire_stats {kind: "packet_lengths"}`: molti pacchetti grandi indicano trasferimenti; molti piccoli indicano traffico interattivo, voce, scansioni o conferme.
10. Rumore di fondo: `wire_packets {filter: "eth.dst.ig == 1", limit: 20}` per broadcast e multicast. Poi togli il filtro con `wire_filter {filter: ""}` e segna con `wire_mark` un pacchetto di ogni conversazione da mostrare.

## Filtri e campi
- `ip.addr == 192.0.2.10` — tutto il traffico da o verso un indirizzo; `ip.src`, `ip.dst` per un verso solo.
- `ip.addr == 10.0.0.0/8` — un'intera rete.
- `frame.time_relative >= 120 && frame.time_relative < 130` — una finestra di tempo, in secondi dall'inizio.
- `tcp.stream == 0`, `udp.stream == 0` — una sola conversazione.
- `frame.len` — lunghezza del pacchetto sul filo; `tcp.len` — soli dati dell'applicazione.
- `eth.dst.ig == 1` — broadcast e multicast; `eth.dst == ff:ff:ff:ff:ff:ff` — solo broadcast.
- `ip.dst == 224.0.0.0/4` — multicast IPv4.
- `tcp.port in {80, 443, 8000..8100}` — un gruppo di porte.
- `ip.dsfield.dscp` — classe di servizio, se la rete la usa per dare priorità.
- `wire_fields {fields: ["ip.src", "ip.dst", "tcp.dstport"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0", group: true}` — chi apre più connessioni e verso dove (conta connessioni, non byte).

## Come leggere i risultati
- Conta i byte, non i pacchetti: mille conferme pesano meno di dieci segmenti pieni.
- Guarda il verso. Molti byte ricevuti da un client: scarica. Molti inviati: carica (backup, sincronizzazione, oppure dati che escono e che conviene spiegare).
- Un solo indirizzo sopra metà del totale è il primo indiziato; molti indirizzi con quote simili indicano un uso diffuso, non un colpevole.
- La media nasconde i picchi: una linea può essere satura per 10 secondi al minuto con una media bassa. Vale il valore massimo di `wire_io` confrontato con la capacità della linea.
- Molte connessioni brevi verso molte destinazioni da un solo indirizzo: non è banda, è una scansione o un'applicazione che riprova.
- Linea di base: annota per fascia oraria byte/s medi e di picco, primi cinque indirizzi, quote per protocollo. Senza un confronto con un periodo normale non si può dire che un valore è anomalo.

## Falsi positivi e limiti
- Vedi solo ciò che passa dal punto di cattura. Su una porta di accesso il primo è sempre quella macchina; dietro un NAT o un proxy tutti gli utenti hanno lo stesso indirizzo.
- Il volume non è la capacità: sapere che la linea è satura richiede di conoscerne la velocità. Chiedila alla persona.
- Con una cattura duplicata (specchio in ingresso e uscita) i volumi sono doppi; con pacchetti scartati sono sottostimati. Controlla prima con `primo-inquadramento`.
- Catture locali con trame più grandi di 1514 byte: i byte sono giusti, il numero di pacchetti è più basso del vero.
- Backup, aggiornamenti e videochiamate sono primi in classifica legittimi. Chiedi prima di chiamarli problema.
- Traffico cifrato o in tunnel (VPN, `esp`, `gre`) mostra solo i due capi del tunnel, non chi c'è dentro.

## Fonti
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatConversations.html — colonne delle conversazioni e limite al filtro mostrato.
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatHierarchy.html — quota di byte e bit/s per protocollo.
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatIOGraphs.html — traffico per intervallo e valori calcolabili.
- https://www.wireshark.org/docs/man-pages/tshark.html — statistiche `conv`, `endpoints`, `io,stat`, destinazioni e lunghezze.
- https://osqa-ask.wireshark.org/questions/25575/sort-by-bandwidth-used-and-show-ip-addressnetwork-name — volume contro banda: dividere per il tempo.
- https://www.golinuxcloud.com/measure-bandwidth-wireshark/ — ordinare gli endpoint per byte e leggere il grafico nel tempo.
- https://wiki.wireshark.org/CaptureSetup/Ethernet — che cosa vede ogni punto di cattura.
