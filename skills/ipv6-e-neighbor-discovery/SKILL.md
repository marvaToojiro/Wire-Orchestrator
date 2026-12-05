---
name: ipv6-e-neighbor-discovery
description: "Analizza IPv6 nella cattura (annunci dei router, scoperta dei vicini, indirizzi duplicati, SLAAC e DHCPv6, tunnel, dual stack). Usala quando la persona dice «IPv6 non funziona», «il computer non prende un indirizzo IPv6», «c'è un router IPv6 che non conosco», «i siti sono lenti ad aprirsi ma poi vanno», «indirizzo IPv6 duplicato»."
---

## Quando usarla
Quando nella cattura c'è IPv6 e la domanda riguarda la configurazione degli indirizzi, chi fa da router, la raggiungibilità o la scelta tra IPv4 e IPv6.
Non serve per i problemi di una singola applicazione sopra IPv6: lì valgono le skill TCP, DNS, TLS.

## Procedura
1. `wire_protocol_hierarchy` e `wire_endpoints {layer: "ipv6"}`: quanto IPv6 c'è e chi lo usa. Solo indirizzi `fe80::` = nessuno ha un indirizzo globale.
2. `wire_fields {fields: ["icmpv6.type"], filter: "icmpv6", group: true}`: 133 richiesta di router (RS), 134 annuncio di router (RA), 135 richiesta di vicino (NS), 136 annuncio di vicino (NA), 1 destinazione irraggiungibile, 2 pacchetto troppo grande.
3. Router presenti: `wire_fields {fields: ["eth.src", "ipv6.src", "icmpv6.nd.ra.router_lifetime", "icmpv6.nd.ra.flag.m", "icmpv6.nd.ra.flag.o", "icmpv6.nd.ra.flag.prf", "icmpv6.opt.prefix"], filter: "icmpv6.type == 134", group: true}`. Ogni riga diversa è un router o una configurazione diversa. Chiedi alla persona quali router sono previsti.
4. Dettaglio di un RA con `wire_packet`: opzione prefisso (lunghezza, flag A e L, durate), MTU, DNS (opzione 25). Flag A = 1 su un prefisso /64: i client si fanno l'indirizzo da soli (SLAAC). M = 1: indirizzi via DHCPv6. Solo O = 1: DHCPv6 dà solo DNS e simili.
5. RS senza RA: `wire_packets {filter: "icmpv6.type == 133 || icmpv6.type == 134"}`. Richieste ripetute senza annunci = nessun router IPv6 sul segmento, o annunci filtrati.
6. Indirizzi duplicati (DAD): `wire_fields {fields: ["eth.src", "icmpv6.nd.ns.target_address"], filter: "icmpv6.type == 135 && ipv6.src == ::"}`. Per ogni indirizzo provato cerca una replica: `wire_packets {filter: "icmpv6.nd.na.target_address == <indirizzo>"}`. Un NA verso `ff02::1` subito dopo, o un altro NS da `::` con un MAC diverso per lo stesso indirizzo, = duplicato.
7. Risoluzione dei vicini: `wire_packets {filter: "icmpv6.type == 135 && ipv6.src != ::"}`. NS ripetuti per lo stesso obiettivo senza NA = quel vicino (spesso il router) non risponde.
8. DHCPv6: `wire_fields {fields: ["ipv6.src", "dhcpv6.msgtype", "dhcpv6.iaaddr.ip", "dhcpv6.status_code"], filter: "dhcpv6"}`. Scambio completo: 1 Solicit → 2 Advertise → 3 Request → 7 Reply. Solo 11 (Information-request) e 7 = DHCPv6 senza indirizzi. Solicit ripetuti = nessun server.
9. Tunnel: `wire_packets {filter: "ip.proto == 41 || teredo || udp.port == 3544", limit: 20}` e `wire_packets {filter: "ipv6.addr == 2002::/16 || ipv6.addr == 2001::/32", limit: 20}`.
10. Dual stack: `wire_stats {kind: "dns"}` per vedere richieste A e AAAA; poi `wire_packets {filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0"}` e confronta i tentativi IPv6 e IPv4 verso lo stesso servizio. Segna con `wire_mark` l'RA inatteso, il duplicato o il SYN IPv6 senza risposta.

## Filtri e campi
- `ipv6`, `icmpv6`, `icmpv6.type >= 133 && icmpv6.type <= 137` — IPv6, e tutta la scoperta dei vicini.
- `icmpv6.type == 134` — annunci dei router. `icmpv6.nd.ra.router_lifetime == 0` — router che dice di non essere più gateway predefinito.
- `icmpv6.nd.ra.flag.m`, `icmpv6.nd.ra.flag.o`, `icmpv6.nd.ra.flag.prf` — DHCPv6 per indirizzi, per il resto, preferenza (1 = alta).
- `icmpv6.opt.prefix`, `icmpv6.opt.prefix.length`, `icmpv6.opt.prefix.flag.a`, `icmpv6.opt.prefix.flag.l`, `icmpv6.opt.prefix.valid_lifetime`, `icmpv6.opt.prefix.preferred_lifetime` — prefisso annunciato.
- `icmpv6.opt.linkaddr`, `icmpv6.opt.mtu`, `icmpv6.opt.type == 25` — MAC dichiarato, MTU, DNS nell'RA.
- `icmpv6.type == 135 && ipv6.src == ::` — prova di indirizzo duplicato. `icmpv6.nd.ns.target_address`, `icmpv6.nd.na.target_address` — indirizzo cercato o annunciato.
- `icmpv6.nd.na.flag.s`, `icmpv6.nd.na.flag.o`, `icmpv6.nd.na.flag.r` — NA in risposta, che sovrascrive, da un router.
- `ipv6.hlim != 255 && icmpv6.type >= 133 && icmpv6.type <= 137` — messaggi che non vengono dal segmento locale (da scartare, sospetti).
- `ipv6.dst == ff02::1` tutti i nodi; `ipv6.dst == ff02::2` tutti i router; `ipv6.dst == ff02::1:2` server DHCPv6.
- `ipv6.src_slaac_mac` — MAC ricavato da un indirizzo SLAAC di vecchio tipo (EUI-64).
- `dhcpv6`, `dhcpv6.msgtype`, `dhcpv6.iaaddr.ip`, `dhcpv6.status_code`, `udp.port == 546 || udp.port == 547`.
- `ip.proto == 41`, `ipv6.src_6to4_gw_ipv4`, `ipv6.addr == 2002::/16` — 6to4 e IPv6 dentro IPv4. `teredo`, `udp.port == 3544`, `ipv6.src_ts_ipv4`, `ipv6.addr == 2001::/32` — Teredo. `ipv6.addr == 64:ff9b::/96` — NAT64.
- `dns.qry.type == 28` richieste AAAA; `dns.qry.type == 1` richieste A; `dns.aaaa` risposte con indirizzi IPv6.
- `ipv6 && tcp.flags.syn == 1 && tcp.flags.ack == 0 && tcp.analysis.retransmission` — connessioni IPv6 che non partono.

## Come leggere i risultati
- RA inatteso: un MAC che la persona non riconosce come router, un prefisso diverso da quello ufficiale, preferenza alta, oppure un prefisso `2002:` (tipico di un PC Windows con condivisione della connessione). I client lo adottano come gateway: connessioni perse o a tratti.
- Più router con prefissi diversi = client con più indirizzi e scelta imprevedibile del gateway.
- DAD: normalmente un solo NS da `::` per indirizzo, senza replica entro circa 1 secondo. Una replica = l'indirizzo non viene usato.
- Dual stack sano: richieste AAAA e A quasi insieme; SYN IPv6 per primo; se non risponde entro circa 250 ms parte anche IPv4 e vince chi completa prima. SYN IPv6 sempre senza risposta + IPv4 che funziona = IPv6 annunciato ma rotto: apertura lenta «ma poi va».
- ICMPv6 tipo 2 (pacchetto troppo grande) è necessario: se è filtrato, le connessioni grandi si bloccano.
- Tunnel 6to4 o Teredo in una rete che ha IPv6 nativo, o che non dovrebbe averlo, vanno segnalati: aggirano i controlli IPv4.

## Falsi positivi e limiti
- Molti NS/NA sono normali: ogni nodo ricontrolla periodicamente i vicini con NS diretti (non multicast).
- Più indirizzi per interfaccia sono normali: link-local, stabile, temporanei per la riservatezza.
- NA non richiesti verso `ff02::1` capitano anche senza duplicati (cambio di scheda, failover): conta solo se segue un NS di prova per lo stesso indirizzo.
- Su uno switch si vedono solo multicast e il proprio traffico: gli NA diretti ad altri non compaiono, e certi RA diretti a un solo client sfuggono.
- Se la cattura inizia dopo l'avvio del client, RS, DAD e DHCPv6 non ci sono: chiedi di catturare mentre la scheda si ricollega.
- La cattura non dice se un router è autorizzato: lo sa solo chi gestisce la rete.
- `2001::/32` è Teredo; altri indirizzi che iniziano con `2001:` sono normali indirizzi globali.

## Fonti
- https://www.rfc-editor.org/rfc/rfc4861 — messaggi RS/RA/NS/NA, flag, limite di hop 255, opzione prefisso
- https://www.rfc-editor.org/rfc/rfc4862 — SLAAC e rilevamento degli indirizzi duplicati
- https://www.rfc-editor.org/rfc/rfc6104 — annunci di router non voluti: cause, sintomi, rilevamento
- https://www.rfc-editor.org/rfc/rfc8305 — Happy Eyeballs: ordine delle richieste DNS e ritardo di 250 ms
- https://www.wireshark.org/docs/dfref/i/icmpv6.html — nomi dei campi ICMPv6 (poi controllati sul Wireshark installato)
- https://www.rfc-editor.org/rfc/rfc8415 — tipi di messaggio DHCPv6
