---
name: voip-sip-rtp
description: "Analizza una chiamata VoIP nella cattura (segnalazione SIP, SDP e audio RTP). Usala quando la persona dice «la chiamata non parte», «cade dopo pochi secondi», «sento solo io / mi sentono ma non sento», «audio a scatti», «errore SIP 4xx/5xx», «il telefono non si registra»."
---

## Quando usarla
Quando nella cattura ci sono SIP o RTP e la domanda riguarda una chiamata: non si stabilisce, cade, ha audio in una sola direzione o audio di cattiva qualità.
Non serve per altri sistemi di telefonia (H.323, Skinny, WebRTC nel browser) né per ascoltare l'audio: l'agente non può riprodurlo.

## Procedura
1. `wire_protocol_hierarchy`: controlla che ci siano `sip`, `sdp`, `rtp`, `rtcp`. Se c'è SIP ma niente RTP, o molto UDP «data», vai al passo 9.
2. `wire_stats {kind: "sip"}`: conta richieste e risposte per metodo e per codice. Annota i codici 4xx, 5xx, 6xx e quante ritrasmissioni ci sono.
3. `wire_fields {fields: ["sip.Call-ID", "sip.from.user", "sip.to.user"], filter: "sip.Method == \"INVITE\"", group: true}`: elenca le chiamate. Scegli quella da studiare e filtra con `sip.Call-ID == "…"`.
4. `wire_packets {filter: "sip.Call-ID == \"…\""}`: leggi il dialogo in ordine. Una chiamata sana è INVITE → 100 Trying → 180 o 183 → 200 OK → ACK → (audio) → BYE → 200 OK. Guarda dove si ferma.
5. Se c'è un errore: `wire_fields {fields: ["sip.Status-Code", "sip.CSeq.method", "sip.Reason", "sip.Warning"], filter: "sip.Status-Code >= 400", group: true}`. Poi `wire_packet` sulla risposta per leggere chi l'ha mandata.
6. Ritrasmissioni: `wire_packets {filter: "sip.resend == 1"}`. Su UDP una richiesta senza risposta viene ripetuta dopo 0,5 s, poi 1 s, 2 s, 4 s. Un INVITE ripetuto senza nemmeno un 100 vuol dire che l'altra parte non riceve o non risponde.
7. SDP: `wire_fields {fields: ["sip.Method", "sip.Status-Code", "ip.src", "sdp.connection_info.address", "sdp.media.port", "sdp.media.format", "sdp.media_attr"], filter: "sdp && sip.Call-ID == \"…\""}`. Per ogni lato annota indirizzo, porta, codec e direzione (`sendrecv`, `sendonly`, `recvonly`, `inactive`). Confronta `sdp.connection_info.address` con `ip.src` dello stesso pacchetto.
8. `wire_stats {kind: "rtp"}`: un flusso per direzione. Per ognuno leggi pacchetti, persi (%), jitter massimo e medio. Controlla che indirizzi e porte siano quelli dell'SDP. Con `wire_conversations {layer: "udp"}` verifica pacchetti e durata nei due versi.
9. RTP non riconosciuto: se manca la segnalazione, Wireshark mostra solo UDP. Chiedi alla persona: clic destro su un pacchetto › «Decodifica come…» › RTP per quella porta; oppure Analizza › Protocolli abilitati › attiva `rtp_udp`. Poi ripeti il passo 8.
10. Per i dettagli per pacchetto chiedi alla persona di aprire Telefonia › Chiamate VoIP (elenco e diagramma della chiamata) o Telefonia › RTP › Flussi RTP › Analizza. Segna le prove con `wire_mark` (errore SIP, SDP con indirizzo privato, primo pacchetto RTP di ogni verso).

## Filtri e campi
- `sip.Method == "INVITE"`, `sip.Method == "REGISTER"`, `sip.Method == "BYE" || sip.Method == "CANCEL"` — richieste per tipo.
- `sip.Status-Code >= 400` — tutte le risposte di errore. `sip.Status-Code == 401 || sip.Status-Code == 407` — richiesta di credenziali.
- `sip.Status-Code == 200 && sip.CSeq.method == "INVITE"` — risposta alla chiamata.
- `sip.Call-ID`, `sip.from.user`, `sip.to.user`, `sip.Contact`, `sip.Via`, `sip.User-Agent` — chi chiama chi, e per dove passa.
- `sip.resend == 1` — messaggi ripetuti. `sip.response-time`, `sip.release-time` — tempi in ms calcolati da Wireshark.
- `sip.Reason`, `sip.Warning` — motivo in chiaro, quando il server lo dà.
- `sdp.connection_info.address`, `sdp.media.port`, `sdp.media.media == "audio"`, `sdp.media.format`, `sdp.mime.type` — dove e con che codec andrà l'audio.
- `sdp.media_attr contains "sendonly"`, `sdp.media_attr contains "inactive"` — attesa o audio spento. `sdp.media.port == 0` — flusso rifiutato.
- `rtp.ssrc`, `rtp.seq`, `rtp.p_type`, `rtp.marker == 1`, `rtp.setup-frame` — flusso, sequenza, codec, pacchetto SIP che l'ha annunciato.
- `rtcp.ssrc.fraction > 0`, `rtcp.ssrc.jitter`, `rtcp.ssrc.cum_nr` — perdita e jitter riferiti dal ricevente. `rtpevent` — toni DTMF.
- `stun`, `icmp.type == 3 && icmp.code == 3` — tentativi di attraversare il NAT; porta di destinazione chiusa.

## Come leggere i risultati
- Codici: 401/407 seguiti da una nuova richiesta sono normali (autenticazione). 403 = rifiutato; 404 = numero o utente inesistente; 408 = nessuna risposta in tempo; 480 = non raggiungibile ora; 486 = occupato; 487 = chiamata annullata dal chiamante (segue un CANCEL); 488 = nessun codec in comune (confronta gli SDP); 503 = servizio non disponibile.
- Audio in una sola direzione: di solito l'SDP di un lato annuncia un indirizzo privato (10.x, 172.16–31.x, 192.168.x) diverso dall'`ip.src` pubblico. L'altro lato manda l'audio a un indirizzo irraggiungibile. Altre cause: firewall che blocca le porte RTP, SDP modificato da un router (SIP ALG), direzione `sendonly`/`inactive`.
- Se manca l'audio di chi chiama, guarda l'SDP nell'INVITE; se manca quello di chi risponde, l'SDP nel 200 OK.
- Chiamata che cade dopo circa 30 s: spesso l'ACK non arriva e il 200 OK viene ripetuto finché scade il tempo.
- Qualità: perdita sopra l'1 % si sente; jitter sopra 30 ms è un problema; il ritardo in un verso dovrebbe stare sotto 150 ms. Salti di `rtp.seq` = pacchetti persi o fuori ordine.

## Falsi positivi e limiti
- Un solo flusso RTP può essere normale: chiamata in attesa, annuncio registrato, soppressione del silenzio.
- La perdita misurata vale per il punto di cattura. Se catturi vicino a chi trasmette vedi poca perdita anche se a destinazione è alta: usa i rapporti RTCP del ricevente.
- Con tipi di payload dinamici (96–127) il jitter è calcolabile solo se l'SDP dichiara il codec.
- SIP su TLS (porta 5061) e SRTP non sono leggibili: di SRTP restano contatori e sequenze, non l'audio.
- `c=0.0.0.0` è il vecchio modo di mettere in attesa, non un errore.
- Password e intestazioni di autenticazione arrivano oscurate: riporta solo che ci sono.

## Fonti
- https://www.rfc-editor.org/rfc/rfc3261 — dialogo INVITE/ACK/BYE, codici di risposta, tempi di ritrasmissione
- https://www.rfc-editor.org/rfc/rfc3264 — offerta/risposta SDP, direzioni, porta 0, 0.0.0.0
- https://www.wireshark.org/docs/wsug_html_chunked/ChTelRTP.html — finestre Flussi RTP e Analisi del flusso
- https://wiki.wireshark.org/RTP_statistics — come Wireshark calcola jitter e delta; «Decodifica come» RTP
- https://ask.wireshark.org/questions/50795/wireshark-2-missing-option-to-try-to-decode-rtp-outside-of-conversation — euristica `rtp_udp` in Protocolli abilitati
- https://blog.opensips.org/2023/07/06/troubleshooting-one-way-audio-calls/ — ordine dei controlli per l'audio in una sola direzione
- https://cisco.com/en/US/docs/ios/solutions_docs/qos_solutions/QoSVoIP/QoSVoIP.html — soglie di perdita e ritardo (ITU G.114)
