---
name: dhcp
description: "Analizza l'assegnazione degli indirizzi via DHCP (scambio Discover-Offer-Request-Ack, NAK, indirizzi non assegnati, server non autorizzati, opzioni, rinnovi, relay, cenno a DHCPv6). Da usare quando qualcuno dice «non prende l'indirizzo», «ha un indirizzo 169.254», «c'è un altro server DHCP in rete?», «ha preso il gateway o il DNS sbagliato»."
---

## Quando usarla
Un dispositivo non ottiene l'indirizzo, lo ottiene tardi, riceve gateway o DNS sbagliati, oppure si sospetta un secondo server DHCP.
Non serve se l'indirizzo è statico. Serve una cattura presa sullo stesso segmento del client e che comprenda il momento in cui chiede l'indirizzo.

## Procedura
1. `wire_stats {kind: "dhcp"}`: conta i messaggi per tipo. In uno scambio sano Discover, Offer, Request e Ack sono in numero simile. Tanti Discover e nessun Offer: nessun server risponde. Presenza di NAK o Decline: c'è un problema da capire.
2. `wire_packets {filter: "dhcp"}`: guarda l'ordine. Lo scambio completo è Discover → Offer → Request → Ack (DORA). Un client che torna in rete può partire direttamente da Request.
3. Segui un client: `wire_fields {fields: ["dhcp.option.dhcp", "dhcp.id", "ip.src", "dhcp.ip.your", "dhcp.option.dhcp_server_id"], filter: "dhcp.hw.mac_addr == <mac>"}`. L'identificativo di transazione `dhcp.id` lega tra loro i messaggi dello stesso scambio.
4. Server presenti: `wire_fields {fields: ["dhcp.option.dhcp_server_id", "eth.src", "ip.src"], filter: "dhcp.option.dhcp in {2, 5}", group: true}`. Più di un identificativo di server, o più MAC sorgente, vuol dire più server che rispondono. Due risposte da indirizzi diversi alla stessa transazione entro circa 30 secondi sono il segno tipico di un server non autorizzato che gareggia con quello vero.
5. Confronta le opzioni dei server: `wire_fields {fields: ["dhcp.option.dhcp_server_id", "dhcp.option.router", "dhcp.option.domain_name_server", "dhcp.option.subnet_mask", "dhcp.option.ip_address_lease_time"], filter: "dhcp.option.dhcp in {2, 5}", group: true}`. Un server che propone un gateway o un DNS diversi da quelli attesi è il sospetto. Chiedi alla persona qual è il server legittimo: la cattura non lo sa.
6. NAK e rifiuti: `wire_packets {filter: "dhcp.option.dhcp == 6"}` e `wire_packets {filter: "dhcp.option.dhcp == 4"}`. Apri il NAK con `wire_packet {number}`: guarda chi lo manda e l'eventuale testo in `dhcp.option.message`. Guarda il Request subito prima: quale indirizzo chiedeva (`dhcp.option.requested_ip_address`).
7. Nessuna risposta: `wire_fields {fields: ["dhcp.hw.mac_addr", "dhcp.secs"], filter: "dhcp.option.dhcp == 1", group: true}`. Discover ripetuti con `dhcp.secs` che cresce e nessun Offer. Poi `wire_packets {filter: "ip.src == 169.254.0.0/16"}`: il client si è dato da solo un indirizzo di ripiego.
8. Rinnovi: `wire_packets {filter: "dhcp.option.dhcp == 3 && dhcp.ip.client != 0.0.0.0"}`. Il rinnovo è un Request diretto al server a circa metà della durata (`dhcp.option.renewal_time_value`). Se non arriva l'Ack, verso l'87% della durata (`dhcp.option.rebinding_time_value`) il client chiede in broadcast a qualunque server.
9. Relay: `wire_packets {filter: "dhcp.ip.relay != 0.0.0.0"}`. L'indirizzo in `dhcp.ip.relay` dice da quale rete arriva la richiesta. Se le richieste passano il relay ma le risposte non tornano, il guasto è tra relay e server.
10. DHCPv6, se presente: `wire_packets {filter: "dhcpv6"}`. Lo scambio è Solicit → Advertise → Request → Reply (`dhcpv6.msgtype` 1, 2, 3, 7). Poi `wire_mark` sui pacchetti che provano la conclusione (Offer del server sospetto, NAK, Discover senza risposta).

## Filtri e campi
- `dhcp` — tutto il DHCP su IPv4 (nelle versioni vecchie di Wireshark si chiamava `bootp`).
- `dhcp.option.dhcp == 1` — tipo di messaggio: 1 Discover, 2 Offer, 3 Request, 4 Decline, 5 Ack, 6 NAK, 7 Release, 8 Inform.
- `dhcp.id == 0x12345678` — una transazione; `dhcp.hw.mac_addr == 00:11:22:33:44:55` — un client.
- `dhcp.option.dhcp_server_id` — il server che firma la risposta; `dhcp.ip.your` — indirizzo proposto o assegnato; `dhcp.ip.client` — indirizzo che il client ha già.
- `dhcp.option.router`, `dhcp.option.domain_name_server`, `dhcp.option.subnet_mask`, `dhcp.option.domain_name` — gateway, DNS, maschera, dominio.
- `dhcp.option.ip_address_lease_time`, `dhcp.option.renewal_time_value`, `dhcp.option.rebinding_time_value` — durata e tempi di rinnovo, in secondi.
- `dhcp.option.requested_ip_address`, `dhcp.option.hostname`, `dhcp.option.vendor_class_id` — che cosa chiede il client e come si presenta.
- `dhcp.option.classless_static_route`, `dhcp.option.private_proxy_autodiscovery` — rotte e proxy imposti dal server: da guardare se si sospetta un server ostile.
- `dhcp.ip.relay != 0.0.0.0`, `dhcp.option.agent_information_option.agent_circuit_id` — passaggio da un relay e porta di origine.
- `dhcp.flags.bc == 1`, `dhcp.secs > 10` — risposta chiesta in broadcast; client che aspetta da più di 10 secondi.
- `dhcpv6`, `dhcpv6.msgtype in {12, 13}` (messaggi di relay), `dhcpv6.status_code`, `dhcpv6.iaaddr.ip`, `dhcpv6.dns_server` — DHCPv6.

## Come leggere i risultati
- Discover senza Offer: server spento, fuori rete, senza indirizzi liberi, oppure relay mancante. Il client finisce su 169.254.x.x.
- Offer presenti ma nessun Request: il client non vede le offerte (filtro, VLAN sbagliata) o le scarta.
- NAK: il server rifiuta l'indirizzo chiesto. Tipico dopo un cambio di rete o a durata scaduta. Il client deve ripartire da Discover. Un NAK mandato da un server diverso da quello che ha fatto l'offerta indica due server in conflitto.
- Decline: il client ha scoperto (con ARP) che l'indirizzo offerto è già usato. Indica un indirizzo duplicato: vedi la skill `arp`.
- Due server: quello non autorizzato spesso risponde per primo e il client accetta la sua offerta. Annota MAC sorgente, identificativo, gateway e DNS che propone.

## Falsi positivi e limiti
- Due server possono essere voluti (coppia ridondante, due relay che inoltrano la stessa richiesta). In una coppia ben configurata però risponde uno solo per transazione e le opzioni coincidono.
- Un router domestico o un telefono in condivisione collegati per sbaglio sono la causa più comune di «server non autorizzato»: non è per forza un attacco.
- Le risposte dirette (unicast) a un altro client non si vedono da una porta qualsiasi dello switch: l'assenza di Offer o Ack nella cattura non prova che non siano stati mandati.
- Per trovare dove è collegato il server sospetto serve la tabella degli indirizzi dello switch: la cattura dà solo il suo MAC.
- Il campo `dhcp.secs` di alcuni client Windows ha i byte invertiti: valori enormi sono un difetto noto, non un'attesa reale.

## Fonti
- https://www.rfc-editor.org/rfc/rfc2131 — scambio dei messaggi, NAK, Decline, Inform, rinnovo diretto e rebinding in broadcast, ruolo del relay.
- https://wiki.wireshark.org/DHCP — porte 67/68, filtro, indirizzo di ripiego, difetto del campo secs.
- https://documentation.meraki.com/SASE_and_SD-WAN/MX/Troubleshooting_and_Support/Troubleshooting/Tracking_Down_Rogue_DHCP_Servers — procedura per riconoscere un server non autorizzato dal MAC di chi risponde.
- https://www.elastic.co/guide/en/security/8.19/multiple-dhcp-servers-responding-to-the-same-transaction.html — più server sulla stessa transazione entro 30 secondi; opzioni ostili da controllare; falsi positivi.
- https://www.rfc-editor.org/rfc/rfc8415 — scambio DHCPv6, porte, messaggi di relay.
