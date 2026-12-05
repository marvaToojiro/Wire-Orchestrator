---
name: scansioni-di-porte
description: "Riconosce ricognizione e scansioni in una cattura (SYN, connect, FIN/NULL/Xmas, UDP, sweep ICMP e ARP) e le distingue dal monitoraggio legittimo. Usala quando chiedono «qualcuno sta scansionando la rete?», «chi prova tutte queste porte?», «perché vedo tanti SYN o RST?»."
---

## Quando usarla
Quando un host apre connessioni verso molte porte o molti indirizzi, quando ci sono tanti SYN senza risposta, tanti RST o tanti «porta irraggiungibile». Serve anche per capire che cosa ha scoperto chi ha scansionato. Non serve per analizzare un attacco già riuscito su un servizio: lì si passa alle skill sul protocollo. Voci MITRE ATT&CK: T1046 (scoperta dei servizi di rete), T1018 (scoperta di host), T1595 (scansione attiva dall'esterno).

## Procedura
1. `wire_status` e `wire_protocol_hierarchy`: durata della cattura e peso di TCP senza dati, ICMP e ARP. Una scansione produce molti pacchetti piccoli e pochi byte.
2. `wire_fields {fields: ["ip.src","ip.dst"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0", group: true}`: chi apre connessioni e verso chi. Cerca una sorgente che domina.
3. Per la sorgente sospetta: `wire_fields {fields: ["ip.dst","tcp.dstport"], filter: "ip.src == <IP> && tcp.flags.syn == 1 && tcp.flags.ack == 0", group: true, limit: 500}`. Molte porte diverse su un solo host = scansione verticale. La stessa porta su molti host = scansione orizzontale (sweep). Regola pratica, non una soglia ufficiale: più di 20–30 porte o host distinti in pochi secondi o minuti merita attenzione; centinaia o mille porte (l'insieme predefinito di molti scanner) lasciano pochi dubbi.
4. Guarda le risposte: `wire_fields {fields: ["tcp.srcport"], filter: "ip.dst == <IP> && tcp.flags.syn == 1 && tcp.flags.ack == 1", group: true}` elenca le porte trovate aperte; `tcp.flags.reset == 1 && ip.dst == <IP>` quelle chiuse. In una scansione i SYN senza risposta e i RST superano di molto i SYN/ACK.
5. Distingui SYN scan e connect scan sulle porte aperte con `wire_packets {filter: "ip.addr == <IP> && tcp.completeness == 35"}`: SYN, SYN/ACK e poi RST senza completare (valore 35 = 1+2+32) indica una scansione «a metà». Stretta di mano completa e chiusura immediata senza dati (`tcp.completeness.data == 0` con `tcp.completeness.syn-ack == 1`) indica connect scan.
6. Cerca le combinazioni di flag anomale: `wire_packets {filter: "tcp.flags in {0x000, 0x001, 0x029}"}` (NULL, solo FIN, Xmas). Un FIN isolato fuori da una connessione esistente non è normale.
7. UDP: `wire_fields {fields: ["ip.dst","udp.dstport"], filter: "ip.src == <IP> && udp", group: true}` e poi `icmp.type == 3 && icmp.code == 3` verso la sorgente: molte porte UDP diverse con datagrammi vuoti (`udp.length == 8`) e molte risposte «porta irraggiungibile».
8. Sweep di host: `wire_fields {fields: ["ip.src","ip.dst"], filter: "icmp.type in {8, 13, 17}", group: true}` per i ping verso molti indirizzi; `wire_fields {fields: ["arp.src.proto_ipv4","arp.dst.proto_ipv4"], filter: "arp.opcode == 1 && !arp.isgratuitous", group: true}` per richieste ARP in sequenza su tutta la sottorete.
9. `wire_io {interval_s: 1}` dopo `wire_filter` sulla sorgente: ritmo (raffica o lenta e costante) e momento di inizio e fine.
10. `wire_mark` sul primo e sull'ultimo pacchetto della scansione e su un SYN/ACK per ogni porta trovata aperta, con commento. Riporta: sorgente, bersagli, tipo, intervallo di tempo, porte aperte scoperte.

## Filtri e campi
- `tcp.flags.syn == 1 && tcp.flags.ack == 0` — tentativi di connessione (primo SYN).
- `tcp.flags.syn == 1 && tcp.flags.ack == 1` — porta aperta che risponde.
- `tcp.flags.reset == 1` — rifiuti e chiusure brusche.
- `tcp.flags == 0x000`, `tcp.flags == 0x001`, `tcp.flags == 0x029` — NULL, solo FIN, Xmas (FIN+PSH+URG).
- `tcp.completeness` — riassunto della conversazione: 1 solo SYN, 33 SYN e RST, 35 SYN, SYN/ACK, RST. Vale per tutta la conversazione, non per il singolo pacchetto.
- `tcp.analysis.retransmission && tcp.flags.syn == 1` — SYN ripetuti perché nessuno risponde (porta filtrata).
- `tcp.window_size_value`, `tcp.options.mss_val`, `ip.ttl` — impronta dello strumento: SYN tutti uguali, finestra piccola (per esempio 1024) e senza le solite opzioni sono tipici di uno scanner, non di un sistema operativo.
- `icmp.type == 3 && icmp.code == 3` — porta UDP chiusa; altri codici (1, 2, 9, 10, 13) indicano un filtro.
- `icmp.type == 8`, `icmp.type == 13`, `icmp.type == 17` — ping, richiesta di orario, richiesta di maschera.
- `arp.opcode == 1`, `arp.dst.proto_ipv4`, `arp.src.proto_ipv4` — richieste ARP e indirizzi cercati.

## Come leggere i risultati
- Porta aperta: SYN → SYN/ACK. Chiusa: SYN → RST. Filtrata: SYN ripetuto senza risposta, oppure ICMP tipo 3.
- NULL, FIN e Xmas: una porta chiusa risponde RST, una aperta tace. Windows e alcuni apparati rispondono RST sempre, quindi il risultato vale poco.
- UDP: silenzio vuol dire «aperta o filtrata»; solo la risposta ICMP dice «chiusa». Le scansioni UDP sono lente perché gli host limitano le risposte ICMP.
- Porte in sequenza o in ordine casuale ma tutte diverse, tempi regolari, pacchetti identici: è uno strumento. Poche porte note (80, 443, 445, 3389) su molti host: ricerca mirata di un servizio.
- Conta soprattutto che cosa ha risposto: l'elenco delle porte aperte è ciò che chi scansiona ha imparato.

## Falsi positivi e limiti
- Scanner di vulnerabilità aziendali, sistemi di monitoraggio, inventario, bilanciatori con controlli di salute: stesso aspetto. Chiedi se la sorgente è uno di questi prima di allarmare.
- Client che ritentano verso un server spento producono molti SYN, ma verso una sola porta e un solo host.
- Applicazioni peer-to-peer, ricerca di stampanti e servizi, ARP di un router o di un server DHCP toccano molti host senza essere ricognizione.
- Una scansione lenta (un tentativo ogni minuti) non si vede in una cattura breve. Una cattura presa su un solo host mostra solo la parte che lo riguarda; dietro NAT la sorgente vera è nascosta.
- Se la cattura è in un solo verso, mancano le risposte: non concludere «filtrata» senza vedere entrambi i versi.

## Fonti
- https://nmap.org/book/man-port-scanning-techniques.html — che cosa si vede in rete per ogni tipo di scansione e come rispondono porte aperte, chiuse, filtrate.
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — significato dei valori di `tcp.completeness`.
- https://attack.mitre.org/techniques/T1046/ — tecnica e indicazioni di rilevamento (connessioni rapide verso molti servizi o host).
- https://osqa-ask.wireshark.org/questions/3303/tcp-stealth-scan-display-filter/ — filtri sui flag per le scansioni «nascoste».
- https://www.infosecmatter.com/?p=11946 — tabella di filtri per SYN, NULL, Xmas, UDP, sweep ICMP e ARP (incrociata con le altre fonti).
- https://www.wireshark.org/docs/dfref/t/tcp.html — nomi dei campi TCP.
