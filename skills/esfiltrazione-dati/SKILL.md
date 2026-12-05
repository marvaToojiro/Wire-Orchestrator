---
name: esfiltrazione-dati
description: "Cerca uscite anomale di dati: flussi con molto più traffico in uscita che in entrata, caricamenti verso cloud o destinazioni rare, dati nascosti in DNS, ICMP o POST HTTP, orari insoliti; e le distingue da backup e sincronizzazioni. Usala quando chiedono «sono usciti dei dati?», «chi ha caricato tutti questi byte?», «c'è un tunnel DNS?»."
---

## Quando usarla
Dopo un incidente o un sospetto di fuga di dati, o quando un host interno invia volumi insoliti verso l'esterno. Serve sapere quali indirizzi sono interni. Non dice che cosa è uscito se il canale è cifrato: dice quanto, quando, da chi e verso dove. Voci MITRE ATT&CK: T1041 (uscita sul canale di C2), T1048 e sotto-tecniche (protocollo alternativo), T1567 (servizi web e cloud), T1071.004 (DNS), T1030 (limiti di dimensione), T1029 (trasferimento programmato).

## Procedura
1. `wire_status` e `wire_io {interval_s: 60}`: durata e picchi di byte. Annota l'ora dei picchi: notte e fine settimana pesano di più.
2. `wire_conversations {layer: "ip", sort: "bytes", limit: 30}`: per ogni coppia interno → esterno confronta i byte nei due versi. Un client normale riceve più di quanto invia. Segnala le coppie in cui l'interno invia molto più di quanto riceve (regola pratica: rapporto oltre 5–10 a 1 con almeno qualche megabyte; non è una soglia ufficiale).
3. Per ogni coppia sospetta `wire_filter` su `ip.addr == <A> && ip.addr == <B>`, poi `wire_conversations {layer: "tcp", only_displayed: true}` e `wire_io {interval_s: 10, only_displayed: true}`: una sola sessione grande, molte sessioni di taglia uguale (dati spezzati) o un flusso lento e costante.
4. Dai un nome alla destinazione: `wire_names` e `wire_fields {fields: ["ip.dst","tls.handshake.extensions_server_name"], filter: "ip.src == <A> && tls.handshake.type == 1", group: true}`. Distingui servizi previsti (backup, archiviazione aziendale) da servizi cloud personali, siti di condivisione o «incolla», indirizzi senza nome.
5. HTTP in chiaro: `wire_fields {fields: ["ip.src","http.host","http.request.uri","http.content_length","http.user_agent"], filter: "http.request.method in {\"POST\", \"PUT\"}"}`. Corpi grandi o molti POST di taglia uguale verso lo stesso indirizzo. Guarda intestazioni e inizio del corpo con `wire_follow_stream {protocol: "tcp", packet: <n>, max_bytes: 2000}`.
6. DNS: `wire_stats {kind: "dns"}`, poi `wire_fields {fields: ["ip.src","dns.qry.name","dns.qry.type"], filter: "dns.flags.response == 0 && (dns.qry.name.len > 50 || dns.count.labels > 6)", limit: 300}`. Segni di tunnel: nomi lunghi con etichette dall'aspetto casuale, centinaia di sottodomini diversi sotto lo stesso dominio, molti TXT, NULL o CNAME, volume alto da un solo host.
7. ICMP: `wire_stats {kind: "icmp"}` e `wire_fields {fields: ["ip.src","ip.dst","data.len"], filter: "icmp.type == 8", group: true}`. Un ping normale ha un carico piccolo e sempre uguale (32–64 byte), e la risposta lo ricopia. Carichi grandi, di taglie variabili, diversi a ogni pacchetto, o risposte diverse dalle richieste indicano un canale.
8. Altri canali in chiaro: `ftp.request.command in {"STOR", "APPE"}` (caricamenti FTP), `smtp.req.command == "DATA"` da host che non sono server di posta, `ssh` o `tcp.port == 22` verso l'esterno con molti byte in uscita, `quic` o `udp.port == 443` per i caricamenti su QUIC.
9. Cerca la raccolta che precede l'uscita: molte letture SMB dallo stesso host verso file server interni poco prima (`wire_stats {kind: "smb2"}`, `smb2.cmd == 8`), poi un grande flusso in uscita.
10. `wire_mark` su inizio e fine del trasferimento e su esempi delle richieste anomale. Riporta: host interno, destinazione (IP, nome, porta, protocollo), byte in uscita e in entrata, inizio, durata, forma (unica, a pezzi, lenta), che cosa non si può sapere.

## Filtri e campi
- `ip.src in {10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16} && !(ip.dst in {10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 224.0.0.0/4, 169.254.0.0/16})` — traffico da interno a esterno (adatta gli intervalli alla rete).
- `tcp.len > 0 && ip.src == <A>` — solo i pacchetti con dati inviati dall'host.
- `http.request.method == "POST"`, `http.content_length`, `http.content_type`, `mime_multipart` — caricamenti HTTP.
- `dns.qry.name.len`, `dns.count.labels`, `dns.qry.type` (16 = TXT, 10 = NULL), `dns.resp.len`, `dns.txt` — forma delle domande e delle risposte DNS.
- `dns && udp.length > 300`, `tcp.port == 53` — messaggi DNS grandi o su TCP.
- `icmp.type == 8 && data.len > 64` — ping con carico più grande del normale.
- `tls.handshake.extensions_server_name`, `tls.record.content_type == 23` — destinazione TLS e record di dati.
- `ftp-data`, `ftp.request.command == "STOR"`, `smtp.data.fragment`, `smb2.cmd == 9`, `smb2.write_length` — trasferimenti su FTP, posta, SMB.
- `frame.time`, `frame.len` — ora e dimensione di ogni pacchetto.

## Come leggere i risultati
- Limiti DNS: 63 caratteri per etichetta, 255 in tutto. Nomi vicini a questi limiti, con caratteri da Base32 o Base64 o esadecimali, sono dati codificati. Conta quanti sottodomini diversi ha un dominio: più del volume, è il rapporto tra nomi unici e richieste a tradire un tunnel. Indicazione pratica da una delle fonti: sottodominio oltre 180 caratteri, o due etichette oltre 52, è molto sospetto.
- Un canale DNS o ICMP porta pochi byte per pacchetto: per file grandi servono migliaia di pacchetti, quindi il volume è il segnale.
- Molti flussi di taglia identica verso la stessa destinazione suggeriscono dati divisi in blocchi; un flusso lento e costante suggerisce un limite di banda voluto.
- Pesa di più: destinazione mai vista prima, un solo host che la usa, orario senza utenti, host che di norma non carica (server, stampante), raccolta interna subito prima.
- Con TLS si può affermare volume, tempi e destinazione, non il contenuto. Dillo in modo esplicito.

## Falsi positivi e limiti
- Backup e sincronizzazione cloud, caricamento di foto e video, videochiamate e condivisione schermo, invio di allegati, repliche tra sedi, telemetria e invio di registri: tutti inviano più di quanto ricevono.
- Nomi DNS lunghi leciti: CDN, antivirus e servizi di reputazione, verifica della posta (DKIM, SPF), ricerca di servizi. Guarda il dominio di base.
- Ping grandi leciti: prove di MTU, strumenti di diagnosi e di monitoraggio.
- Se la cattura è presa dopo un proxy o un NAT, sorgente o destinazione vere sono nascoste. Se è a campione o parziale, i byte sono sottostimati.
- Senza una base di confronto («quanto carica di solito questo host?») il giudizio resta un sospetto: chiedi i dati storici di flusso o del firewall.
- Per decifrare TLS serve il file delle chiavi di sessione, che solo la persona può fornire a Wireshark (**Preferenze → Protocolli → TLS**).

## Fonti
- https://attack.mitre.org/techniques/T1048/ — uscita su protocollo alternativo, sotto-tecniche, segnali (volume alto, fuori orario, protocolli insoliti).
- https://attack.mitre.org/techniques/T1041/ — uscita sul canale di comando e controllo.
- https://isc.sans.edu/diary/22326 — DNS come canale: limiti di lunghezza, record TXT, falsi positivi delle CDN.
- https://www.elastic.co/blog/plight-end-tunnel — rapporto tra sottodomini unici e richieste, lunghezze sospette, tipi di record insoliti.
- https://www.extrahop.com/blog/detect-and-stop-icmp-tunneling — tunnel ICMP: carichi insoliti e diversi a ogni richiesta, casi leciti simili.
- https://datatracker.ietf.org/doc/html/rfc1035 — limiti di 63 e 255 ottetti dei nomi DNS.
- https://unit42.paloaltonetworks.com/using-wireshark-display-filter-expressions/ — filtri per FTP e SMTP usati per portare fuori dati.
