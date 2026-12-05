---
name: beaconing
description: "Cerca canali di comando e controllo riconoscendo connessioni che si ripetono a intervalli regolari verso la stessa destinazione, con dimensioni simili, e le distingue da aggiornamenti, NTP e telemetria. Usala quando chiedono «c'è un beacon?», «questo host chiama casa?», «perché si collega sempre lì ogni tot secondi?»."
---

## Quando usarla
Quando si sospetta un host compromesso che contatta un server esterno a ritmo fisso, o quando una destinazione rara compare tante volte. Serve una cattura lunga: almeno una decina di ripetizioni, meglio ore. In una cattura di pochi minuti si vedono solo i beacon veloci. Voci MITRE ATT&CK: T1071 (protocolli applicativi, .001 web, .004 DNS), T1573 (canale cifrato), T1571 (porta non standard), T1568 (risoluzione dinamica).

## Procedura
1. `wire_status`: durata della cattura. Se è sotto i 10 minuti, dillo: l'assenza di beacon non prova nulla.
2. Conta le connessioni per coppia: `wire_fields {fields: ["ip.src","ip.dst","tcp.dstport"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0", group: true}`. Le coppie con molte connessioni verso un solo indirizzo esterno sono i candidati. Per UDP e DNS: `wire_fields {fields: ["ip.src","dns.qry.name"], filter: "dns.flags.response == 0", group: true}`.
3. Dai un nome alle destinazioni con `wire_names` e con `wire_fields {fields: ["ip.dst","tls.handshake.extensions_server_name"], filter: "tls.handshake.type == 1", group: true}`. Metti da parte quelle note e attese; tieni quelle rare, senza nome, o raggiunte da un solo host.
4. Misura gli intervalli del candidato: `wire_fields {fields: ["frame.time_relative","frame.time_delta_displayed","tcp.stream"], filter: "ip.src == <A> && ip.dst == <B> && tcp.flags.syn == 1 && tcp.flags.ack == 0", limit: 500}`. Se il delta non è riferito ai soli pacchetti filtrati, calcola tu le differenze tra i `frame.time_relative` consecutivi.
5. Valuta la regolarità: media, minimo, massimo e scarto degli intervalli. Scarto diviso media sotto 0,1 circa con decine di connessioni = ritmo da macchina. Con jitter (variazione casuale voluta) lo scarto sale: fino a 0,3 circa resta sospetto se gli intervalli stanno tutti in una fascia stretta (per esempio 60 s ± 20 %). Sono valori indicativi presi dalla pratica, non soglie ufficiali.
6. Misura le dimensioni: `wire_filter` su `ip.addr == <A> && ip.addr == <B>`, poi `wire_conversations {layer: "tcp", only_displayed: true, sort: "start"}`. Byte quasi uguali a ogni connessione, pochi pacchetti, durata breve: è un controllo «c'è qualcosa per me?». Una connessione molto più grande delle altre è un comando o un trasferimento.
7. Cerca anche la forma opposta, una sola connessione lunghissima: `wire_conversations {layer: "tcp", sort: "bytes"}` e guarda la colonna durata. Per una sessione che copre quasi tutta la cattura: `wire_fields {fields: ["frame.time_relative","tcp.len"], filter: "tcp.stream == <N> && tcp.len > 0 && ip.src == <A>"}` e verifica se i dati partono a ritmo fisso.
8. `wire_io {interval_s: 60, only_displayed: true}` con il filtro della coppia applicato: un beacon appare come gradini uguali, anche di notte e senza attività dell'utente.
9. Raccogli il contesto: `wire_fields {fields: ["tls.handshake.ja3","tls.handshake.extensions_server_name","http.user_agent","http.request.uri"], filter: "ip.dst == <B> && (tls.handshake.type == 1 || http.request)", group: true}`. Stessa impronta TLS, stesso percorso, stesso user agent a ogni giro rafforzano il sospetto.
10. `wire_mark` su tre o quattro inizi di connessione consecutivi con l'intervallo nel commento. Riporta: host interno, destinazione (IP, nome, porta), intervallo medio e variazione, dimensione tipica, numero di ripetizioni, prima e ultima.

## Filtri e campi
- `tcp.flags.syn == 1 && tcp.flags.ack == 0` — inizio di ogni connessione: è l'evento da contare e cronometrare.
- `frame.time_relative`, `frame.time_delta_displayed`, `frame.time_epoch` — tempi per calcolare gli intervalli.
- `tcp.stream`, `tcp.len`, `ip.len` — numero di flusso e dimensioni.
- `tls.handshake.extensions_server_name`, `tls.handshake.ja3`, `tls.handshake.ja4` — nome richiesto e impronta del client TLS.
- `http.host`, `http.request.uri`, `http.user_agent` — per i beacon HTTP in chiaro.
- `dns.qry.name`, `dns.flags.response == 0` — domande DNS ripetute (beacon su DNS).
- `tcp.analysis.keep_alive`, `tcp.analysis.keep_alive_ack` — keep-alive TCP: sono innocui e vanno esclusi dal conto.
- `ntp` — traffico NTP, regolare per natura.

## Come leggere i risultati
- Tre segnali insieme pesano più di uno: intervallo regolare, dimensioni costanti, destinazione rara. Uno solo non basta.
- Il jitter sposta gli intervalli ma di solito non le dimensioni: se i tempi sono sparsi e i byte quasi identici, resta un candidato.
- Un beacon lento (ogni ora) dà pochi campioni: servono catture lunghe per dirlo.
- Segnali di contorno: indirizzo IP senza nome, porta insolita, certificato autofirmato, attività anche a utente assente, un solo host della rete che parla con quella destinazione.
- La regolarità dice «programma», non «malware». La conclusione viene dalla destinazione e dal contesto.

## Falsi positivi e limiti
- Regolari per natura: NTP, controlli di aggiornamento, antivirus ed EDR, telemetria, sincronizzazione cloud, posta (IMAP IDLE, ActiveSync), notifiche push, heartbeat di monitoraggio, DHCP, controlli di connettività, schede web che si ricaricano.
- CDN e grandi servizi cloud ospitano sia traffico lecito sia C2: l'indirizzo da solo non decide.
- Con TLS non si vede il contenuto. Dietro un proxy tutte le connessioni vanno al proxy: guarda `http.host` o il nome nel CONNECT invece dell'indirizzo.
- Connessioni perse o cattura interrotta creano buchi che falsano minimo e massimo: guarda il valore più frequente.
- Gli strumenti qui non calcolano statistiche da soli: media e scarto li ricavi dai valori estratti; per molti candidati chiedi alla persona un'analisi con strumenti dedicati sui log di flusso.

## Fonti
- https://activecm.github.io/threat-hunting-labs/beacons — procedura con i delta di tempo e le dimensioni per coppia di indirizzi; lettura di dispersione e asimmetria.
- https://www.elastic.co/security-labs/identifying-beaconing-malware-using-elastic — caratteristiche (periodicità, costanza dei byte, jitter) e avvertenza che molti programmi leciti fanno beaconing.
- https://www.varonis.com/blog/jitter-trap — effetto del jitter: intervalli sparsi in una fascia (60 s con 20 % danno circa 48–72 s) e dimensioni rese variabili.
- https://attack.mitre.org/techniques/T1071/ — tecnica e indicazioni di rilevamento (intervalli regolari, traffico sbilanciato, porte irregolari).
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — come Wireshark riconosce i keep-alive TCP.
