---
name: icmp
description: "Legge i messaggi ICMP di una cattura (ping e tempi, destinazione non raggiungibile e suoi codici, TTL scaduto e traceroute, redirect, «fragmentation needed»; cenno a ICMPv6 e Neighbor Discovery). Da usare quando qualcuno chiede «perché il ping non risponde?», «che cosa vuol dire questo unreachable?», «dove si ferma il traceroute?», «c'è un problema di MTU?»."
---

## Quando usarla
Ping che fallisce o è lento, connessioni rifiutate o bloccate, trasferimenti che si piantano dopo l'apertura, sospetto di percorso sbagliato.
ICMP è il modo in cui la rete dice che cosa non va: conviene guardarlo anche quando il problema dichiarato riguarda TCP o UDP.
Non serve se nella cattura non c'è ICMP (molti firewall lo scartano: l'assenza non prova che vada tutto bene).

## Procedura
1. `wire_protocol_hierarchy`, poi `wire_fields {fields: ["icmp.type", "icmp.code"], filter: "icmp", group: true}`: quali messaggi ci sono e quanti.
2. Ping: `wire_stats {kind: "icmp"}` dà richieste, risposte, perdita e tempi minimo, medio e massimo. Per il dettaglio: `wire_fields {fields: ["ip.src", "icmp.seq", "icmp.resptime"], filter: "icmp.type == 0"}`. `icmp.resptime` è in millisecondi. In rete locale ci si aspetta meno di qualche millisecondo; conta soprattutto se il tempo è stabile o salta.
3. Richieste senza risposta: `wire_packets {filter: "icmp.type == 8 && !icmp.resp_in"}`. Guarda se le perdite sono sparse (linea disturbata, limite di frequenza) o continue (host spento o filtro).
4. Non raggiungibile: `wire_fields {fields: ["ip.src", "icmp.code", "ip.dst"], filter: "icmp.type == 3", group: true}`. `ip.src` qui è chi segnala l'errore; il primo `ip.dst` è chi lo riceve.
5. Apri un esempio con `wire_packet {number}`: dentro il messaggio c'è l'inizio del pacchetto originale (intestazione IP e primi 8 byte), quindi si leggono destinazione, protocollo e porte del tentativo fallito. Collega l'errore al flusso giusto con quelle porte.
6. MTU: `wire_fields {fields: ["ip.src", "icmp.mtu"], filter: "icmp.type == 3 && icmp.code == 4"}`. Il router dice che il pacchetto è troppo grande e non si può frammentare, e indica la misura massima. Verifica se dopo il mittente manda pacchetti più piccoli. Se la connessione si apre e poi si blocca sui pacchetti grandi, e questi messaggi non ci sono, sospetta un firewall che li scarta.
7. Traceroute: `wire_fields {fields: ["ip.src", "icmp.code"], filter: "icmp.type == 11", group: true}`. Ogni mittente è un router del percorso. Per l'ordine dei salti guarda il TTL delle sonde: `wire_fields {fields: ["ip.ttl", "ip.dst"], filter: "ip.ttl < 30 && (icmp.type == 8 || udp.dstport >= 33434)", limit: 200}`. Le sonde partono con TTL 1, 2, 3… e la fine è una risposta di ping o un «porta non raggiungibile» dalla destinazione.
8. Redirect: `wire_fields {fields: ["ip.src", "icmp.redir_gw", "icmp.code"], filter: "icmp.type == 5", group: true}`. Il gateway dice all'host di usare un altro router (`icmp.redir_gw`) sulla stessa rete. Controlla che chi lo manda sia davvero il gateway dell'host.
9. ICMPv6, se c'è IPv6: `wire_fields {fields: ["icmpv6.type", "icmpv6.code"], filter: "icmpv6", group: true}`. Tipi 133–137 sono Neighbor Discovery, 1 non raggiungibile, 2 pacchetto troppo grande, 3 tempo scaduto, 128/129 ping.
10. `wire_mark` sui messaggi che spiegano il guasto (il primo unreachable, il «fragmentation needed», l'ultimo salto che risponde) e `wire_filter {filter: "icmp.type == 3 || icmp.type == 11 || icmp.type == 5"}` per mostrarli.

## Filtri e campi
- `icmp.type == 8` richiesta di ping, `icmp.type == 0` risposta; `icmp.seq`, `icmp.ident` — numero d'ordine e identificativo.
- `icmp.resptime > 100` — risposte oltre 100 ms; `icmp.resp_in` — pacchetto della risposta; `icmp.resp_not_found` — avviso «nessuna risposta vista».
- `icmp.type == 3` — destinazione non raggiungibile. Codici: 0 rete, 1 host, 2 protocollo, 3 porta, 4 frammentazione necessaria, 9 e 10 rete o host vietati, 13 comunicazione vietata dall'amministratore.
- `icmp.type == 3 && icmp.code == 3` — porta chiusa (la risposta normale a UDP verso una porta senza servizio).
- `icmp.type == 3 && icmp.code in {9, 10, 13}` — blocco per regola (firewall o lista di accesso).
- `icmp.type == 3 && icmp.code == 4`, `icmp.mtu` — pacchetto troppo grande e misura consentita; `ip.flags.df == 1` — pacchetti con divieto di frammentazione.
- `icmp.type == 11` — tempo scaduto: codice 0 TTL finito in transito, codice 1 ricomposizione dei frammenti scaduta.
- `icmp.type == 5`, `icmp.redir_gw` — redirect e router suggerito.
- `ip.ttl == 1`, `ip.ttl < 5`, `udp.dstport >= 33434 && udp.dstport <= 33534` — sonde di traceroute (quelle UDP usano di solito queste porte).
- `icmp.type == 8 && data.len > 64` — ping con carico insolitamente grande.
- `icmpv6.type in {133, 134, 135, 136, 137}` — Neighbor Discovery; `icmpv6.nd.ns.target_address`, `icmpv6.nd.na.target_address` — indirizzo cercato o annunciato; `icmpv6.nd.ra.router_lifetime`, `icmpv6.opt.prefix` — annunci dei router.
- `icmpv6.type == 2`, `icmpv6.mtu` — pacchetto troppo grande su IPv6; `icmpv6.resptime` — tempo del ping su IPv6 (ms).

## Come leggere i risultati
- Codici 0 e 1 vengono da un router: non ha una strada o l'host non risponde ad ARP. Codici 2 e 3 vengono dall'host stesso: è acceso, ma lì quel servizio non c'è.
- Codici 9, 10, 13: qualcuno vieta il traffico apposta. L'indirizzo di chi manda l'errore dice quale apparato.
- Codice 4 è necessario al funzionamento: se viene bloccato, le connessioni si aprono ma si fermano sui dati grandi.
- Traceroute: un salto che non risponde ma i successivi sì non è un guasto (il router limita o non manda questi messaggi). Conta l'ultimo salto che risponde e se la destinazione viene raggiunta.
- Redirect: occasionale è un consiglio di percorso; ripetuto indica gateway configurato male sull'host. Da un indirizzo che non è il gateway è sospetto.
- Su IPv6, Neighbor Discovery fa il lavoro di ARP: una richiesta (135) con sorgente `::` è il controllo di indirizzo duplicato; un annuncio di router (134) inatteso è l'equivalente di un server DHCP non autorizzato.

## Falsi positivi e limiti
- Molti host e firewall non rispondono al ping per scelta: nessuna risposta non vuol dire host spento. Verifica con altro traffico dello stesso host.
- I router generano gli errori ICMP con bassa priorità e con un limite di frequenza: tempi alti o perdite verso un router intermedio non misurano il traffico che lo attraversa.
- «Porta non raggiungibile» dopo che un programma ha chiuso la sua porta (per esempio risposte DNS arrivate tardi) è rumore normale.
- Il tempo di risposta dipende dal punto di cattura: è esatto solo se si cattura vicino a chi manda il ping.
- La cattura mostra solo gli errori che passano di lì: un errore mandato a un altro host o scartato prima non si vede.
- Un ping con molti dati può essere una prova di MTU legittima; non basta a parlare di canale nascosto.

## Fonti
- https://www.rfc-editor.org/rfc/rfc792 — tipi e codici, chi li manda, contenuto del pacchetto originale negli errori, quando si manda un redirect.
- https://www.iana.org/assignments/icmp-parameters/icmp-parameters.xhtml — elenco completo dei codici (compresi 9, 10, 13).
- https://wiki.wireshark.org/Internet_Control_Message_Protocol — supporto di Wireshark e filtro di base.
- https://www.rfc-editor.org/rfc/rfc4861 — messaggi di Neighbor Discovery e loro numeri, contenuto degli annunci dei router.
- https://blog.cloudflare.com/path-mtu-discovery-in-practice — «fragmentation needed» bloccato dai firewall e connessioni che si piantano (letto in riassunto).
- https://kb.wisc.edu/uwsysnet/41690 — salti di traceroute che non rispondono per limiti del router (letto in riassunto).
