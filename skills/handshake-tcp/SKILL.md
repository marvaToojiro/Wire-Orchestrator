---
name: handshake-tcp
description: "Analizza l'apertura delle connessioni TCP, cioè latenza iniziale (iRTT), opzioni negoziate (MSS, scala della finestra, SACK), SYN senza risposta, reset e connessioni rifiutate. Usala quando la persona dice «non si connette», «connessione rifiutata», «va in timeout», «quanto è lontano il server» o «la connessione parte lenta»."
---

## Quando usarla
Connessioni che non si aprono, che si aprono in ritardo o che cadono subito; oppure per misurare la distanza di rete tra i due capi.
Non serve se la cattura parte a connessione già aperta: senza SYN non c'è nulla da leggere qui.

## Procedura
1. Quadro generale: `wire_fields {fields: ["tcp.completeness.str"], filter: "tcp", group: true}`. Le lettere dicono che cosa ha visto la cattura per ogni connessione (SYN, SYN/ACK, ACK, dati, FIN, RST). Solo SYN: nessuna risposta. SYN più RST: rifiutata.
2. Elenca le aperture: `wire_fields {fields: ["tcp.stream", "ip.src", "ip.dst", "tcp.dstport", "tcp.options.mss_val", "tcp.options.wscale.shift", "tcp.options.sack_perm", "tcp.window_size_value"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0"}`.
3. Le risposte: stessi campi con filtro `tcp.flags.syn == 1 && tcp.flags.ack == 1`. Confronta SYN e SYN/ACK della stessa connessione.
4. Latenza: `wire_fields {fields: ["tcp.stream", "ip.dst", "tcp.analysis.initial_rtt"], filter: "tcp.analysis.initial_rtt", group: true}`. È il tempo da SYN ad ACK finale, cioè circa un giro completo andata e ritorno, ovunque sia il punto di cattura.
5. Dove sta il ritardo: `wire_fields {fields: ["tcp.stream", "tcp.flags.str", "tcp.time_delta"], filter: "tcp.stream == N && tcp.time_relative < 1"}`. Guarda le due attese: SYN→SYN/ACK e SYN/ACK→ACK.
6. SYN ripetuti: `wire_packets {filter: "tcp.analysis.retransmission && tcp.flags.syn == 1"}`. Raggruppa per destinazione: `wire_fields {fields: ["ip.dst", "tcp.dstport"], filter: "tcp.analysis.retransmission && tcp.flags.syn == 1 && tcp.flags.ack == 0", group: true}`.
7. Rifiuti: `wire_fields {fields: ["ip.src", "tcp.srcport"], filter: "tcp.flags.reset == 1 && tcp.seq == 1 && tcp.ack == 1", group: true}`: RST in risposta diretta a un SYN, quindi porta chiusa o filtro che rifiuta. Cerca anche `wire_packets {filter: "icmp.type == 3"}`: un router o un firewall che dichiara la destinazione irraggiungibile.
8. Reset dopo l'apertura: `wire_packets {filter: "tcp.flags.reset == 1 && tcp.completeness.str contains \"D\""}`. Apri il pacchetto con `wire_packet` e guarda chi lo invia e che cosa lo precede.
9. Segna con `wire_mark` il SYN e la sua risposta (o l'ultimo SYN senza risposta) per ogni caso da mostrare.

## Filtri e campi
- `tcp.flags.syn == 1 && tcp.flags.ack == 0` — SYN del client. `tcp.flags.syn == 1 && tcp.flags.ack == 1` — SYN/ACK del server.
- `tcp.analysis.initial_rtt` — iRTT, presente nei pacchetti delle connessioni di cui la cattura ha la stretta di mano completa. `tcp.analysis.initial_rtt > 0.2` — connessioni con più di 200 ms di giro.
- `tcp.options.mss_val` — dimensione massima del segmento dichiarata. `tcp.flags.syn == 1 && tcp.options.mss_val < 1400` — valori bassi.
- `tcp.options.wscale.shift`, `tcp.options.wscale.multiplier` — scala della finestra (spostamento da 0 a 14).
- `tcp.options.sack_perm` — SACK permesso. `tcp.options.timestamp.tsval` — marcatempo TCP in uso.
- `tcp.window_size_scalefactor` — fattore applicato: `-1` sconosciuto (SYN non catturato), `-2` scala non usata.
- `tcp.completeness == 7` — sola stretta di mano; `tcp.completeness == 1` — solo SYN; `tcp.completeness == 33` — SYN e RST.
- `tcp.connection.syn`, `tcp.connection.synack`, `tcp.connection.rst` — gli stessi eventi come avvisi esperti.
- `tcp.analysis.reused_ports` — nuovo SYN sulle stesse porte di una connessione precedente.
- `icmp.type == 3` — destinazione irraggiungibile; il codice dentro il pacchetto dice perché.

## Come leggere i risultati
- SYN ripetuto a intervalli che raddoppiano (circa 1, 2, 4 secondi; 3 secondi sui sistemi più vecchi) senza risposta: il SYN o la risposta si perdono. Cause tipiche: firewall che scarta in silenzio, host spento, instradamento sbagliato al ritorno.
- SYN seguito subito da RST: l'host è raggiungibile ma nessuno ascolta su quella porta, oppure un firewall rifiuta in modo esplicito.
- SYN/ACK ripetuto: il server ha risposto ma non vede l'ACK finale. Si perde verso il server.
- Lato client, SYN→SYN/ACK è quasi tutto l'iRTT. Lato server lo è SYN/ACK→ACK. Se dal lato server il SYN/ACK tarda, è il server (sovraccarico, coda delle connessioni piena), non la rete.
- iRTT come ordine di grandezza: sotto 1 ms stessa rete locale, da pochi a decine di ms stessa regione, oltre 100 ms tratta intercontinentale o satellitare. È la base con cui confrontare ogni altro tempo.
- MSS 1460 (IPv4) o 1440 (IPv6) è il normale Ethernet. Valori più bassi indicano tunnel, VPN, PPPoE o un apparato che abbassa l'MSS. Vale il più piccolo dei due dichiarati.
- Scala della finestra e SACK funzionano solo se li dichiarano entrambi. Scala assente da un lato: finestra al massimo 65535 byte, lenta su percorsi lunghi e veloci. SACK assente: il recupero dalle perdite è più lento.
- La finestra scritta nel SYN e nel SYN/ACK non è mai scalata.

## Falsi positivi e limiti
- Wireshark chiama «ritrasmissione» anche un SYN ripetuto: non è perdita di dati, è mancata risposta.
- Scansioni e controlli di disponibilità producono molti SYN senza seguito e molti RST: sono voluti. Chiedi se è in corso un controllo.
- Un RST al posto del FIN dopo uno scambio completo è spesso una chiusura sbrigativa di browser e bilanciatori, non un errore.
- Un firewall o un proxy in mezzo può rispondere al posto del server: iRTT molto più basso del previsto e TTL diverso tra SYN/ACK e dati lo tradiscono.
- Le opzioni possono essere riscritte lungo il percorso: da un solo punto di cattura vedi ciò che passa lì, non ciò che l'altro capo ha inviato.
- Da un solo lato non puoi dire se si è perso il SYN all'andata o il SYN/ACK al ritorno: serve una cattura vicino al server.

## Fonti
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — `tcp.completeness`, porte riusate, ruolo dell'iRTT nell'analisi.
- https://www.rfc-editor.org/rfc/rfc9293.txt — stretta di mano, quando si invia un RST, MSS predefinito e calcolo.
- https://www.rfc-editor.org/rfc/rfc7323.txt — scala della finestra e marcatempo: solo nel SYN, devono dichiararli entrambi, massimo 14.
- https://www.rfc-editor.org/rfc/rfc6298.txt — timer iniziale di 1 secondo (3 in passato) e raddoppio.
- https://osqa-ask.wireshark.org/questions/43100/how-to-locate-wireshark-location-using-trace-file — attese della stretta di mano e TTL secondo il lato di cattura.
- https://leanpub.com/read/practical-wireshark/chapter-9-tcp-under-the-microscope-handshakes-retransmissions-and-sequence-analysis — SYN senza risposta contro RST, filtri sulla completezza.
- https://blog.packet-foo.com/2013/06/spurious-retransmissions/ — SYN ripetuti segnati come ritrasmissioni e SYN/ACK ripetuti.
