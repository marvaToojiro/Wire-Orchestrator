---
name: credenziali-in-chiaro
description: "Trova nella cattura i protocolli che fanno passare nome utente e password senza cifratura (FTP, Telnet, HTTP Basic e moduli web, POP, IMAP, SMTP, SNMP v1/v2c, LDAP simple bind) e dice dove sono e che cosa cambiare, senza mai mostrare i valori. Usala quando chiedono «ci sono password in chiaro?», «quali servizi non sono cifrati?», «controlla se le credenziali sono esposte»."
---

## Quando usarla
Per una verifica di sicurezza della propria rete, o quando si vuole sapere quali servizi e quali account sono esposti a chi può ascoltare il traffico. Non serve a recuperare una password: i segreti arrivano oscurati («[nascosto]») e così devono restare. Voci MITRE ATT&CK: T1040 (ascolto del traffico), T1552 (credenziali non protette).

## Procedura
1. `wire_protocol_hierarchy`: annota quali di questi protocolli compaiono: FTP, Telnet, HTTP, POP, IMAP, SMTP, SNMP, LDAP. Se nessuno è presente, la risposta è già «niente in chiaro in questa cattura».
2. FTP: `wire_fields {fields: ["ip.src","ip.dst","ftp.request.command"], filter: "ftp.request.command in {\"USER\", \"PASS\"}", group: true}`. Esito con `ftp.response.code == 230` (riuscito) o `ftp.response.code == 530` (fallito). Se prima c'è `ftp.request.command == "AUTH"` la sessione passa a TLS.
3. HTTP: `wire_fields {fields: ["ip.src","http.host","http.request.uri"], filter: "http.authbasic || http.authorization contains \"Basic\"", group: true}` per l'autenticazione Basic. Per i moduli di accesso: `wire_fields {fields: ["ip.src","http.host","http.request.uri","urlencoded-form.key"], filter: "http.request.method == \"POST\" && urlencoded-form.key matches \"(?i)pass|pwd|user|login\""}`. Riporta i nomi dei campi del modulo, non i valori.
4. Posta: `wire_packets {filter: "pop.request.command in {\"USER\", \"PASS\"}"}`, `wire_packets {filter: "imap.request.command == \"LOGIN\" || imap.request.command == \"AUTHENTICATE\""}`, `wire_packets {filter: "smtp.req.command == \"AUTH\""}`. Controlla se nello stesso flusso compare prima `STARTTLS` (o `STLS` per POP): in quel caso il resto è cifrato.
5. Telnet: `wire_conversations {layer: "tcp"}` dopo `wire_filter` su `telnet || tcp.port == 23`. Basta la presenza di una sessione: tutto ciò che viene digitato, accesso compreso, è leggibile. Non serve aprire il flusso.
6. SNMP: `wire_fields {fields: ["ip.src","ip.dst","snmp.version"], filter: "snmp.community && snmp.version in {0, 1}", group: true}`. Versione 0 = SNMPv1, 1 = v2c: la community è una password in chiaro in ogni pacchetto.
7. LDAP: `wire_fields {fields: ["ip.src","ip.dst","ldap.name"], filter: "ldap.protocolOp == 0 && ldap.authentication == 0 && tcp.port == 389", group: true}`. È un simple bind senza TLS. Se `ldap.name` è vuoto è un accesso anonimo, senza password. L'esito è in `ldap.resultCode` (49 = credenziali errate).
8. Per ogni caso trovato apri un pacchetto con `wire_packet {number: <n>, bytes: false}` solo per confermare protocollo, verso e account. Se un valore non risulta oscurato, non riportarlo e non copiarlo nei commenti.
9. `wire_mark` sui pacchetti con commento del tipo «password FTP in chiaro, client → server» (mai il valore). Per una vista d'insieme la persona può aprire in Wireshark **Strumenti → Credenziali** (Tools → Credentials), che elenca pacchetto, protocollo e nome utente per FTP, HTTP, IMAP, POP e SMTP.
10. Riporta una tabella: protocollo, client, server e porta, account (nome utente), tipo di segreto, numero di pacchetto, esito dell'accesso, raccomandazione.

## Filtri e campi
- `ftp.request.command == "USER"`, `ftp.request.command == "PASS"`, `ftp.response.code` — accesso FTP ed esito. L'argomento è in `ftp.request.arg`: usalo solo per il nome utente.
- `http.authbasic`, `http.authorization`, `http.proxy_authorization`, `http.www_authenticate` — autenticazione HTTP; `http.www_authenticate` dice lo schema che il server chiede.
- `urlencoded-form.key` — nomi dei campi di un modulo inviato; `http.cookie` — cookie di sessione in chiaro.
- `pop.request.command`, `imap.request.command`, `smtp.req.command`, `smtp.response.code == 235` — comandi di accesso della posta; 235 = accesso SMTP riuscito.
- `snmp.community`, `snmp.version` — SNMP v1 e v2c.
- `ldap.authentication == 0`, `ldap.name`, `ldap.resultCode` — simple bind, identità usata, esito.
- `telnet`, `tcp.port == 23` — sessioni Telnet.
- `tcp.port in {21, 23, 25, 110, 143, 389}` — porte tipiche dei servizi in chiaro, per un primo conteggio.
- Da usare solo dentro un filtro di esistenza, mai come campo da estrarre: `http.authbasic`, `snmp.community`, `ldap.simple`, `smtp.auth.password`, `imap.request.password`, `pop.request.parameter`, `urlencoded-form.value`.

## Come leggere i risultati
- Basic e gli scambi `AUTH PLAIN`/`AUTH LOGIN` usano Base64: è una codifica, non una cifratura. Vale come testo in chiaro.
- Digest, NTLM, CRAM-MD5, Kerberos non mandano la password ma una risposta derivata: rischio minore, ma ancora attaccabile fuori linea. Segnalali come «deboli», non come «in chiaro».
- Un cookie di sessione su HTTP vale quanto la password finché la sessione è aperta.
- Pesa di più: account amministrativi, credenziali di dominio (LDAP), community SNMP con accesso in scrittura, traffico che attraversa Internet o reti ospiti.
- Raccomandazioni: FTP → SFTP o FTPS; Telnet → SSH; HTTP → HTTPS con reindirizzamento e HSTS; posta → porte con TLS (993, 995, 465) o STARTTLS obbligatorio; SNMP → v3 con autenticazione e cifratura; LDAP → LDAPS (636) o StartTLS e rifiuto dei simple bind non cifrati. Cambiare le password esposte.

## Falsi positivi e limiti
- Accesso FTP `anonymous`, bind LDAP anonimo e richieste senza corpo non espongono un segreto reale.
- Se il traffico viaggia già dentro una VPN o un tunnel, e la cattura è presa dopo la decifratura, l'esposizione reale è minore: chiedi dov'è stato messo il punto di cattura.
- Un POST con un campo chiamato «user» non è per forza un accesso: guarda l'indirizzo della pagina.
- Protocolli su porte insolite possono non essere riconosciuti: la persona può usare **Analizza → Decodifica come** (Analyze → Decode As) e poi si ripete il passo.
- La cattura mostra solo ciò che è passato in quel periodo: l'assenza non garantisce che il servizio non accetti accessi in chiaro.

## Fonti
- https://www.wireshark.org/docs/wsug_html_chunked/ChUseToolsMenuSection.html — strumento Credenziali e protocolli coperti.
- https://attack.mitre.org/techniques/T1040/ — ascolto del traffico per ottenere credenziali di protocolli non cifrati.
- https://datatracker.ietf.org/doc/html/rfc7617 — HTTP Basic: Base64 senza protezione.
- https://datatracker.ietf.org/doc/html/rfc4513 — LDAP: simple bind, bind anonimo, necessità di TLS.
- https://datatracker.ietf.org/doc/html/rfc3207 — STARTTLS per SMTP.
- https://unit42.paloaltonetworks.com/using-wireshark-display-filter-expressions/ — filtri per FTP e SMTP non cifrati.
- https://www.wireshark.org/docs/dfref/ — nomi dei campi (ftp, pop, imap, smtp, snmp, ldap).
