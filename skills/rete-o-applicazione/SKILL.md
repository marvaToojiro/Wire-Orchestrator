---
name: rete-o-applicazione
description: "Separa il tempo perso in rete dal tempo perso dal server o dal client, per rispondere a «è lenta la rete o l'applicazione?». Usala quando la persona dice «il sito è lento», «il server ci mette troppo», «è colpa della rete?», «dove si perde tempo» su HTTP, DNS, SMB, database o altro a domanda e risposta."
---

## Quando usarla
Lamentele di lentezza in cui rete e sistemisti si rimpallano la colpa.
Non serve per connessioni che non si aprono affatto (`handshake-tcp`) né per sapere chi occupa la banda (`chi-parla-di-piu`).

## Procedura
1. Stabilisci da che lato è la cattura (skill `primo-inquadramento`, passi 6 e 7). Senza questo i tempi non si possono attribuire.
2. Tempo di rete di base: `wire_fields {fields: ["ip.dst", "tcp.dstport", "tcp.analysis.initial_rtt"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0 || tcp.analysis.initial_rtt", group: true}`. L'iRTT è un giro di rete senza applicazione: è il metro per tutto il resto.
3. Salute della rete: `wire_expert_info {min_severity: "note"}` e `wire_fields {fields: ["tcp.stream"], filter: "tcp.analysis.retransmission || tcp.analysis.zero_window", group: true}`. Annota quali flussi hanno perdite o blocchi di finestra.
4. Tempi di risposta delle applicazioni. HTTP: `wire_fields {fields: ["tcp.stream", "http.time", "http.response.code", "http.request_in"], filter: "http.time > 1"}`. DNS: `wire_fields {fields: ["dns.qry.name", "dns.time"], filter: "dns.time > 0.2"}`. SMB: `wire_stats {kind: "smb2"}` (minimo, massimo e media per comando). Altri: `ldap.time`, `kerberos.time`, `dcerpc.time`, `rpc.time`, `icmp.resptime`.
5. Abbassa la soglia fino a trovare i casi peggiori e ordina a mente: quali richieste, verso quale server, sempre o a tratti.
6. Scomponi una richiesta lenta: `wire_fields {fields: ["frame.time_relative", "ip.src", "tcp.len", "tcp.time_delta", "tcp.flags.str", "tcp.analysis.ack_rtt"], filter: "tcp.stream == N", limit: 200}`. Trova: la richiesta, l'ACK della richiesta, il primo pacchetto con dati della risposta, l'ultimo.
7. Misura tre tratti. Richiesta → suo ACK: rete (più eventuale ACK ritardato). ACK → primo byte della risposta: elaborazione del server. Primo → ultimo byte: trasferimento (rete, finestra, dimensione).
8. Richieste senza risposta: `wire_packets {filter: "dns.flags.response == 0 && !dns.response_in"}` e `wire_packets {filter: "http.request && !http.response_in"}`; ripetizioni con `dns.retransmission`.
9. Dipendenze nascoste: `wire_packets {filter: "frame.time_relative >= A && frame.time_relative < B"}` nell'intervallo di attesa, senza filtro di flusso. Se durante l'attesa il server interroga DNS, un database o un altro servizio, il tempo è di quella dipendenza.
10. Concludi con numeri: iRTT, tempo del server, tempo di trasferimento. `wire_mark` su richiesta, ACK e primo byte della risposta.

## Filtri e campi
- `tcp.analysis.initial_rtt` — giro di rete misurato all'apertura.
- `tcp.analysis.ack_rtt` — tempo tra un segmento e il suo ACK, nel punto di cattura.
- `http.time` — tempo dalla richiesta alla risposta, scritto nel pacchetto di risposta. `http.request_in`, `http.response_in` — pacchetti collegati.
- `http2.time` — lo stesso per HTTP/2 (solo se decifrato).
- `dns.time` — tempo tra domanda e risposta DNS. `dns.response_in`, `dns.retransmission`.
- `smb2.time`, `smb.time` — tempo per comando SMB; `smb2.cmd` — quale comando.
- `ldap.time`, `kerberos.time`, `dcerpc.time`, `rpc.time` — altri protocolli a chiamata e risposta.
- `icmp.resptime` — tempo di risposta del ping, in millisecondi.
- `tcp.time_delta`, `tcp.time_relative` — attese dentro il flusso.
- `tls.handshake.type == 2 && tcp.time_delta > 0.5` — Server Hello arrivato in ritardo: lentezza già nella negoziazione TLS.
- `tcp.reassembled_in` — in quale pacchetto Wireshark ricompone un messaggio spezzato.

## Come leggere i risultati
- Tempo di risposta vicino all'iRTT: il server risponde subito, tutto il ritardo è distanza. Tempo di risposta di molte volte l'iRTT, con ACK della richiesta arrivato puntuale: è il server o ciò da cui dipende.
- La richiesta viene ritrasmessa o il suo ACK tarda molto più dell'iRTT: è la rete (o il server è così carico da non confermare).
- Risposta che parte subito ma impiega molto a finire: guarda ritrasmissioni e finestra zero in quel flusso. Se sono pulite, è solo grande.
- Cattura lato client: i tempi di risposta includono un giro di rete; togli l'iRTT per stimare il server. Cattura lato server: il tempo tra richiesta e risposta è quasi tutto del server, e la rete si vede nel ritardo degli ACK del client.
- Pausa prima della richiesta successiva del client: tempo del client (programma, browser, utente), non del server.
- DNS: risposte sopra 100–200 ms o domande ripetute rallentano ogni cosa prima ancora della connessione.
- Tutte le richieste lente allo stesso modo: rete o server sovraccarico. Lente solo alcune (una pagina, un comando SMB, una query): l'applicazione su quell'operazione.

## Falsi positivi e limiti
- `http.time` è calcolato nel pacchetto in cui Wireshark mostra la risposta. Con la ricomposizione attiva (predefinita) e una risposta su più pacchetti può essere l'ultimo, quindi includere il trasferimento. Per il primo byte usa il passo 6.
- Traffico cifrato: `http.time` non c'è. Resta valida la scomposizione sul flusso: blocco di dati del client, attesa, blocco di dati del server. Con HTTP/2 e HTTP/3 più richieste si intrecciano nello stesso flusso e il metodo regge meno.
- Un proxy, un bilanciatore o un firewall che termina la connessione risponde con il proprio iRTT: la rete oltre l'apparato non si vede.
- ACK ritardato (fino a 500 ms per norma, di solito molto meno) può sembrare rete lenta: confronta con l'iRTT.
- Una sola cattura mostra il sintomo e il lato; la prova piena richiede due catture contemporanee, client e server.
- «È il server» comprende ciò che il server aspetta dietro di sé (database, archiviazione, altri servizi) e che questa cattura può non vedere.

## Fonti
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — iRTT e analisi TCP su cui si basa il tempo di rete.
- https://www.wireshark.org/docs/man-pages/tshark.html — statistiche dei tempi di risposta (SMB, SMB2, ICMP) e loro colonne.
- https://sharkfest.wireshark.org/retrospective/sfeu/presentations17eu/23.pdf — `dns.time` come colonna e soglia di circa 200 ms.
- https://sharkfest.wireshark.org/retrospective/sfeu/presentations21eu/06.pdf — `http.time` per trovare le attese del server e dipendenza dalla ricomposizione.
- https://qacafe.com/resources/slow-application-troubleshooting-with-packet-captures — tempi HTTP alti come segno di elaborazione, non di rete.
- https://osqa-ask.wireshark.org/questions/2613/how-can-i-observe-http-request-response-latency/ — campi di tempo pronti nei pacchetti di risposta.
- https://osqa-ask.wireshark.org/questions/31375/rtt-calculation-for-server-when-wireshark-is-installed-and-capturing-on-client-side/ — i tempi cambiano con il lato di cattura.
- https://www.rfc-editor.org/rfc/rfc5681.txt — ACK ritardato e suo limite.
