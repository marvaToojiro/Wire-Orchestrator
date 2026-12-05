---
name: ritrasmissioni-tcp
description: "Distingue ritrasmissioni, fast retransmission, ritrasmissioni spurie, ACK duplicati, pacchetti fuori ordine e segmenti persi, e dice dove sta la perdita rispetto al punto di cattura. Usala quando la persona vede «righe nere e rosse», chiede «c'è perdita di pacchetti», «perché tante ritrasmissioni» o «la rete perde»."
---

## Quando usarla
Trasferimenti lenti o a scatti, avvisi esperti pieni di ritrasmissioni e ACK duplicati, sospetto di linea che perde.
Non serve per i SYN ripetuti (usa `handshake-tcp`) né per i blocchi da finestra piena (usa `finestra-zero`).

## Procedura
1. `wire_expert_info {min_severity: "note"}`: annota quante ritrasmissioni, fast retransmission, spurie, fuori ordine, ACK duplicati, «previous segment not captured» e «ACKed unseen segment».
2. Prima la qualità della cattura: molti `tcp.analysis.ack_lost_segment` vogliono dire che chi catturava ha perso pacchetti. In quel caso gli altri conteggi sono gonfiati: dillo e abbassa la fiducia.
3. Dove si concentrano: `wire_fields {fields: ["tcp.stream", "ip.src", "ip.dst"], filter: "tcp.analysis.retransmission", group: true}`. Tutte su un flusso o un host: problema di quel percorso. Sparse su tutti: tratto comune o punto di cattura.
4. Quanto pesano: per i flussi in cima conta i segmenti con dati (`wire_packets {filter: "tcp.stream == N && tcp.len > 0", limit: 1}` dà il totale) e fai la percentuale di ritrasmessi.
5. Di che tipo: `wire_fields {fields: ["tcp.stream", "tcp.seq", "tcp.len", "tcp.analysis.rto", "tcp.time_delta"], filter: "tcp.stream == N && tcp.analysis.retransmission"}`. Guarda anche `tcp.analysis.fast_retransmission` e `tcp.analysis.spurious_retransmission` sullo stesso flusso.
6. Dove sta la perdita: prendi il `tcp.seq` di una ritrasmissione e cerca `wire_packets {filter: "tcp.stream == N && tcp.seq == S"}`. Due righe (originale e copia): il pacchetto è passato dal punto di cattura e si è perso dopo, oppure si è perso il suo ACK al ritorno. Una riga sola, preceduta da «previous segment not captured»: si è perso prima del punto di cattura.
7. ACK duplicati: `wire_fields {fields: ["tcp.stream", "ip.src", "tcp.analysis.duplicate_ack_num"], filter: "tcp.analysis.duplicate_ack_num >= 3", limit: 50}`. Chi li invia è il ricevente che ha notato un buco. Con SACK attivo (`tcp.options.sack_le` presente) il pacchetto dice quali tratti sono arrivati.
8. Quando: `wire_filter {filter: "tcp.analysis.retransmission"}` e `wire_io {interval_s: 1, only_displayed: true}`. A raffiche in certi momenti: congestione. Costante e proporzionale al traffico: linea o cavo difettoso. Poi `wire_filter {filter: ""}`.
9. Controlla i doppioni: `wire_fields {fields: ["ip.id", "tcp.seq", "frame.time_delta"], filter: "tcp.stream == N && tcp.analysis.retransmission", limit: 20}`. Stesso `ip.id` dell'originale e distanza di microsecondi: copia dello specchio di porta, non ritrasmissione.
10. `wire_mark` su originale, ACK duplicati e ritrasmissione di un caso esemplare.

## Filtri e campi
- `tcp.analysis.retransmission` — segmento già visto e rispedito. Comprende anche le rapide e le spurie.
- `tcp.analysis.fast_retransmission` — rispedito dopo ACK duplicati, senza aspettare il timer.
- `tcp.analysis.spurious_retransmission` — rispedito benché l'ACK fosse già passato dal punto di cattura.
- `tcp.analysis.out_of_order` — arrivato in ritardo rispetto ai successivi, ma entro pochi millisecondi.
- `tcp.analysis.duplicate_ack`, `tcp.analysis.duplicate_ack_num` — ACK ripetuto e suo numero d'ordine.
- `tcp.analysis.lost_segment` — buco nella sequenza visto dalla cattura. `tcp.analysis.ack_lost_segment` — ACK di dati mai catturati.
- `tcp.analysis.rto` — quanto ha aspettato il mittente prima di rispedire. `tcp.analysis.ack_rtt` — tempo tra segmento e ACK.
- `tcp.options.sack_le`, `tcp.options.sack.count` — blocchi SACK. `tcp.options.sack.dsack` — il ricevente segnala di aver ricevuto un doppione.
- `tcp.analysis.keep_alive` — mantenimento della connessione: non è perdita.
- `tcp.analysis.flags && !tcp.analysis.window_update` — tutti gli eventi TCP anomali, senza gli aggiornamenti di finestra.
- `tcp.seq`, `tcp.nxtseq`, `tcp.ack`, `ip.id` — per riconoscere lo stesso segmento.

## Come leggere i risultati
- Ritrasmissione dopo un'attesa lunga (`tcp.analysis.rto` da 200 ms a oltre 1 secondo): scaduto il timer. È la più costosa: blocca il flusso e riduce la velocità. Indica perdita dell'ultimo tratto di dati, perdita pesante o ACK persi.
- Fast retransmission: tre ACK duplicati e ritrasmissione entro circa 20 ms dall'ultimo. Perdita isolata, recuperata in fretta.
- Fuori ordine: Wireshark lo decide se il segmento arriva entro l'iRTT (o 3 ms se l'iRTT manca) dal buco. Percorsi paralleli o bilanciamento; pochi casi non rallentano, molti provocano ACK duplicati e fast retransmission inutili.
- Spuria: il ricevente aveva già confermato. Sei vicino al ricevente e l'ACK si è perso verso il mittente, oppure il timer del mittente è troppo corto per quel percorso. Un `tcp.options.sack.dsack` lo conferma.
- Originale visto e poi ritrasmesso: la perdita è a valle del punto di cattura (verso il ricevente) o sul ritorno. Solo la copia: è a monte (verso il mittente). Per esserne certi serve una seconda cattura dall'altro lato.
- Come ordine di grandezza, non come norma: sotto l'1 ‰ dei segmenti con dati di rado si sente; sopra l'1 % un trasferimento rallenta in modo evidente. Conta di più il tipo: poche scadenze di timer pesano più di molte ritrasmissioni rapide.

## Falsi positivi e limiti
- ACK duplicati non provano una perdita: li causano anche il fuori ordine e i doppioni.
- Cattura sulla macchina mittente: vedi i pacchetti prima che escano, quindi originale e copia ci sono sempre e la perdita sembra sempre «a valle».
- Senza la stretta di mano manca l'iRTT e la distinzione tra fuori ordine e ritrasmissione è meno affidabile.
- Wireshark classifica con regole fisse sui tempi: un caso al limite può avere l'etichetta sbagliata. Controlla a mano i casi su cui basi la conclusione.
- Reti senza fili e mobili hanno perdite fisiologiche più alte di una rete cablata.
- La cattura dice che un pacchetto si è perso e da che parte, non quale apparato lo ha scartato.

## Fonti
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — regole esatte di ogni etichetta (20 ms, iRTT o 3 ms, precedenze).
- https://wiki.wireshark.org/TCP_Analyze_Sequence_Numbers — significato pratico di ciascun avviso.
- https://www.rfc-editor.org/rfc/rfc5681.txt — ACK duplicato, soglia di tre, perdita contro riordino.
- https://www.rfc-editor.org/rfc/rfc6298.txt — timer di ritrasmissione e raddoppio.
- https://blog.packet-foo.com/2013/06/spurious-retransmissions/ — ritrasmissioni spurie, doppioni e posizione della cattura.
- https://osqa-ask.wireshark.org/questions/43100/how-to-locate-wireshark-location-using-trace-file — originale più copia contro sola copia per localizzare la perdita.
