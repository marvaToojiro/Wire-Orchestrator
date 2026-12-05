---
name: finestra-zero
description: "Analizza il controllo di flusso TCP, cioè zero window, window full, window update e finestra che si riduce, per capire se è il ricevente a frenare il trasferimento. Usala quando la persona vede «TCP ZeroWindow» o «Window Full», o chiede «perché il trasferimento si ferma», «il server non riesce a stare dietro», «chi sta frenando»."
---

## Quando usarla
Trasferimenti che si bloccano e ripartono, copie lente senza perdite evidenti, avvisi esperti sulla finestra.
Non serve se il problema è l'apertura della connessione (`handshake-tcp`) o se ci sono solo ritrasmissioni (`ritrasmissioni-tcp`).

## Procedura
1. `wire_expert_info {min_severity: "note"}`: conta «Zero window», «Window full», «Zero window probe», «Window update».
2. Chi frena: `wire_fields {fields: ["tcp.stream", "ip.src", "tcp.srcport"], filter: "tcp.analysis.zero_window", group: true}`. Chi invia la finestra zero è il ricevente che non riesce a smaltire i dati.
3. Chi viene frenato: `wire_fields {fields: ["tcp.stream", "ip.src"], filter: "tcp.analysis.window_full", group: true}`. È il mittente che ha riempito la finestra dell'altro.
4. La scala è nota? `wire_fields {fields: ["tcp.stream", "ip.src", "tcp.window_size_scalefactor"], filter: "tcp.stream == N", group: true}`. Valore `-1`: la stretta di mano non è nella cattura e le finestre calcolate non sono affidabili. Valore `-2`: scala non usata, finestra al massimo 65535 byte.
5. Ricostruisci un episodio: `wire_fields {fields: ["frame.time_relative", "ip.src", "tcp.window_size", "tcp.len", "tcp.analysis.bytes_in_flight"], filter: "tcp.stream == N && (tcp.analysis.zero_window || tcp.analysis.window_update || tcp.analysis.zero_window_probe || tcp.analysis.window_full)"}`.
6. Misura la durata: tempo tra la finestra zero e il primo `tcp.analysis.window_update` dello stesso mittente. Somma gli episodi e confronta con la durata del trasferimento (`tcp.time_relative` dell'ultimo pacchetto).
7. Andamento della finestra del ricevente: `wire_fields {fields: ["frame.time_relative", "tcp.window_size"], filter: "tcp.stream == N && ip.src == 10.0.0.2", limit: 300}` con l'indirizzo del ricevente. Scende a gradini fino a zero e risale: l'applicazione legge a scatti.
8. Escludi la rete: `wire_packets {filter: "tcp.stream == N && tcp.analysis.retransmission", limit: 5}`. Poche o nessuna ritrasmissione insieme a finestre zero: il limite è il ricevente.
9. `wire_mark` su finestra zero, sonde e aggiornamento di un episodio, con la durata nel commento.

## Filtri e campi
- `tcp.analysis.zero_window` — il ricevente dichiara di non avere più spazio.
- `tcp.analysis.window_full` — il mittente ha inviato quanto la finestra dell'altro consentiva (lo calcola Wireshark).
- `tcp.analysis.zero_window_probe`, `tcp.analysis.zero_window_probe_ack` — il mittente sonda con 1 byte, il ricevente risponde che è ancora a zero.
- `tcp.analysis.window_update` — il ricevente annuncia spazio nuovo.
- `tcp.window_size` — finestra calcolata con la scala. `tcp.window_size_value` — numero grezzo nell'intestazione.
- `tcp.window_size_scalefactor` — moltiplicatore; `-1` sconosciuto, `-2` scala assente.
- `tcp.analysis.bytes_in_flight` — byte inviati e non ancora confermati.
- `tcp.options.wscale.shift` — scala dichiarata nel SYN.
- `tcp.window_size == 0 && tcp.flags.reset == 0` — finestre zero vere, senza i reset.
- `tcp.window_size_value < 1000 && tcp.flags.syn == 0` — finestre molto piccole, da leggere insieme alla scala.
- `tcp.analysis.window_full || tcp.analysis.zero_window` — tutti i momenti di blocco.

## Come leggere i risultati
- Finestra zero: il programma sul ricevente non legge abbastanza in fretta (processore occupato, disco lento, applicazione ferma) e la memoria di ricezione è piena. Non è un problema di rete.
- Conta la durata, non il numero. Finestre zero di pochi millisecondi sono fisiologiche in un trasferimento veloce; episodi di secondi, o una quota importante del tempo totale, spiegano la lentezza.
- Durante il blocco il mittente manda sonde a intervalli che raddoppiano. Se dopo l'aggiornamento riparte subito, il mittente si comporta bene.
- Window Full senza finestra zero: il mittente tocca il limite ma il ricevente conferma e libera in tempo. Se capita spesso, la finestra è piccola per quel percorso: controlla che la scala sia attiva in entrambi i versi. Senza scala il tetto è 65535 byte per giro di rete, cioè circa 5 Mbit/s con 100 ms di latenza.
- Ricevente lento: finestra che cala fino a zero, nessuna ritrasmissione, `tcp.analysis.bytes_in_flight` vicino alla finestra.
- Rete lenta: finestra ampia e stabile, `tcp.analysis.bytes_in_flight` ben sotto la finestra, ritrasmissioni e ACK duplicati.
- Mittente lento: finestra ampia, niente perdite, pause prima dei dati del mittente. È l'applicazione che non produce.
- Finestra che si riduce senza che arrivino dati: il ricevente toglie spazio già promesso. È un comportamento sconsigliato e rivela memoria sotto pressione.

## Falsi positivi e limiti
- Cattura partita a metà (`tcp.window_size_scalefactor` a `-1`): Wireshark legge il numero grezzo come finestra intera, vede finestre minuscole e segnala Window Full che non esistono. Non concludere nulla senza il SYN.
- Finestra zero dentro un RST o un FIN è normale chiusura: Wireshark non la segnala e il filtro sul valore va scritto escludendo i reset.
- Un aggiornamento di finestra da solo non è un problema: è la buona notizia.
- Alcuni programmi limitano apposta la velocità tenendo piccola la memoria di ricezione (streaming, copie con limite di banda).
- Bilanciatori e proxy terminano le connessioni: la finestra zero che vedi può essere dell'apparato intermedio, non del server finale.
- La cattura dice che il ricevente non legge, non perché. La causa va cercata sulla macchina (carico, disco, programma).

## Fonti
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — condizioni esatte di Zero Window, Window Full, Window Update e sonde.
- https://wiki.wireshark.org/TCP_Analyze_Sequence_Numbers — lettura pratica: finestra zero come applicazione che non legge, Window Full senza zero.
- https://www.rfc-editor.org/rfc/rfc7323.txt — scala della finestra, limite di 64 KiB senza scala, catture senza SYN.
- https://www.rfc-editor.org/rfc/rfc9293.txt — gestione della finestra, sonde a finestra zero, riduzione della finestra sconsigliata.
- https://sharkfestus.wireshark.org/sharkfest.08/T2-6_Chappell_DuBois_Trace%20file%20analysis%20-%20TCP%20window.pdf — conta quanto dura la finestra zero prima dell'aggiornamento.
- https://access.redhat.com/node/6017811 — differenza tra Window Full e Zero Window.
- https://osqa-ask.wireshark.org/questions/34338/gap-between-last-ack-and-zero-window-full-message/ — Window Full come byte in volo pari alla finestra annunciata.
