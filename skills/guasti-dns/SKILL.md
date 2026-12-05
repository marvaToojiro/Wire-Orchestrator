---
name: guasti-dns
description: "Trova perché la risoluzione dei nomi fallisce o è lenta (NXDOMAIN, SERVFAIL, REFUSED, query senza risposta, ritentativi, risposte lente o troncate). Da usare quando qualcuno dice «il DNS non va», «i siti non si aprono», «la risoluzione è lenta», «ci mette secoli a partire»."
---

## Quando usarla
Un nome non si risolve, le pagine partono in ritardo, un'applicazione dà errori di tipo «host non trovato», oppure si sospetta che il server DNS non risponda.
Non serve se il nome si risolve subito e il ritardo viene dopo (connessione TCP, TLS, server lento): in quel caso il DNS è innocente.
Per il sospetto di tunnel o esfiltrazione via DNS usa la skill `tunnel-dns`.

## Procedura
1. `wire_status` e `wire_protocol_hierarchy`: controlla che ci sia DNS nella cattura. Se manca del tutto, il client può usare DNS cifrato (DoH su 443, DoT su 853) oppure il punto di cattura non vede la porta 53: dillo e fermati.
2. `wire_stats {kind: "dns"}`: guarda il rapporto tra query e risposte, la distribuzione degli rcode e dei tipi di query. Molte più query che risposte vuol dire risposte perse o non catturate.
3. `wire_fields {fields: ["ip.dst"], filter: "dns.flags.response == 0", group: true}`: scopri a quali server il client chiede. Poi lo stesso con `ip.src` e filtro `dns.flags.response == 1` per vedere chi risponde davvero. Un server che riceve query e non compare tra chi risponde è il primo sospetto.
4. Errori: `wire_fields {fields: ["dns.flags.rcode", "dns.qry.name", "ip.src"], filter: "dns.flags.response == 1 && dns.flags.rcode != 0", group: true}`. Annota quali nomi falliscono, con quale codice e da quale server.
5. Query senza risposta: `wire_packets {filter: "dns.flags.response == 0 && !dns.response_in"}`. Per ognuna guarda se pochi secondi dopo c'è una ripetizione: `wire_packets {filter: "dns.retransmission"}`. Di solito un client ritenta dopo 1–5 secondi e poi passa al server successivo.
6. Lentezza: `wire_fields {fields: ["dns.time", "dns.qry.name", "ip.src"], filter: "dns.time > 0.1"}`. `dns.time` è in secondi. Sopra 0,1 s è da guardare, sopra 1 s è lento di sicuro. Confronta i server tra loro: se uno solo è lento, il problema è quel server o la strada per arrivarci.
7. Troncamento: `wire_packets {filter: "dns.flags.truncated == 1"}`. Dopo una risposta troncata il client deve rifare la domanda su TCP: verifica con `wire_packets {filter: "dns && tcp"}`. Se la ripetizione su TCP non c'è o la connessione alla porta 53 non si apre, la risposta lunga non arriva mai.
8. Risposte inattese: `wire_packets {filter: "dns.unsolicited"}` (risposte senza una query vista) e risposte da un indirizzo diverso da quello interrogato (confronta gli elenchi del passo 3). Controlla anche `wire_packets {filter: "icmp.type == 3 && icmp.code == 3 && udp.port == 53"}`: «porta non raggiungibile» vuol dire che su quel server non c'è un servizio DNS in ascolto.
9. Per un nome che dà problemi apri una coppia query/risposta con `wire_packet {number}`: leggi i flag, le risposte, i TTL (`dns.resp.ttl`) e il server che ha risposto. Confrontala con una risoluzione andata bene dello stesso client.
10. `wire_mark` sui pacchetti chiave (prima query senza risposta, risposta con errore, risposta più lenta) con un commento che dice che cosa provano. Mostra il quadro alla persona con `wire_filter {filter: "dns.flags.rcode != 0 || dns.retransmission || dns.time > 1"}`.

## Filtri e campi
- `dns.flags.response == 0` / `dns.flags.response == 1` — solo query / solo risposte.
- `dns.flags.rcode != 0` — risposte con errore; `dns.flags.rcode == 3` NXDOMAIN, `dns.flags.rcode in {2, 5}` SERVFAIL e REFUSED.
- `dns.flags.response == 1 && dns.flags.rcode == 0 && dns.count.answers == 0` — risposta «senza errore» ma vuota (il nome esiste, quel tipo di record no).
- `dns.flags.response == 0 && !dns.response_in` — query a cui la cattura non mostra risposta.
- `dns.retransmission` — query o risposta ripetuta; `dns.retransmit_request_in` indica il pacchetto originale.
- `dns.time > 0.5` — risposte arrivate dopo più di mezzo secondo; `dns.response_to` porta alla query.
- `dns.flags.truncated == 1`, `dns && tcp` — troncamento e passaggio a TCP.
- `dns.unsolicited` — risposta senza query corrispondente.
- `dns.qry.name == "example.com"`, `dns.qry.name contains "example"`, `dns.id == 0x1234` — isolare un nome o una transazione.
- `dns.resp.ttl < 30` — record con vita molto breve; `dns.qry.type`, `dns.a`, `dns.aaaa`, `dns.cname` — tipo chiesto e risposte.
- `dns && !mdns && !llmnr` — toglie la risoluzione locale, che ha regole sue.

## Come leggere i risultati
- NXDOMAIN (3): il nome non esiste. Spesso è un errore di battitura, un suffisso di ricerca aggiunto dal sistema, o un nome interno chiesto a un server pubblico.
- SERVFAIL (2): il server non è riuscito a risolvere. Cause tipiche: server autorevoli non raggiungibili, validazione DNSSEC fallita, inoltro rotto.
- REFUSED (5): il server rifiuta per regola. Tipico se il client non è autorizzato a usarlo.
- Nessuna risposta e ritentativi: perdita sul percorso, filtro sulla porta 53, o server spento. Se dopo i ritentativi risponde il secondo server, l'utente vede solo «lentezza».
- Risposta lenta ma corretta: il server ha dovuto risolvere da zero (cache vuota) oppure è sovraccarico. Una sola risposta lenta seguita da risposte veloci per lo stesso nome è normale.
- Risposta troncata senza seguito TCP: un firewall blocca il DNS su TCP o le risposte UDP grandi.
- TTL a pochi secondi fanno ripetere spesso le query: è una scelta di chi gestisce il dominio, non un guasto.

## Falsi positivi e limiti
- NXDOMAIN isolati sono normali: sonde dei browser, suffissi di ricerca, ricerche inverse (PTR) che non hanno record.
- Una query «senza risposta» può avere la risposta fuori dalla cattura: cattura finita prima, o punto di cattura che vede un solo verso. Dillo sempre.
- `dns.time` si calcola nel punto di cattura: vicino al client misura rete più server, vicino al server quasi solo il server.
- Coppie A e AAAA mandate insieme non sono ritentativi. Lo stesso identificativo riusato può confondere `dns.retransmission`.
- mDNS (porta 5353) e LLMNR non hanno un server: l'assenza di risposta lì è normale.
- Con DoH o DoT il contenuto non si vede: la cattura non può dire quale nome è fallito.

## Fonti
- https://www.rfc-editor.org/rfc/rfc1035 — significato degli rcode, bit di troncamento, limite di 512 byte su UDP.
- https://isc.sans.edu/diary/Debugging+DNS+response+times+with+tshark/32592/ — uso di `dns.time` per classificare le risposte lente e confrontare i server.
- https://www.packetsafari.com/blog/2022/02/23/analyzing-dns-in-wireshark — abbinare query e risposta, ritentativi, cautela sulle query senza risposta.
- https://unit42.paloaltonetworks.com/dns-tunneling-how-dns-can-be-abused-by-malicious-actors/ — comportamento normale del DNS (cache, ritentativi, passaggio a TCP).
