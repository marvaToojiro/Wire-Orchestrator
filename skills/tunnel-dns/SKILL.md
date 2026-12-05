---
name: tunnel-dns
description: "Cerca in una cattura i segni di un tunnel o di un'esfiltrazione di dati via DNS, in ottica difensiva. Da usare quando qualcuno chiede «c'è un tunnel DNS?», «qualcuno sta portando fuori dati col DNS?», «perché questo host fa così tante query strane?»."
---

## Quando usarla
C'è molto traffico DNS da un solo host, nomi lunghissimi o illeggibili, tante query TXT, oppure un allarme di sicurezza che parla di DNS.
Non serve per i guasti di risoluzione (usa `guasti-dns`). Vale solo per reti proprie o su cui si è autorizzati ad analizzare.

## Procedura
1. `wire_stats {kind: "dns"}`: guarda i tipi di query. In una rete normale dominano A, AAAA, HTTPS e PTR. Quote alte di TXT, NULL, CNAME, MX o KEY chieste da client comuni sono il primo segnale.
2. `wire_fields {fields: ["ip.src"], filter: "dns.flags.response == 0 && !mdns", group: true}`: chi fa più query. Un host che ne fa molte più degli altri (ordine di grandezza: oltre 1000 l'ora, soprattutto verso un solo dominio) va esaminato per primo.
3. Nomi lunghi: `wire_fields {fields: ["dns.qry.name.len", "dns.qry.name", "ip.src"], filter: "dns.flags.response == 0 && dns.qry.name.len > 50", limit: 200}`. Il limite del protocollo è 63 caratteri per etichetta e 255 per nome: i tunnel ci si avvicinano per portare più dati.
4. Sottodomini unici: `wire_fields {fields: ["dns.qry.name"], filter: "dns.flags.response == 0 && ip.src == <host>", group: true, limit: 500}`. Raggruppa a occhio per dominio registrato (le ultime due o tre etichette). Decine o centinaia di nomi diversi, ognuno chiesto una volta sola, sotto lo stesso dominio: è il segno più solido.
5. Guarda la forma delle etichette: lettere e cifre mescolate senza parole riconoscibili, solo esadecimale, oppure alfabeto base32/base64. Più etichette lunghe di fila (`dns.count.labels > 5`) rafforzano il sospetto.
6. Tipi insoliti: `wire_fields {fields: ["dns.qry.type", "dns.qry.name", "ip.src"], filter: "dns.flags.response == 0 && dns.qry.type in {10, 16}", group: true}`. Poi le risposte grandi: `wire_fields {fields: ["dns.resp.type", "dns.resp.len", "dns.qry.name"], filter: "dns.flags.response == 1 && dns.resp.len > 100"}`. Dati in ingresso passano in TXT, NULL o CNAME voluminosi.
7. Ritmo: `wire_io {interval_s: 10, filter: "dns.qry.name contains \"<dominio>\""}`. Un flusso continuo o a intervalli regolari (per esempio una query ogni 30 secondi, giorno e notte) indica un programma, non una persona.
8. Server: `wire_fields {fields: ["ip.dst"], filter: "dns.flags.response == 0 && ip.src == <host>", group: true}`. Query mandate direttamente a un server esterno, saltando il resolver della rete, sono una violazione di regola da segnalare. Attenzione: quasi tutti i tunnel funzionano anche passando dal resolver interno.
9. Controprova: l'host ha altro traffico verso quel dominio? `wire_names` e `wire_conversations {layer: "ip"}`. Query DNS a raffica verso un dominio a cui non segue mai una connessione («query orfane») pesano a favore del tunnel.
10. `wire_packet {number}` su due o tre esempi per verificare a mano, poi `wire_mark` sulle prove (prima query al dominio, un esempio di nome lungo, una risposta voluminosa) e `wire_filter {filter: "dns.qry.name contains \"<dominio>\""}` per mostrarle.

## Filtri e campi
- `dns.qry.name.len > 50` — nome chiesto più lungo di 50 caratteri (campo calcolato da Wireshark).
- `dns.count.labels > 5` — nomi con molte etichette.
- `dns.qry.type in {10, 16}` — query NULL (10) e TXT (16); `dns.qry.type == 255` — ANY.
- `dns.resp.type == 5`, `dns.cname` — risposte CNAME e loro contenuto; `dns.txt`, `dns.txt.length > 100`, `dns.null` — contenuto TXT e NULL.
- `dns.resp.len > 100` — record di risposta con molti dati; `dns && udp.length > 300` — messaggi DNS grandi su UDP.
- `dns.qry.name contains "example.com"` — tutto il traffico verso un dominio.
- `dns.qry.name matches "[a-z0-9]{30,}"` — etichette di 30 o più caratteri alfanumerici di fila.
- `dns.flags.rcode == 3` — NXDOMAIN (alcuni strumenti ne producono moltissimi).
- `dns && tcp` — DNS su TCP (i tunnel lo usano per messaggi grandi).
- `ip.src`, `ip.dst`, `frame.time_delta_displayed` — chi parla con chi e distanza tra un pacchetto mostrato e il successivo.

## Come leggere i risultati
Nessun segnale basta da solo. Il quadro è forte quando si sommano almeno tre di questi: un solo dominio di destinazione; moltissimi sottodomini mai ripetuti; etichette lunghe e senza senso; tipi di record rari; volume alto o ritmo regolare; nessun altro traffico verso quel dominio.
- Dati in uscita: nomi lunghi nelle query, risposte piccole.
- Dati in ingresso: query corte, risposte TXT/NULL/CNAME grandi.
- Solo segnale di vita di un programma malevolo: poche query corte a intervalli fissi. È il caso più difficile da vedere.
Riporta sempre: host sorgente, dominio, numero di nomi distinti, intervallo di tempo, tipi di record, e che cosa NON hai potuto verificare.

## Falsi positivi e limiti
- Le reti di distribuzione dei contenuti (CDN) usano nomi lunghi e con stringhe casuali. Di solito però i nomi si ripetono e segue una connessione HTTPS.
- Antivirus e prodotti di sicurezza chiedono la reputazione di un file mettendo la sua impronta nel nome. Filtri antispam interrogano liste nere via DNS. Sono tunnel «buoni»: riconoscili dal dominio del produttore.
- TXT legittimi: SPF, DKIM, verifiche di dominio, scoperta di servizi (mDNS/DNS-SD). Ricerche inverse PTR in massa da sistemi di monitoraggio.
- Gli strumenti non calcolano l'entropia: il giudizio «casuale» è a occhio. Dillo come stima. La soglia di 50 caratteri è una regola pratica, non uno standard.
- Non si può sapere dalla cattura da quanto è registrato un dominio né che cosa c'è nei dati codificati.
- Se la cattura è presa dopo il resolver, tutte le query sembrano venire dal resolver: l'host vero non si vede.
- Con DoH/DoT il DNS non è leggibile e questa skill non si applica.

## Fonti
- https://www.giac.org/paper/gcia/1116/detecting-dns-tunneling/108367 — analisi del contenuto e del traffico: lunghezze, tipi rari, volume per host e per dominio, nomi per dominio, query orfane.
- https://unit42.paloaltonetworks.com/dns-tunneling-how-dns-can-be-abused-by-malicious-actors/ — come funzionano tunnel, esfiltrazione e segnale periodico; tipi di record usati.
- https://attack.mitre.org/techniques/T1071/004/ — tecnica ATT&CK e indicazioni di rilevamento.
- https://isc.sans.edu/diary/DNS+Query+Length+Because+Size+Does+Matter/22326 — lunghezza delle query come indicatore e falso positivo delle CDN.
- https://cyberdefenders.org/blog/dns-tunneling-detection/ — soglie pratiche (50 caratteri, 1000 query l'ora, intervalli regolari).
- https://www.rfc-editor.org/rfc/rfc1035 — limiti di 63 e 255 caratteri, record NULL.
