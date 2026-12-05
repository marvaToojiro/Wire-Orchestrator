---
name: ntp-e-orologi
description: "Controlla NTP e i problemi di orologio visibili dalla rete. Usala quando la persona dice «l'ora del computer è sbagliata», «NTP non sincronizza», «errore Kerberos clock skew», «certificato non ancora valido o scaduto ma è giusto», «il server dell'ora non risponde»."
---

## Quando usarla
Quando si sospetta un orologio sbagliato: NTP che non risponde o risponde male, accessi Kerberos rifiutati per l'ora, errori di validità dei certificati.
Non serve per PTP di precisione né per misurare scarti sotto il millisecondo: una cattura non è abbastanza precisa.

## Procedura
1. `wire_packets {filter: "ntp", limit: 50}`: c'è traffico NTP (UDP 123)? Se non c'è, il client non sta nemmeno chiedendo: guarda se risolve il nome del server (`wire_names`).
2. `wire_fields {fields: ["ip.src", "ip.dst", "ntp.flags.mode", "ntp.flags.vn", "ntp.stratum"], filter: "ntp", group: true}`: chi chiede (modo 3) e chi risponde (modo 4), con che strato. Windows usa spesso i modi 1 e 2 al posto di 3 e 4.
3. Richieste senza risposta: `wire_packets {filter: "ntp.flags.mode == 3 && !ntp.response_in"}`. Tante = server irraggiungibile o UDP 123 bloccato. Cerca anche `icmp.type == 3` verso il client.
4. Qualità della risposta: `wire_fields {fields: ["ip.src", "ntp.stratum", "ntp.flags.li", "ntp.refid", "ntp.rootdelay", "ntp.rootdispersion", "ntp.delta_time"], filter: "ntp.flags.mode == 4"}`. Strato 1–15 e indicatore di salto diverso da 3 = server sincronizzato.
5. Kiss-of-death: `wire_packets {filter: "ntp.stratum == 0 && ntp.flags.mode == 4"}`. Apri con `wire_packet`: il Reference ID è un codice di 4 lettere (RATE, DENY, RSTR).
6. Scarto dell'orologio: su una risposta `wire_fields {fields: ["frame.time_utc", "ntp.org", "ntp.rec", "ntp.xmt"], filter: "ntp.flags.mode == 4", limit: 10}`. T1 = `ntp.org`, T2 = `ntp.rec`, T3 = `ntp.xmt`, T4 = ora del pacchetto di risposta. Scarto ≈ ((T2 − T1) + (T3 − T4)) / 2; ritardo ≈ (T4 − T1) − (T3 − T2). Vale solo se la cattura è fatta sul client.
7. Kerberos: `wire_stats {kind: "kerberos"}` e `wire_packets {filter: "kerberos.error_code == 37"}`. Apri l'errore con `wire_packet`: `kerberos.stime` è l'ora del server; confrontala con `frame.time_utc` dello stesso pacchetto.
8. TLS: `wire_packets {filter: "tls.alert_message.desc == 45 || tls.alert_message.desc == 42 || tls.alert_message.desc == 46"}`. Poi sul pacchetto Certificate della stessa connessione (`tls.handshake.type == 11`) usa `wire_packet` e leggi notBefore e notAfter (`x509af.utcTime`). Confrontali con l'ora della cattura.
9. Altri indizi sull'ora dei server: `wire_fields {fields: ["ip.src", "http.date", "frame.time_utc"], filter: "http.date", limit: 20}`.
10. Segna con `wire_mark` la richiesta senza risposta, il kiss-of-death o l'errore Kerberos, con lo scarto calcolato nel commento.

## Filtri e campi
- `ntp`, `udp.port == 123` — tutto NTP.
- `ntp.flags.mode == 3` richiesta del client; `ntp.flags.mode == 4` risposta del server; `ntp.flags.mode == 1 || ntp.flags.mode == 2` modo simmetrico; `ntp.flags.mode == 6`, `ntp.flags.mode == 7` messaggi di controllo e privati (non servono per l'ora).
- `ntp.stratum` — distanza dalla sorgente di riferimento. `ntp.flags.li == 3` — orologio non sincronizzato.
- `ntp.refid` — riferimento del server (in byte). `ntp.refid == 52:41:54:45` = RATE; `ntp.refid == 44:45:4e:59` = DENY; `ntp.refid == 52:53:54:52` = RSTR.
- `ntp.org`, `ntp.rec`, `ntp.xmt`, `ntp.reftime` — i tempi dentro il pacchetto.
- `ntp.rootdelay`, `ntp.rootdispersion`, `ntp.ppoll`, `ntp.precision` — qualità dichiarata e intervallo di interrogazione.
- `ntp.response_in`, `ntp.request_in`, `ntp.delta_time` — abbinamento richiesta/risposta e tempo di risposta.
- `kerberos.error_code == 37` — scarto d'orologio troppo grande. `kerberos.error_code == 33` — biglietto non ancora valido. `kerberos.stime`, `kerberos.ctime` — ora del server e del client.
- `tls.alert_message.desc == 45` certificato scaduto; `tls.alert_message.desc == 42` certificato non valido; `tls.alert_message.desc == 46` certificato sconosciuto.
- `x509af.utcTime`, `x509af.notBefore`, `x509af.notAfter` — validità del certificato.
- `http.date`, `frame.time_utc` — ora dichiarata da un server web, ora della cattura.

## Come leggere i risultati
- Strato 1 = server con sorgente propria (GPS, orologio atomico); 2–15 = sincronizzato a catena; 16, oppure indicatore di salto 3, = il server stesso non è sincronizzato e i client lo scartano.
- Kiss-of-death: RATE = il client chiede troppo spesso e deve rallentare; DENY e RSTR = accesso rifiutato, il client deve smettere.
- Kerberos tollera 5 minuti di scarto (valore predefinito). Oltre, l'accesso fallisce con l'errore 37 anche se password e rete sono a posto.
- Uno scarto NTP sopra circa 128 ms porta il demone a correggere con un salto; sopra 1000 s molti demoni si rifiutano di correggere e si fermano.
- Certificato «non ancora valido»: l'orologio del client è indietro rispetto a notBefore. «Scaduto» con notAfter futuro: l'orologio del client è avanti.
- NTP risponde bene ma l'orologio resta sbagliato: guarda se il client interroga davvero (intervallo `ntp.ppoll`), o se lo scarto è così grande che il client lo rifiuta.

## Falsi positivi e limiti
- Nelle richieste dei client strato 0 e indicatore 3 sono normali: valuta questi campi solo nelle risposte.
- T4 e `frame.time_utc` sono l'ora del computer che cattura. Se quello è l'orologio sbagliato, tutti gli altri sembreranno sfasati dello stesso valore.
- Il calcolo dello scarto presume andata e ritorno ugualmente lenti; con percorsi asimmetrici l'errore è fino a metà del ritardo.
- Gli avvisi TLS si vedono solo fino a TLS 1.2; in TLS 1.3 avvisi e certificati sono cifrati. Si vede solo la connessione che si chiude presto.
- L'errore 25 di Kerberos (preautenticazione richiesta) è normale e non riguarda l'ora.
- Una sola richiesta senza risposta non prova nulla: UDP si perde. Servono più tentativi a vuoto.
- NTP autenticato o NTS: il contenuto base resta leggibile, le chiavi no.

## Fonti
- https://www.rfc-editor.org/rfc/rfc5905 — modi, strato, indicatore di salto, codici kiss, formule di scarto e ritardo
- https://wiki.wireshark.org/NTP — porta e filtro NTP in Wireshark
- https://www.ntp.org/documentation/4.2.8-series/clock/ — soglie di salto (128 ms) e di panico (1000 s)
- https://techcommunity.microsoft.com/blog/askds/kerberos-errors-in-network-captures/400066 — errori Kerberos innocui e KRB_AP_ERR_SKEW
- https://learn.microsoft.com/en-us/previous-versions/windows/it-pro/windows-server-2003/cc780011(v=ws.10) — tolleranza di 5 minuti e orologi non sincronizzati
- https://www.iana.org/assignments/tls-parameters/tls-parameters.xhtml — numeri degli avvisi TLS sui certificati
