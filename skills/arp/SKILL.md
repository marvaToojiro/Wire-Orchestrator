---
name: arp
description: "Analizza il traffico ARP (risoluzione, ARP gratuito, indirizzi IP duplicati, segni di ARP spoofing o avvelenamento, tempeste e scansioni ARP). Da usare quando qualcuno dice «c'è un conflitto di indirizzi», «qualcuno si finge il gateway?», «la rete è inondata di ARP», «chi sta scandendo la rete?»."
---

## Quando usarla
Avvisi di indirizzo duplicato, connessioni che cadono a tratti verso il gateway, sospetto di intercettazione sulla rete locale, molto traffico broadcast.
Non serve per problemi tra reti diverse: ARP vive solo dentro il segmento locale. La cattura deve essere presa su quel segmento.

## Procedura
1. `wire_protocol_hierarchy` e `wire_status`: quanta parte del traffico è ARP e se ci sono avvisi esperti. In una rete tranquilla ARP è una frazione minima.
2. `wire_expert_info`: cerca l'avviso di indirizzo IP duplicato. Poi `wire_packets {filter: "arp.duplicate-address-detected"}`. Wireshark lo segnala quando vede lo stesso IP associato a due MAC diversi.
3. Costruisci la tabella IP → MAC: `wire_fields {fields: ["arp.src.proto_ipv4", "arp.src.hw_mac"], filter: "arp", group: true, limit: 500}`. Cerca un IP che compare con più MAC (conflitto o spoofing) e un MAC che compare con molti IP (router o proxy ARP, oppure avvelenamento).
4. Per ogni IP con due MAC apri i pacchetti con `wire_packet {number}`: `arp.duplicate-address-frame` indica il pacchetto con l'associazione precedente. Guarda quale MAC è arrivato prima e quale insiste.
5. Risposte non richieste: `wire_packets {filter: "arp.opcode == 2"}` e verifica se prima c'è la richiesta corrispondente. Risposte ripetute ogni pochi secondi, senza richiesta, che dicono a una vittima «il gateway sono io» sono la firma dell'avvelenamento. Spesso vanno in coppia: una alla vittima e una al gateway.
6. ARP gratuito: `wire_fields {fields: ["arp.src.proto_ipv4", "arp.src.hw_mac"], filter: "arp.isgratuitous == 1", group: true}`. Uno o due annunci all'accensione o dopo un cambio sono normali. Lo stesso host che ne manda di continuo va spiegato.
7. Incoerenza tra livelli: `wire_packets {filter: "arp && eth.src != arp.src.hw_mac"}`. Il MAC del telaio Ethernet diverso da quello dichiarato dentro ARP è raro nel traffico onesto.
8. Scansioni: `wire_fields {fields: ["arp.src.proto_ipv4", "arp.src.hw_mac"], filter: "arp.opcode == 1 && arp.isgratuitous == 0", group: true}`, poi per il primo in classifica `wire_fields {fields: ["arp.dst.proto_ipv4"], filter: "arp.opcode == 1 && arp.src.hw_mac == <mac>", limit: 300}`. Richieste per molti indirizzi in sequenza (.1, .2, .3…) in pochi secondi sono una scansione.
9. Tempeste: `wire_io {interval_s: 1, filter: "arp"}`. Centinaia di ARP al secondo, ripetuti identici, fanno pensare a un anello di rete o a un apparato guasto. Guarda se sono sempre gli stessi pacchetti con `wire_fields {fields: ["arp.src.hw_mac", "arp.dst.proto_ipv4"], filter: "arp.opcode == 1", group: true}`.
10. `wire_mark` sui pacchetti prova (prima associazione corretta, prima associazione in conflitto, esempio di risposta non richiesta) e `wire_filter {filter: "arp.duplicate-address-detected || arp.isgratuitous == 1"}` per mostrarli alla persona.

## Filtri e campi
- `arp` — tutto ARP; `arp.opcode == 1` richieste, `arp.opcode == 2` risposte.
- `arp.src.hw_mac`, `arp.src.proto_ipv4` — MAC e IP di chi parla; `arp.dst.proto_ipv4` — IP cercato; `arp.dst.hw_mac` — MAC di destinazione dichiarato.
- `arp.duplicate-address-detected` — avviso di IP visto con due MAC; `arp.duplicate-address-frame` — pacchetto dell'uso precedente; `arp.seconds-since-duplicate-address-frame` — secondi trascorsi da allora.
- `arp.isgratuitous == 1` — ARP gratuito (chi parla e chi è cercato hanno lo stesso IP).
- `arp.isprobe == 1` — sonda: richiesta con IP mittente 0.0.0.0, usata per verificare che un indirizzo sia libero.
- `arp.isannouncement == 1` — annuncio dopo le sonde.
- `arp.opcode == 2 && eth.dst == ff:ff:ff:ff:ff:ff` — risposte mandate a tutti.
- `arp.opcode == 1 && eth.dst != ff:ff:ff:ff:ff:ff` — richieste dirette a un solo host (verifica di una voce già nota).
- `arp && eth.src != arp.src.hw_mac` — MAC del telaio diverso dal MAC dichiarato.
- `arp.packet-storm-detected` — avviso di tempesta. Compare solo se la persona attiva in Wireshark Preferenze → Protocols → ARP/RARP → «Detect ARP request storms» (predefinito: spento; soglia 30 pacchetti in 100 ms).

## Come leggere i risultati
- Conflitto di indirizzi: due MAC rivendicano lo stesso IP, di solito con sonde e annunci, e la cosa si chiude in pochi secondi (uno dei due rinuncia). Un host che vuole un indirizzo manda 3 sonde a 1–2 secondi l'una dall'altra, poi 2 annunci.
- Avvelenamento: un MAC manda risposte non richieste e ripetute per l'IP del gateway (o di un server), dirette a vittime precise. Lo stesso MAC risulta associato a più IP. Il vero proprietario continua a rispondere con il suo MAC, quindi l'associazione «oscilla».
- Cambio legittimo: un solo annuncio gratuito, poi il vecchio MAC tace per sempre (scheda sostituita, passaggio a un nodo di riserva).
- Scansione: un solo mittente, tanti IP cercati in ordine, poche risposte.
- Tempesta: volume altissimo e pacchetti identici; di solito è un guasto di rete, non un attacco.

## Falsi positivi e limiti
- Coppie ridondanti (VRRP, HSRP, cluster) spostano un IP da un MAC all'altro con ARP gratuiti: è il loro lavoro.
- Proxy ARP: un router risponde con il proprio MAC per molti IP. Un MAC con tanti IP non è per forza ostile.
- Un server DHCP che riassegna un indirizzo, o un portatile che passa da cavo a Wi-Fi, produce un «duplicato» innocuo.
- Router, sistemi di inventario e di monitoraggio fanno scansioni ARP regolari.
- Su uno switch si vedono i broadcast ma non le risposte dirette ad altri host: l'avvelenamento rivolto a una vittima può non comparire se non si cattura dalla vittima o da una porta in copia.
- ARP non ha autenticazione: la cattura dice quale MAC ha mandato cosa, non chi c'è dietro. Per trovare la porta fisica serve la tabella dello switch.
- IPv6 non usa ARP: lì guarda Neighbor Discovery (skill `icmp`).

## Fonti
- https://www.rfc-editor.org/rfc/rfc5227 — sonde e annunci ARP, numero e tempi, come si riconosce e si difende un conflitto.
- https://wiki.wireshark.org/Gratuitous_ARP — che cos'è l'ARP gratuito, come appare, usi legittimi.
- https://attack.mitre.org/techniques/T1557/002/ — avvelenamento della cache ARP e indicazioni di rilevamento.
- https://osqa-ask.wireshark.org/questions/58016/how-to-detect-arp-spoofing/ — uso di `arp.duplicate-address-detected` e cautela sugli aggiornamenti normali.
