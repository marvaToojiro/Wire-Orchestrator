---
name: mtu-e-frammentazione
description: "Analizza problemi di dimensione dei pacchetti, cioè MTU, frammentazione IP, MSS, Path MTU Discovery e «buchi neri» in cui i pacchetti grandi spariscono. Usala quando la persona dice «si connette ma poi si blocca», «le pagine piccole vanno e i download no», «funziona senza VPN», «il ping passa ma il trasferimento no»."
---

## Quando usarla
Connessioni che si aprono e poi si fermano al primo invio grande, guasti comparsi con VPN, tunnel o PPPoE, DNS o VoIP che falliscono solo con risposte grandi.
Non serve se la connessione non si apre affatto: lì usa `handshake-tcp`.

## Procedura
1. Che MSS dichiarano i due capi: `wire_fields {fields: ["ip.src", "ip.dst", "tcp.options.mss_val"], filter: "tcp.flags.syn == 1", group: true}`. 1460 (IPv4) e 1440 (IPv6) sono Ethernet pieno. Meno indica un percorso più stretto o un apparato che ha abbassato il valore.
2. Quanto sono grandi i pacchetti che passano davvero: `wire_stats {kind: "packet_lengths"}` e `wire_fields {fields: ["ip.src", "ip.len"], filter: "ip.len > 1400", group: true}`. Un verso che non supera mai una certa misura mentre l'altro sì è un indizio.
3. Cerca i messaggi «troppo grande»: `wire_packets {filter: "icmp.type == 3 && icmp.code == 4 || icmpv6.type == 2"}`. Se ci sono, `wire_packet` su uno: `icmp.mtu` (o `icmpv6.mtu`) dà la misura accettata, `ip.src` dice quale router ha rifiutato, e dentro c'è l'inizio del pacchetto scartato.
4. Dopo il messaggio il mittente si adegua? `wire_fields {fields: ["frame.time_relative", "ip.len", "tcp.seq"], filter: "tcp.stream == N && ip.src == 10.0.0.1 && tcp.len > 0"}` con l'indirizzo del mittente: i pacchetti devono rimpicciolire entro `icmp.mtu`.
5. Buco nero: `wire_fields {fields: ["tcp.stream", "ip.src", "ip.len", "tcp.analysis.rto"], filter: "tcp.analysis.retransmission && tcp.len > 1300"}`. Stretta di mano riuscita, pacchetti piccoli confermati, il primo segmento pieno ritrasmesso più volte con attese che raddoppiano e nessun messaggio ICMP: il messaggio «troppo grande» è bloccato da qualche parte.
6. Controlla il bit DF: `wire_fields {fields: ["ip.src", "ip.flags.df"], filter: "ip.len > 1400", group: true}`. Con DF a 1 i router non possono frammentare e devono avvisare. Con DF a 0 frammentano.
7. Frammenti: `wire_packets {filter: "ip.flags.mf == 1 || ip.frag_offset > 0"}` e `wire_packets {filter: "ipv6.fraghdr"}`. Chi frammenta e per quale protocollo: `wire_fields {fields: ["ip.src", "ip.dst", "ip.proto"], filter: "ip.flags.mf == 1 || ip.frag_offset > 0", group: true}`.
8. I frammenti arrivano tutti? `wire_packets {filter: "ip.fragment.count"}` mostra i pacchetti ricomposti. Primi frammenti senza `ip.reassembled_in` vogliono dire che i successivi mancano.
9. `wire_mark` su: SYN con MSS, primo segmento grande perso, sue ritrasmissioni, eventuale ICMP.

## Filtri e campi
- `tcp.options.mss_val` — MSS dichiarato nel SYN. `tcp.flags.syn == 1 && tcp.options.mss_val < 1400` — valori ridotti.
- `ip.len`, `ipv6.plen` — lunghezza del pacchetto IP (per IPv6 senza i 40 byte di intestazione).
- `ip.flags.df == 1` — vietato frammentare. `ip.flags.mf == 1`, `ip.frag_offset > 0` — frammenti.
- `icmp.type == 3 && icmp.code == 4` — «serve frammentare ma DF è attivo»; `icmp.mtu` — MTU del tratto successivo.
- `icmpv6.type == 2` — «pacchetto troppo grande» in IPv6; `icmpv6.mtu`.
- `ip.reassembled_in`, `ip.fragment.count`, `ip.reassembled.length` — ricomposizione dei frammenti.
- `ip.fragment.overlap`, `ip.fragment.toolongfragment` — frammenti anomali.
- `ipv6.fraghdr`, `ipv6.fraghdr.more`, `ipv6.fraghdr.offset` — frammentazione IPv6.
- `(ip.flags.mf == 1 || ip.frag_offset > 0) && udp` — UDP frammentato (DNS grande, VoIP, tunnel).
- `frame.len > 1514` — trame oltre l'Ethernet normale: scheda che segmenta dopo la cattura, oppure jumbo frame.
- `pppoes`, `gre`, `vxlan`, `esp` — incapsulamenti che tolgono spazio al pacchetto.

## Come leggere i risultati
- Il segmento TCP più grande è MTU meno 40 byte in IPv4 (meno 60 in IPv6). PPPoE porta l'MTU a 1492; tunnel e VPN lo abbassano ancora. IPv6 non scende sotto 1280.
- Percorso sano: o l'MSS è già giusto per il tratto più stretto, o compare un ICMP «troppo grande» e subito dopo i pacchetti rimpiccioliscono.
- Buco nero: pacchetti grandi con DF attivo che non vengono mai confermati, nessun ICMP, connessione che si pianta dopo la prima richiesta o alla prima risposta lunga. Tipico con HTTPS: stretta di mano TCP riuscita, poi il certificato del server non arriva mai.
- ICMP presente ma il mittente non si adegua: il messaggio arriva al punto di cattura e non al mittente (filtro più avanti, bilanciatore che lo consegna al server sbagliato) oppure il mittente lo ignora.
- `icmp.mtu` a 0: router vecchio che non indica la misura; il mittente deve andare per tentativi.
- Frammenti IPv4 con DF a 0: funziona ma costa, e molti firewall e NAT scartano i frammenti successivi al primo perché non hanno le porte. UDP grande che fallisce «a caso» è spesso questo.
- In IPv6 frammenta solo il mittente: un router non può farlo.
- Dopo alcune ritrasmissioni il mittente manda da solo segmenti più piccoli che passano: ha un meccanismo di sondaggio che aggira il buco nero. Funziona, ma con secondi di ritardo a ogni connessione.

## Falsi positivi e limiti
- Cattura sulla macchina: pacchetti di decine di migliaia di byte sono normali, la scheda li spezza dopo. Non indicano jumbo frame né MTU sbagliato.
- La frammentazione in sé non è un guasto. Lo diventa se i frammenti si perdono.
- L'ICMP mancante può mancare solo nella cattura: da un lato non vedi ciò che viene bloccato prima di arrivare lì.
- L'MSS nel SYN può essere stato riscritto da un apparato lungo il percorso: è una correzione voluta, non un errore.
- Per provare un buco nero serve vedere il pacchetto grande partire da un lato e non arrivare dall'altro: due catture. La prova pratica è un ping con DF e misura crescente, che deve fare la persona.
- Wireshark ricompone i frammenti IPv4 per impostazione predefinita: il protocollo superiore compare solo nell'ultimo frammento.

## Fonti
- https://www.rfc-editor.org/rfc/rfc1191.txt — Path MTU Discovery: DF, ICMP tipo 3 codice 4, campo MTU, router vecchi.
- https://www.rfc-editor.org/rfc/rfc2923.txt — buchi neri: sintomi, cause, MSS e PMTUD.
- https://www.rfc-editor.org/rfc/rfc8201.txt — PMTUD in IPv6 e connessioni che si aprono e poi si bloccano.
- https://www.rfc-editor.org/rfc/rfc8900.txt — perché la frammentazione è fragile (firewall, NAT, bilanciatori).
- https://www.rfc-editor.org/rfc/rfc4821.txt — sondaggio della misura senza ICMP.
- https://www.rfc-editor.org/rfc/rfc9293.txt — MSS predefinito e calcolo.
- https://blog.cloudflare.com/path-mtu-discovery-in-practice/ — ICMP persi dietro bilanciatori, MSS annunciato, MTU minimi.
- https://wiki.wireshark.org/CaptureSetup/Offloading — trame più grandi dell'MTU nelle catture locali.
