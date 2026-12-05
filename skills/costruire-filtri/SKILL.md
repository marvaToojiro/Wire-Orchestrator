---
name: costruire-filtri
description: "Scrive filtri di visualizzazione di Wireshark corretti e spiega perché uno non funziona. Usala quando la persona chiede «come filtro…», «mostrami solo…», «escludi…», quando un filtro dà errore o un risultato strano, o quando serve un filtro di cattura."
---

## Quando usarla
Ogni volta che devi isolare pacchetti e non sei sicuro della sintassi, o quando un filtro restituisce troppo, niente o un errore.
Non serve per decidere che cosa cercare: quello lo dicono le altre skill.

## Procedura
1. Trova il nome giusto del campo: `wire_packet {number: N, bytes: false}` su un pacchetto di esempio mostra accanto a ogni riga il nome da usare. Non inventare nomi.
2. Prova il filtro senza toccare la finestra: `wire_packets {filter: "...", limit: 5}`. Se la sintassi è sbagliata lo strumento risponde con un errore: leggilo e correggi.
3. Controlla il risultato su due pacchetti con `wire_packet`: uno che deve passare e uno che non deve. Un filtro valido può comunque dire una cosa diversa da quella voluta.
4. Per un valore esatto usa `==`; per una parte di testo `contains` (distingue maiuscole e minuscole); per un modello `matches` (espressione regolare, non le distingue).
5. Per escludere usa `!(…)` attorno alla condizione positiva: `!(ip.addr == 10.0.0.1)`. È la forma che non tradisce in nessuna versione.
6. Per più valori usa l'insieme: `tcp.port in {80, 443, 8000..8100}`. Per una conversazione intera usa `tcp.stream == N` (il numero lo danno `wire_fields {fields: ["tcp.stream"], …}` o `wire_packet`).
7. Per vedere i valori invece dei pacchetti: `wire_fields {fields: [...], filter: "...", group: true}`.
8. Solo quando il filtro è giusto mostralo alla persona con `wire_filter {filter: "..."}`; toglilo con `wire_filter {filter: ""}`.
9. Se serve limitare che cosa viene catturato, usa la sintassi di cattura in `wire_capture_start` (vedi sotto): è un linguaggio diverso.

## Filtri e campi
- `ip.addr == 10.0.0.1` — origine oppure destinazione. `ip.src == 10.0.0.1 && ip.dst == 10.0.0.2` — un verso preciso.
- `ip.addr == 10.0.0.0/8` — una rete intera.
- `tcp.port == 443`, `tcp.dstport == 443`, `udp.port == 53 || tcp.port == 53` — porte.
- `tcp.flags.syn == 1 && tcp.flags.ack == 0` — solo i SYN iniziali. Scrivere `tcp.flags.syn` da solo fa passare ogni pacchetto TCP: un campo sì/no «esiste» anche quando vale 0.
- `http.host contains "example"` — testo dentro un campo. `lower(http.host) contains "example"` per ignorare le maiuscole.
- `http.request.uri matches "\\.php$"` — espressione regolare. Dentro le virgolette la barra va raddoppiata; con `http.request.uri matches r"\.php$"` no. `http.user_agent matches "(?-i)Mozilla"` rende il confronto sensibile alle maiuscole.
- `frame contains "password"`, `tcp contains "GET"` — testo in qualunque punto del pacchetto o del segmento.
- `eth.src[0:3] == 00:06:5b` — i primi 3 byte (produttore della scheda). `tcp.payload[0:4] == 47:45:54:20` — i primi 4 byte dei dati. La forma è `[inizio:lunghezza]`.
- `tcp.port in {80, 443, 8000..8100}`, `!(tcp.port in {22, 3389})`, `tcp.stream in {0, 3, 7}` — insiemi e intervalli.
- `frame.number in {1..100}`, `frame.time_relative >= 10 && frame.time_relative <= 20`, `frame.time >= "2026-01-01 10:00:00"` — per posizione e per tempo (ora locale).
- `len(http.request.uri) > 100`, `count(ip.addr) > 2`, `string(tcp.port) matches "^80"` — funzioni.
- `ip.src#2 == 10.0.0.1` — il secondo livello IP (pacchetto dentro un tunnel).
- `not arp and not icmp` — le parole `and`, `or`, `not` valgono come `&&`, `||`, `!`.
- `frame.marked == 1` — i pacchetti segnati.

## Come leggere i risultati
- Campi con più valori nello stesso pacchetto (`ip.addr`, `tcp.port`, `eth.addr`): `==` passa se almeno uno coincide. Da Wireshark 3.6 `ip.addr != 10.0.0.1` passa solo se tutti sono diversi, cioè esclude davvero quell'indirizzo; nelle versioni più vecchie passava quasi tutto. Entrambe le serie installate (4.6 e 5.0) usano il significato nuovo.
- `ip.addr !== 10.0.0.1` è il vecchio significato («almeno uno diverso»): quasi mai è ciò che si vuole. `ip.addr === 10.0.0.1` vuol dire «tutti uguali».
- `tcp.port in {80, 443}` chiede che una stessa porta stia nell'insieme. `tcp.port >= 80 && tcp.port <= 443` può passare con la porta di origine che soddisfa la prima metà e quella di destinazione la seconda.
- Un filtro di protocollo (`http`, `dns`) mostra solo i pacchetti dove Wireshark ha riconosciuto quel protocollo. I segmenti TCP intermedi di una risposta lunga non passano `http`: per vedere tutto usa `tcp.stream == N`.
- Zero risultati con un filtro giusto: forse il traffico è su una porta insolita o cifrato. Controlla con `wire_protocol_hierarchy`.

## Falsi positivi e limiti
- Filtro di cattura e filtro di visualizzazione sono due linguaggi. Cattura (in `wire_capture_start`): `host 10.0.0.1`, `net 10.0.0.0/8`, `tcp port 443`, `portrange 8000-8100`, `not port 22`, `tcp[tcpflags] & (tcp-syn|tcp-fin) != 0`. Visualizzazione: `ip.addr == 10.0.0.1`, `tcp.port == 443`. Scambiarli dà errore.
- Il filtro di cattura scarta per sempre: ciò che non passa non si recupera. Nel dubbio cattura largo e filtra dopo. Con traffico in VLAN il filtro di cattura va preceduto da `vlan`.
- `contains` su testo cifrato o compresso non trova nulla: non vuol dire che il testo non sia stato trasmesso.
- I valori dei segreti arrivano oscurati: un filtro può dire dove sta una password, non qual è. Non scrivere mai un segreto dentro un filtro mostrato nella finestra.
- I nomi dei campi cambiano tra versioni. Se un filtro preso da una guida dà «non è un campo valido», cerca il nome attuale con il passo 1.
- `frame.time_delta_displayed` dipende dal filtro attivo: non usarlo dentro un filtro, usa `tcp.time_delta`.

## Fonti
- https://www.wireshark.org/docs/man-pages/wireshark-filter.html — operatori, `contains`, `matches`, slice, insiemi, funzioni, livelli.
- https://www.wireshark.org/docs/wsug_html_chunked/ChWorkBuildDisplayFilterSection.html — significato di `!=` da 3.6, campi sì/no, differenza tra insieme e confronti.
- https://wiki.wireshark.org/DisplayFilters — tranello di `!=` con `ip.addr`, esempi di slice e di `contains`.
- https://www.wireshark.org/docs/man-pages/pcap-filter.html — sintassi dei filtri di cattura.
- https://www.wireshark.org/docs/dfref/ — elenco ufficiale dei nomi di campo.
