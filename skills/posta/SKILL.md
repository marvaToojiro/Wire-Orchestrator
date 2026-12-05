---
name: posta
description: "Analizza il traffico di posta (SMTP, IMAP, POP3) — segue una consegna, legge i codici di risposta, verifica se c'è STARTTLS, trova accessi in chiaro (dove e di che tipo, mai il valore) e i segni di invio massivo. Da usare quando qualcuno chiede «perché la mail non parte?», «la posta viaggia cifrata?», «questo PC sta mandando spam?»."
---

## Quando usarla
Messaggi rifiutati o in ritardo, dubbio che la posta o le password passino in chiaro, un host che apre molte connessioni verso server di posta.
Non serve per la webmail (è HTTPS) né per leggere il contenuto di sessioni cifrate: dopo STARTTLS o sulle porte 465, 993, 995 si vede solo che la sessione c'è.

## Procedura
1. `wire_conversations {layer: "tcp", limit: 50}` e `wire_packets {filter: "tcp.port in {25, 465, 587, 110, 995, 143, 993}", limit: 20}`: quali porte di posta sono in uso e tra chi. 25 è lo scambio tra server, 587 l'invio dei client, 143 IMAP, 110 POP3; 465, 993 e 995 sono cifrate fin dall'inizio.
2. `wire_protocol_hierarchy`: se compaiono `smtp`, `imap` o `pop` c'è almeno una parte in chiaro da leggere.
3. Comandi SMTP: `wire_fields {fields: ["tcp.stream", "smtp.req.command", "smtp.req.parameter"], filter: "smtp.req.command"}`. Una consegna sana è EHLO → MAIL → RCPT (uno per destinatario) → DATA → QUIT.
4. Risposte: `wire_fields {fields: ["smtp.response.code", "ip.src"], filter: "smtp.response.code", group: true}`. 2xx va bene, 354 «manda il testo», 4xx errore temporaneo (il mittente riproverà), 5xx rifiuto definitivo. Per gli errori: `wire_packets {filter: "smtp.response.code >= 400"}` e leggi il testo con `wire_packet {number}`.
5. Segui una sessione dall'inizio: `wire_follow_stream {protocol: "tcp", stream: <n>}`. Leggi il saluto 220, l'elenco delle estensioni dopo EHLO, il punto esatto in cui il server rifiuta.
6. Cifratura: `wire_packets {filter: "smtp.rsp.parameter contains \"STARTTLS\""}` (il server la offre) e `wire_packets {filter: "smtp.req.command == \"STARTTLS\""}` (il client la chiede). Dopo la risposta 220 al comando deve partire TLS: `wire_packets {filter: "tls.handshake.type == 1 && tcp.port in {25, 587, 110, 143}"}`.
7. Accessi in chiaro: `wire_packets {filter: "smtp.req.command == \"AUTH\" || imap.request.command == \"LOGIN\" || pop.request.command in {\"USER\", \"PASS\"}"}`. Se compaiono, l'accesso è avvenuto senza cifratura. Riporta pacchetto, protocollo, server e tipo di meccanismo (PLAIN, LOGIN, USER/PASS). I valori arrivano già oscurati: non cercarli e non riportarli.
8. Esito dell'accesso: SMTP 235 riuscito, 535 credenziali rifiutate; IMAP `imap.response.status` OK o NO; POP `pop.response.indicator` +OK o -ERR.
9. Invio massivo: `wire_fields {fields: ["ip.src"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0 && tcp.dstport in {25, 465, 587}", group: true}`, poi per l'host in cima la stessa estrazione con `ip.dst`. Conta anche `wire_fields {fields: ["dns.qry.name"], filter: "dns.qry.type == 15", group: true}` (ricerche dei server di posta di molti domini) e `wire_io {interval_s: 60, filter: "tcp.dstport in {25, 465, 587}"}` per il ritmo.
10. Messaggi in chiaro: `wire_fields {fields: ["imf.from", "imf.to", "imf.subject"], filter: "imf"}`. Poi `wire_mark` sulle prove (comando rifiutato, accesso in chiaro, prima connessione dell'ondata) con commento.

## Filtri e campi
- `smtp`, `imap`, `pop` — i tre protocolli quando sono in chiaro.
- `smtp.req.command`, `smtp.req.parameter` — comando e argomento; `smtp.req.command in {"MAIL", "RCPT"}` — mittente e destinatari di busta.
- `smtp.response.code`, `smtp.rsp.parameter` — codice e testo della risposta; `smtp.response.code in {535, 550, 554}` — accesso negato, casella rifiutata, transazione rifiutata.
- `smtp.req.command == "STARTTLS"`, `imap.request.command == "STARTTLS"`, `pop.request.command == "STLS"` — richiesta di cifratura nei tre protocolli.
- `smtp.auth.username`, `smtp.auth.password`, `imap.request.username` — presenza dei campi di accesso (solo per sapere dove sono; il valore è oscurato).
- `imap.request.command`, `imap.response.status`; `pop.request.command`, `pop.response.indicator == "-ERR"` — comandi ed esiti IMAP e POP.
- `smtp.data.fragment`, `imf`, `imf.from`, `imf.to`, `imf.subject`, `imf.message_id` — contenuto e intestazioni dei messaggi passati in chiaro.
- `tls.handshake.type == 1 && tcp.port in {25, 465, 587, 993, 995}` — inizio di sessioni di posta cifrate.
- `tcp.flags.syn == 1 && tcp.flags.ack == 0 && tcp.dstport in {25, 465, 587}` — nuove connessioni verso server di posta.
- `dns.qry.type == 15`, `dns.mx.mail_exchange` — ricerche MX e server indicati.

## Come leggere i risultati
- 4xx: problema temporaneo (lista grigia, casella piena, server occupato). 421 vuol dire che il server chiude. Il mittente riprova più tardi: un ritardo, non una perdita.
- 550 su RCPT: destinatario inesistente o rifiutato per regola. 554 al saluto o dopo DATA: il server rifiuta la sessione o il messaggio (reputazione, antispam). 530: serve l'accesso prima di spedire.
- STARTTLS offerto e usato: bene. Offerto e non usato: il client non lo chiede. Non offerto su un server che di norma lo ha: qualcuno sul percorso può averlo tolto dalla risposta per forzare il chiaro. Va verificato catturando vicino al server.
- AUTH PLAIN o LOGIN senza TLS: le credenziali sono solo codificate in base64, non protette. È un fatto da segnalare con priorità, indicando che la password va cambiata.
- Invio massivo: un host che non è un server di posta apre in pochi minuti decine di connessioni verso server di domini diversi sulla porta 25, con molte ricerche MX e molti rifiuti 5xx.

## Falsi positivi e limiti
- Un server di posta, una lista di distribuzione o un sistema di notifiche mandano molta posta per mestiere: chiedi alla persona che ruolo ha l'host.
- I client normali usano 587 o 465 verso un solo server. Connessioni dirette alla porta 25 di molti server da un PC sono anomale, ma un programma di prova o un apparato (stampante, NAS) può farlo verso un solo server.
- Sulle porte 465, 993, 995 e dopo STARTTLS non si vedono comandi, codici né accessi: la skill dice solo chi parla con chi, quando e quanto.
- Per leggere una sessione cifrata servirebbero le chiavi: la persona può caricarle in Wireshark da Preferenze → Protocols → TLS, se le ha e ne ha diritto.
- Mittente e destinatari di busta (MAIL, RCPT) possono differire da quelli nelle intestazioni del messaggio: non è di per sé una falsificazione.
- Se la cattura parte a sessione già aperta, saluto ed estensioni mancano e non si può dire se STARTTLS era offerto.

## Fonti
- https://www.rfc-editor.org/rfc/rfc5321 — sequenza dei comandi SMTP e significato delle classi di risposta.
- https://www.rfc-editor.org/rfc/rfc3207 — STARTTLS: annuncio, codici, attacco che toglie l'estensione.
- https://www.rfc-editor.org/rfc/rfc4954 — AUTH: codici 235, 334, 530, 535; base64 non è protezione.
- https://www.rfc-editor.org/rfc/rfc8314 — porte consigliate e abbandono dell'accesso in chiaro.
- https://www.rfc-editor.org/rfc/rfc9051 — IMAP: LOGIN, STARTTLS, LOGINDISABLED, risposte OK/NO/BAD.
- https://www.rfc-editor.org/rfc/rfc1939 — POP3: USER/PASS, APOP, +OK/-ERR.
- https://wiki.wireshark.org/SMTP — filtri di base e porta.
- https://unit42.paloaltonetworks.com/using-wireshark-display-filter-expressions/ — filtri `smtp.req.command` e `smtp.data.fragment` per l'attività di spam.
- https://unit42.paloaltonetworks.com/wireshark-tutorial-emotet-infection/ — come appare un host che invia spam (porte 25, 465, 587, volume).
