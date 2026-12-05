---
name: tempi-e-delta
description: "Misura i tempi dentro una cattura, cioè intervalli tra pacchetti, pause dentro un flusso e tempo dall'inizio della connessione, e trova le pause lunghe. Usala quando la persona chiede «dove si perde tempo», «quanto passa tra questi due pacchetti», «c'è una pausa», «a che ora è successo»."
---

## Quando usarla
Lentezze, blocchi momentanei, timeout, oppure quando serve mettere in fila gli eventi con tempi precisi.
Non serve per decidere di chi è la colpa di un ritardo: per quello prosegui con `rete-o-applicazione`.

## Procedura
1. `wire_status`: tempo del primo e dell'ultimo pacchetto. Se la persona parla di un'ora precisa, chiedi il fuso: i tempi assoluti del file vengono dall'orologio della macchina che ha catturato.
2. Scegli il riferimento giusto. Per una pausa dentro una connessione usa sempre `tcp.time_delta` (tempo dal pacchetto precedente dello stesso flusso), non `frame.time_delta` (tempo dal pacchetto precedente di tutta la cattura, che in mezzo ad altro traffico è sempre piccolo).
3. Classifica i flussi con pause: `wire_fields {fields: ["tcp.stream"], filter: "tcp.time_delta > 1", group: true}`. Abbassa la soglia a 0.2 se cerchi rallentamenti e non blocchi.
4. Elenca le pause: `wire_fields {fields: ["tcp.stream", "tcp.time_delta", "tcp.time_relative", "ip.src", "tcp.len", "tcp.flags.str"], filter: "tcp.time_delta > 1", limit: 100}`. La pausa sta prima del pacchetto elencato: chi lo invia (`ip.src`) è chi ha fatto aspettare.
5. Per ogni pausa importante guarda il contesto: `wire_packets {filter: "tcp.stream == N"}` e trova la riga. Che cosa c'era subito prima? Una richiesta, la fine di una risposta, un ACK?
6. Togli le pause innocue: `wire_fields` con filtro `tcp.time_delta > 1 && tcp.len > 0 && !tcp.analysis.keep_alive` lascia solo pause seguite da dati veri.
7. Tempo trascorso dall'apertura: `tcp.time_relative` nel pacchetto che interessa. Tempo tra due pacchetti qualunque: differenza dei loro `frame.time_relative`, letti con `wire_fields {fields: ["frame.time_relative"], filter: "frame.number in {120, 180}"}`.
8. Per UDP usa `udp.time_delta` e `udp.time_relative` allo stesso modo. Per protocolli a domanda e risposta usa il campo già pronto nella risposta (`dns.time`, `http.time`, `smb2.time`).
9. Quando è successo nel complesso: `wire_io {interval_s: 1}` mostra i secondi vuoti di tutta la cattura; con `wire_filter {filter: "tcp.stream == N"}` e `wire_io {interval_s: 1, only_displayed: true}` quelli di un flusso.
10. `wire_mark` sul pacchetto dopo ogni pausa, con un commento del tipo «3,2 s di attesa prima di questa risposta».

## Filtri e campi
- `frame.time_relative` — secondi dal primo pacchetto della cattura.
- `frame.time_delta` — secondi dal pacchetto catturato subito prima, qualunque sia.
- `frame.time_delta_displayed` — secondi dal pacchetto mostrato subito prima: cambia con il filtro attivo.
- `tcp.time_delta` — secondi dal pacchetto precedente dello stesso flusso TCP. `tcp.time_delta > 1` trova le pause.
- `tcp.time_relative` — secondi dal primo pacchetto del flusso. `tcp.time_relative < 1` isola l'avvio di ogni connessione.
- `udp.time_delta`, `udp.time_relative` — lo stesso per UDP.
- `frame.time`, `frame.time_utc`, `frame.time_epoch` — ora assoluta locale, UTC e in secondi dal 1970.
- `frame.time >= "2026-01-01 10:00:00"` — da un'ora precisa in poi (ora locale di chi analizza).
- `tcp.analysis.keep_alive`, `tcp.analysis.keep_alive_ack` — pacchetti di mantenimento, da escludere.
- `tcp.analysis.ack_rtt` — tempo tra un segmento e il suo ACK.
- `tcp.len > 0 && tcp.time_delta > 0.2` — dati arrivati dopo un'attesa.

## Come leggere i risultati
- Pausa prima di una richiesta del client: tempo dell'utente o del programma client. Di solito è innocua.
- Pausa tra una richiesta e il primo pacchetto di risposta: tempo del server (più un giro di rete).
- Pausa in mezzo a una risposta, seguita da una ritrasmissione: perdita di pacchetti e attesa del timer. I timer di ritrasmissione partono in genere da circa 1 secondo e raddoppiano (1, 2, 4…).
- Pausa prima di un ACK senza dati, sotto il mezzo secondo: ACK ritardato, comportamento normale.
- Pause tutte uguali (30, 60, 120 secondi) seguite da un pacchetto piccolo: mantenimento della connessione o timer dell'applicazione.
- Pausa lunga seguita da FIN o RST: chiusura per inattività decisa da un capo o da un firewall in mezzo.
- Pausa in tutti i flussi nello stesso istante (riga vuota in `wire_io`): problema comune, come la rete o il punto di cattura, non una singola applicazione.

## Falsi positivi e limiti
- `tcp.time_delta` conta ogni pacchetto del flusso, nei due versi. Una pausa «del server» può finire su un ACK del client: guarda sempre chi invia.
- Se `tcp.time_delta` non compare, è spenta la preferenza. Chiedi alla persona: Modifica › Preferenze › Protocolli › TCP › «Calculate conversation timestamps». È attiva per impostazione predefinita nelle serie 4.6 e 5.0.
- Il riferimento di tempo (Modifica › Imposta riferimento di tempo) lo imposta solo la persona nella finestra e cambia `frame.time_relative` da quel pacchetto in poi. Se i tuoi conti non tornano, chiedi se ce n'è uno attivo.
- La precisione è quella di chi ha catturato: schede USB, macchine virtuali e specchi di porta sotto carico falsano i tempi sotto il millisecondo. File uniti da più punti di cattura possono avere orologi non allineati.
- I tempi valgono nel punto di cattura. Lo stesso scambio visto dal client e dal server dà attese diverse per un giro di rete.
- Una pausa dentro una connessione tenuta aperta per riuso (HTTP persistente, pool di database) è inattività, non lentezza.

## Fonti
- https://www.wireshark.org/docs/wsug_html_chunked/ChWorkTimeFormatsSection.html — formati di tempo e riferimento di tempo.
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTimestamps.html — da dove vengono i tempi e quanto sono precisi.
- https://osqa-ask.wireshark.org/questions/44128/delta-time-conversation-field-is-blank/ — `tcp.time_delta`, `tcp.time_relative` e la preferenza che li abilita.
- https://osqa-ask.wireshark.org/questions/59682/find-delayed-fin-packets-in-a-large-capture/ — filtrare sul delta dentro il flusso invece che sul delta mostrato.
- https://www.rfc-editor.org/rfc/rfc5681.txt — ACK ritardato, mai oltre 500 ms.
- https://www.rfc-editor.org/rfc/rfc6298.txt — timer di ritrasmissione: 1 secondo iniziale, raddoppio.
