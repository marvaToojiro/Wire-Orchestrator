# Sicurezza

## Segnalare un problema

Se trovi un problema di sicurezza, non aprire una segnalazione pubblica con i dettagli. Usa la
segnalazione privata di GitHub: nella pagina del repository, **Security › Report a
vulnerability**. Scrivi che cosa hai visto, come ripeterlo e su quale sistema (versione di
Wireshark, sistema operativo, motore usato). Non allegare catture con dati di altre persone.

È un progetto mantenuto da volontari: non c'è un tempo di risposta garantito. Viene corretta
solo la versione più recente.

## Che cosa esce dal computer

- **Verso il motore che hai scelto** (un servizio con la tua chiave, un modello sul computer,
  un agente installato): il testo dei tuoi messaggi, il contesto che alleghi e i risultati
  degli strumenti, cioè parti del contenuto dei pacchetti. Mai l'intera cattura in un colpo.
  Con un modello sul computer (LM Studio, Ollama, un server personale su `localhost`) niente
  esce. Con un server personale su un altro computer i dati vanno a quel computer: se
  l'indirizzo è `http://` e non `https://` viaggiano in chiaro sulla rete, e le impostazioni lo
  dicono quando provi l'indirizzo.
- **Nient'altro.** Il plugin non ha telemetria, non controlla aggiornamenti e non contatta
  nessun indirizzo oltre a quello del motore scelto.

## Protezioni presenti e loro limiti

| Protezione | Che cosa fa | Che cosa non fa |
|---|---|---|
| Oscuramento (`src/redact.rs`) | nasconde Authorization, Cookie, Set-Cookie, righe PASS/AUTH/LOGIN e i valori di chiavi con nomi noti (password, token, secret, api_key…) | non riconosce un segreto con un altro nome; non tocca il resto del contenuto |
| Oscuramento in `wire_fields` e `wire_stats` | nasconde i campi che portano un segreto per nome (`http.authbasic`, `snmp.community`, `ldap.simple`, campi con password, token o secret nel nome), gli argomenti di PASS e AUTH, i valori di un modulo o di un JSON quando la chiave è un segreto, e i byte grezzi che contengono una di queste cose | non riconosce un segreto dentro byte grezzi con una codifica diversa (per esempio Base64 dopo `AUTH LOGIN`) |
| Delimitazione dei dati | l'uscita di `wire_packet` e `wire_follow_stream` è marcata come dato non fidato e le istruzioni vietano di eseguirla | non impedisce in assoluto che un modello si lasci guidare da un pacchetto costruito apposta |
| Permessi Chiedi / Modifiche / Tutto | ogni strumento che cambia la finestra o scrive un file passa da qui, anche se la chiamata arriva dalla porta locale (una sessione esterna collegata via MCP) | con «Tutto» e un agente installato, l'agente può eseguire comandi sul computer con i suoi strumenti; il server MCP che lavora da solo, senza Wireshark aperto, non ha un pannello: valgono i permessi dell'agente che lo usa |
| Porta locale (`src/bridge.rs`) | ascolta solo su 127.0.0.1; ogni richiesta deve portare il segreto di sessione scritto in `window.port` (0600) | non protegge da un programma che gira con il tuo stesso utente e può leggere quel file |
| File | `wire_open_file` e `wire_save_file` vogliono percorsi assoluti; il salvataggio non sovrascrive senza richiesta esplicita | l'agente può comunque aprire qualunque cattura che il tuo utente può leggere |
| Chiavi dei servizi | nel portachiavi (macOS) o in `keys.json` con permessi 0600; passate a curl in un file temporaneo 0600, mai negli argomenti né nel registro | su Windows e Linux il file non è cifrato |
| Tempi massimi | tshark, dumpcap ed editcap vengono fermati dopo 180 s | – |

## Che cosa conta come problema di sicurezza

- Un segreto con un nome coperto dall'oscuramento che arriva comunque all'agente.
- Una chiamata dalla porta locale accettata senza segreto, o una modifica eseguita senza passare
  dai permessi.
- Una chiave di servizio che finisce nel registro, negli argomenti di un processo o in un file
  leggibile da altri utenti.
- Scrittura o sovrascrittura di file fuori da quanto chiesto.

Non conta, perché è un limite dichiarato: un modello che sbaglia un'analisi, o un segreto con un
nome che l'oscuramento non conosce (ma una proposta per aggiungerlo è benvenuta).
