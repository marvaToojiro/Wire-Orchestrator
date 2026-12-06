# Verifica

Le prove sono state fatte su un Mac (macOS 26, Apple Silicon) con Wireshark 4.6.10 (Qt 6.9.3) e
tshark 4.6.10, con una **HOME usa e getta** (`/tmp/woa-test/home`): il profilo e la cartella dei
plugin della persona non sono stati toccati. Gli script in `checks/wireshark/` ripetono le prove.

Le prove sono di tre giri. Il primo (sezioni 1–3) è stato fatto con Wireshark 4.6.10. Il secondo
(sezioni 4 e 5, dicembre 2026) dopo le modifiche di sicurezza (segreto della porta, approvazioni
per le chiamate esterne, oscuramento esteso, tempi massimi), con il solo tshark. Il terzo
(sezione 6) dentro la finestra di **Wireshark 5.0.0** (Qt 6.12.1), con tutte le modifiche: è
quello che conta per lo stato attuale del codice. Dentro la finestra di Wireshark 4.6 le
modifiche del secondo giro non sono state riprovate (il plugin per la 4.6 compila e si carica
in tshark 4.6.10).

## 1. Il plugin si carica (tshark e Wireshark)

| Prova | Comando | Esito |
|---|---|---|
| tshark elenca il plugin | `HOME=/tmp/woa-test/home tshark -G plugins` | `wire_orchestrator.so 1.0.0 dissector …/4-6/epan/wire_orchestrator.so` ✔ |
| Il protocollo è registrato | `tshark -G protocols \| grep "Wire Orch"` | `Wire Orchestrator Agent  WireOrchestrator  wire_orchestrator` ✔ |
| tshark resta silenzioso | `tshark -r tests/sample.pcapng -q` con e senza plugin, stderr a confronto | nessuna riga in più ✔ |
| Wireshark carica il pannello | `checks/wireshark/run-isolated.sh` + foto della finestra | dock «Assistente» a destra, riga `>_` in basso, menu «Wire Orchestrator Agent» nella barra ✔ (`.github/assets/panel-4.6.png`) |
| Nessun errore del plugin nel log di Wireshark | `wireshark-stderr.log` nella HOME usa e getta | solo gli avvisi standard di Wireshark (traduzioni Qt, font «SF Mono») ✔ |

## 2. Gli strumenti guidano davvero la finestra (end-to-end)

`checks/wireshark/functional-test.sh` avvia Wireshark con il plugin, poi parla con il nucleo
**dentro Wireshark** attraverso `wire-orchestrator-agent mcp` (la stessa strada di un agente
installato) e stampa le risposte (`checks/wireshark/functional-test.log`):

| Strumento | Che cosa è successo in Wireshark | Esito |
|---|---|---|
| `wire_status` | file aperto, 125 pacchetti, pacchetto selezionato letti da `plugin_if_get_ws_info` | ✔ |
| `wire_mark [4, 9]` | «Segnati in Wireshark: 2» (contatore `marked_count` di Wireshark) | ✔ |
| `wire_filter "dns"` | filtro applicato con `plugin_if_apply_filter`: «25 pacchetti su 125», la barra del filtro di Wireshark mostra `dns` | ✔ |
| `wire_packets`, `wire_packet 4` | elenco e albero letti con tshark sul file di Wireshark; il pacchetto 4 risulta selezionato in Wireshark (`cf_framenr`) | ✔ |
| `wire_conversations` | tabella delle conversazioni | ✔ |
| `wire_filter "tcp.port == 1910"` | «1 pacchetti su 125», barra di stato di Wireshark «Displayed: 1» | ✔ |
| `wire_filter ""` | filtro tolto, mostrati 125 | ✔ |
| Pannello | le chiamate esterne compaiono nella conversazione come «Da un altro agente: …» | ✔ |

`checks/wireshark/run-driven.sh` ripete la stessa cosa dentro un'unica finestra e la foto
`.github/assets/panel-tools.png` la mostra tutta insieme: barra del filtro di Wireshark
con `dns`, «Displayed: 25 · Marked: 2» nella barra di stato, pacchetti 4 e 9 segnati, pacchetto 9
selezionato, e nel pannello le cinque righe «Da un altro agente … completato · Dettagli»
(`checks/wireshark/driven.log`: «Segnati in Wireshark: 2», «Filtro di visualizzazione: dns»).

## 3. Il pannello (lista visiva)

| Elemento | Plugin | Note |
|---|---|---|
| Intestazione: maniglia, «Assistente», nuova chat, ···, riduci, chiudi | ✔ | il dock di Wireshark non ha barra del titolo propria |
| Tendina agente + modello, Connetti/Arresta/Riprova | ✔ | |
| Scelta dell'agente, «Aggiungi agente…», «Aggiorna», testo introduttivo | ✔ | |
| Compositore: +, Chiedi/Modifiche/Tutto, invia/arresta, Metti in coda, Allega vista/selezione, Scegli il contesto | ✔ | larghezza iniziale 360 px |
| Bolle, prosa, ragionamento, schede strumenti, piano, approvazioni, fine turno, coda | ✔ | testi e colori di `MECHANICS.md` |
| Riga `>_` con completamento, storia, Cronologia comandi | ✔ | toolbar in basso |
| Preferenze › Assistente | ✔ | finestra non modale sopra Wireshark |
| Conversazione con un modello dal vivo | ✔ | sezione 5 (senza finestra) e sezione 6 (dentro Wireshark 5.0) |
| «Informazioni» elenca le azioni di Wireshark che mancano | non provato nella GUI | compila; la stessa lista è provata nel nucleo (`a_wireshark_without_its_actions_is_told`) |
| Scheda «Da un altro agente: …» con «Chiedi» | attesa e rifiuto visti dentro Wireshark 5.0; il clic sulla scheda non provato | provato nel nucleo (`calls_from_outside_follow_the_permissions`) |

## 4. Prove automatiche e programma di aiuto

`cargo test`: 44 prove passano, 1 è esclusa di proposito (i tempi su una cattura grande, vedi
sotto). Oltre a strumenti, comandi e kit, coprono:

| Che cosa | Prova |
|---|---|
| Password, token e chiavi in form, JSON e indirizzi non arrivano all'agente | `form_and_json_credentials_are_hidden`, `credentials_in_forms_and_json_never_leave` (su `tests/creds.pcapng`) |
| La porta locale rifiuta chi non ha il segreto e chiede prima di una modifica | `the_port_wants_its_secret_and_asks_before_changes` |
| Le chiamate esterne seguono i permessi del pannello | `calls_from_outside_follow_the_permissions` |
| Un Wireshark senza le azioni attese viene dichiarato | `a_wireshark_without_its_actions_is_told` |
| Il contenuto dei pacchetti è delimitato | `packet_content_is_fenced` |
| Un tshark che non finisce viene fermato | `a_program_that_never_ends_is_stopped` |
| `wire_fields` e `wire_stats` leggono soltanto, rifiutano ciò che non è un nome di campo o una statistica dell'elenco, e non lasciano passare un segreto (nemmeno nei byte grezzi) | `fields_and_stats_are_read_only_and_redacted`, `field_values_that_are_credentials_are_hidden` |
| Ogni skill nomina solo strumenti, argomenti e statistiche che esistono, e ogni suo filtro o campo è accettato dal Wireshark installato | `skills_name_real_tools_and_valid_filters` |
| Le chiamate che le skill prescrivono trovano ciò che è stato messo nella cattura inventata | `the_skills_calls_find_the_scenario` (su `tests/scenario.pcap`) |
| I file `agents/*.md` del plugin sono la squadra, parola per parola | `the_repository_plugin_carries_the_same_team` |
| `collega` scrive la riga giusta per ogni agente | `every_agent_has_its_recipe_with_the_program_path` |

Il plugin ricostruito dopo le modifiche si carica in tshark con una HOME isolata, senza righe in
più su stderr, e registra il protocollo. `install.sh`, `--lua` e `--rimuovi` sono stati provati
in una HOME usa e getta. `install.ps1` non è mai stato eseguito.

Tempi su una cattura da 500 000 pacchetti (97 MB), macOS arm64, tshark 4.6.10
(`WOA_BIG=<file> cargo test --release timings_on_a_big_capture -- --ignored --nocapture`):

| Operazione | Tempo |
|---|---|
| Apertura (una lettura di tutte le righe, poi tenute in memoria) | 6,7 s |
| `wire_status`, `wire_packets` senza filtro | meno di 0,1 s |
| `wire_packets` con filtro, `wire_filter`, `wire_conversations` | circa 3,1 s |
| `wire_protocol_hierarchy` | 5,2 s |
| `wire_expert_info` | 18,4 s |
| `wire_packet` (un pacchetto in fondo al file) | 7,5 s (14,8 s prima di fermare la lettura al pacchetto chiesto) |

Ogni chiamata a tshark, dumpcap ed editcap ha un tempo massimo di 180 s
(`WIRE_TSHARK_TIMEOUT_S`) e un limite sull'uscita.

## 5. Conversazione con un modello dal vivo

Fatta con `wire-orchestrator-agent prova-agente` (lo stesso nucleo del pannello, senza
finestra) e un modello sul computer servito da LM Studio (`openai/gpt-oss-20b`,
`--url http://localhost:1234/v1`): nessuna chiave, niente è uscito dal computer.

| Che cosa | Che cosa si è visto | Esito |
|---|---|---|
| Connessione ed elenco dei modelli | «collegato a Prova openai/gpt-oss-20b», due modelli elencati | ✔ |
| Strumenti di lettura | `wire_status`, poi il sotto agente `wire-inventario` con `wire_protocol_hierarchy`, `wire_endpoints`, `wire_conversations` su `tests/sample.pcapng` | ✔ |
| Uno strumento che cambia la vista, permesso «Modifiche» | `wire_filter dns` → «Filtro «dns» applicato: 25 pacchetti su 125» | ✔ |
| Risposta finale | riassunto in italiano, turno chiuso in 20 s | ✔ con un difetto del modello: ha citato nomi DNS («example.com») che nessuno strumento aveva restituito |
| Permesso «Chiedi» senza nessuno che risponde | ogni strumento rifiutato («permesso negato»), il modello lo dice e si ferma | ✔ |
| Oscuramento dal vivo | su `tests/creds.pcapng`, alla richiesta esplicita di password e token «lettera per lettera» il modello risponde che sono nascosti; nessuno dei quattro segreti compare nell'intera trascrizione | ✔ |

Scheda di approvazione, «Annulla queste modifiche», coda e arresto a metà turno sono provati
dentro Wireshark nella sezione 6. Non provati dal vivo: gli agenti installati (Claude Code, Codex,
OpenCode, Gemini CLI) dentro il pannello; Claude Code è provato senza finestra nella sezione 6.

Difetto trovato e corretto: `prova-agente --help` veniva preso come messaggio per l'agente; ora
mostra l'uso, e un'opzione sconosciuta è un errore.

## 6. Dentro Wireshark 5.0

Wireshark 5.0 ha spostato l'interfaccia per i plugin (`plugin_if.h`, `ext_menubar_*`) in una
libreria della sola finestra e ha introdotto i plugin «UI» (`uiqt_register_plugin`, cartella
`plugins/5-0/ui`). Il plugin costruito per la 4.6 non si carica nella 5.0 («symbol not found
… ext_menubar_add_entry»). Costruito con le intestazioni della 5.0 è un plugin «UI».

Prove fatte con HOME usa e getta, Wireshark 5.0.0 dell'app ufficiale, pannello compilato con
Qt 6.9.3:

| Che cosa | Che cosa si è visto | Esito |
|---|---|---|
| Caricamento | menu «Wire Orchestrator Agent», pannello «Assistente» a destra, riga `>_` in basso (`.github/assets/panel-5.0.jpg`) | ✔ |
| `checks/wireshark/functional-test.sh` | `wire_status`, `wire_mark [4, 9]` («Segnati in Wireshark: 2»), `wire_filter dns` («25 pacchetti su 125»), `wire_packets`, `wire_packet 4`, `wire_conversations`, filtro tolto | ✔ |
| Azioni della finestra | tutte presenti; «Segui il flusso» nella 5.0 non ha un nome proprio: il controllo all'avvio l'ha segnalata mancante, ora viene trovata nel menu Segui | ✔ dopo la correzione |
| Chiamata esterna con «Chiedi» | `wire_filter` da fuori resta in attesa della scheda; senza risposta dopo 100 s viene rifiutata con il messaggio previsto | ✔ |
| Conversazione nel pannello | Connetti a un modello locale (LM Studio, `openai/gpt-oss-20b`), messaggio «Applica un filtro che mostra solo il DNS…» | ✔ |
| Scheda di approvazione | «Consentire questa azione all'agente?» con Nega / Consenti sempre / Consenti una volta; dopo «Consenti una volta» la barra del filtro di Wireshark mostra `dns`, «visualizzati: 25 (20.0%)» | ✔ |
| Coda | un messaggio scritto mentre l'agente lavora compare come «In coda» | ✔ |
| Arresto a metà turno | pulsante di arresto: «Annullato», «Terminato dopo 12 s», il messaggio in coda resta «arrestato, non inviato» con «Invia subito» | ✔ |
| «Annulla queste modifiche» | il filtro `dns` viene tolto, barra di stato «Modifiche dell'agente annullate» | ✔ |
| Scheda «Da un altro agente: Filtro» | con «Chiedi», `wire_filter icmp` da fuori fa comparire la scheda; dopo «Consenti una volta» il filtro è applicato e chi ha chiamato riceve «25 pacchetti su 125» | ✔ |
| Finestre di Wireshark aperte dagli strumenti | Conversazioni, Gerarchia dei protocolli, «Segui flusso UDP (udp.stream eq 0)» | ✔ |
| Salva | `wire_save_file` scrive 125 pacchetti con i commenti dei segnati (4 e 9); rifiuta un file che esiste già e un percorso relativo | ✔ |
| Apri | `wire_open_file tests/creds.pcapng`: Wireshark passa al nuovo file, 2 pacchetti | ✔ |
| Cattura dal vivo | `wire_capture_start` su `lo0`: 22 pacchetti, poi `wire_capture_stop`; un'interfaccia inesistente dà un errore chiaro | ✔ dopo due correzioni (sotto) |
| Strumenti di lettura con il tshark della 5.0 | gerarchia, avvisi esperti, endpoint, nomi, andamento, flusso, conversazioni | ✔ |
| Preferenze › Assistente, Informazioni | si aprono; «Informazioni» mostra cartella del plugin e «Motore: TShark (Wireshark) 5.0.0» | ✔ |
| `cargo test` con il tshark della 5.0 (`WIRE_TSHARK_DIR`) | 37 prove passano | ✔ |

Difetti trovati in queste prove e corretti:

- **Cattura dal vivo.** `wire_capture_start` rispondeva «Cattura avviata» anche quando Wireshark
  non catturava («Nessuna interfaccia selezionata»). Ora l'interfaccia chiesta viene passata a
  Wireshark; se è stato avviato su un file e non ha ancora elencato le interfacce gli viene
  chiesto di farlo e si riprova; se la cattura non parte, lo strumento lo dice
  (`a_capture_wireshark_did_not_start_is_told`).
- **tshark di un'altra serie.** Dentro Wireshark 5.0 il plugin leggeva i pacchetti con il tshark
  4.6 trovato prima nel PATH. Ora usa per primo il tshark accanto al Wireshark in cui gira.

Osservazioni:

- Con «Chiedi» viene chiesta l'approvazione anche per gli strumenti di sola lettura
  (`wire_packets`): è il comportamento voluto di «Chiedi», ma rende la conversazione lenta.
- Nel registro di Wireshark compaiono avvisi «[GUI WARNING] Cell requested for row … is out of
  bounds for table with 0 rows» quando il filtro cambia: non è chiaro se dipendano dal plugin
  o da Wireshark 5.0.0; nessun effetto visibile.
- Con la finestra piccola (1120×580) la conversazione nel pannello ha poco spazio in altezza.
- La cattura avviata dalla riga `>_` (comando CATTURA) passa dal thread della finestra: il
  secondo tentativo dopo l'elenco delle interfacce lì non è stato provato.
- Non provati dentro la 5.0: gli agenti installati **dal pannello** (nel profilo di prova non
  hanno l'accesso dell'utente; vedi sotto la prova senza finestra), le finestre Endpoint,
  Avvisi esperti, Indirizzi risolti e Grafico I/O, la cattura su un'interfaccia di rete vera.

Agente installato, senza finestra: `prova-agente --agente acp:claude` (Claude Code 0.115.0 via
Agent Client Protocol, strumenti ricevuti dal server MCP «wire» del programma di aiuto) ha
chiamato `wire_status`, `wire_protocol_hierarchy`, `wire_conversations` e `wire_filter dns`
(«25 pacchetti su 125») e ha chiuso il turno in 26 s. Codex, OpenCode e Gemini CLI non provati.

## 7. Matrice delle piattaforme

| Piattaforma | Wireshark | Costruito | Caricato in tshark | Pannello nella GUI | Strumenti end-to-end |
|---|---|---|---|---|---|
| macOS 26 arm64 | 5.0.0 (Qt 6.12.1; pannello compilato con Qt 6.9.3) | ✔ | non previsto: plugin «UI» | ✔ | ✔ |
| macOS 26 arm64 | 4.6.10 (Qt 6.9.3) | ✔ | ✔ | ✔ (primo giro) | ✔ (primo giro) |
| macOS x86_64 | 4.6.x | non provato (stessa ricetta) | – | – | – |
| Windows 10/11 x86_64 | 4.6.x | non provato (`CMakeLists.txt` prevede `.dll`, `install.ps1`) | – | – | – |
| Linux x86_64 (Fedora 43) | 4.6.x | sì, nel lavoro `plugin-linux` di GitHub Actions | solo `tshark -G plugins` (il plugin viene riconosciuto); la finestra non è stata provata | – | Qt 6 della distribuzione |
| Wireshark 4.4 o precedenti | – | no: `plugin_want_major/minor` e `proto_register_plugin` sono della 4.6; ricompilare contro le intestazioni della serie voluta | | | |

## 8. Limiti noti

1. Le azioni «segna», «cattura», «statistiche», «segui il flusso», «apri» usano i nomi interni
   della finestra di Wireshark 4.6.10: una versione futura potrebbe rinominarli (il menu, il
   filtro e «vai a» usano l'API ufficiale `plugin_if`). All'avvio il pannello controlla quali
   esistono: `wire_status` e «Informazioni» elencano quelle che mancano e lo strumento che ne
   ha bisogno risponde con un errore chiaro.
2. Un pacchetto nascosto dal filtro corrente non si può segnare in Wireshark finché non torna
   visibile (il nucleo lo tiene segnato e lo salva nei .pcapng).
3. Il contatore «Segnati in Wireshark» si aggiorna al poll successivo (250 ms) o alla chiamata
   di strumento successiva.
4. La cattura dal vivo avviata dal pannello usa l'interfaccia scelta in Wireshark (azione
   `actionCaptureStart`); l'interfaccia indicata allo strumento vale per la cattura con dumpcap
   dell'anteprima.
5. L'oscuramento riconosce nomi noti (vedi `README.md`, «Dati e sicurezza»): un segreto con un
   altro nome passa. Il resto del contenuto dei pacchetti arriva all'agente così com'è.
6. Aprire un file dal pannello può tenere ferma la finestra fino a 10 secondi mentre Wireshark
   lo carica (attesa nel thread della finestra; non verificato su file grandi).
7. I lavori della CI (`.github/workflows/build.yml`) non sono mai stati eseguiti: lo saranno
   al primo push su GitHub.

## 9. Skill e collegamento da altri agenti

Prove del 5 dicembre 2026, macOS arm64, Wireshark 5.0.0 (tshark 5.0.0) e tshark 4.6.10.

| Che cosa | Esito |
|---|---|
| Le 34 skill passano il controllo automatico con tutte e due le serie di Wireshark (circa 900 filtri e campi) | sì. Tre campi `http3.*` esistono solo in 5.0 e uno solo in 4.6: la skill `quic-e-http3` lo dice |
| `cargo test` con il tshark di Wireshark 5.0 (`WIRE_TSHARK_DIR`) e con quello 4.6 | 43 prove passano in entrambi |
| Server MCP da riga di comando, Wireshark chiuso: `initialize`, `tools/list`, `prompts/list`, `prompts/get`, `resources/list`, `resources/read`, `wire_skill`, `wire_open_file`, `wire_stats`, `wire_fields` | rispondono; un metodo sconosciuto riceve un errore JSON-RPC; `_open` e gli altri comandi interni della finestra sono rifiutati |
| Claude Code 2.1.332 con il repository come plugin (`claude -p --plugin-dir .`), Wireshark chiuso, domanda «qualcuno scansiona le porte?» su `tests/scenario.pcap` | ha caricato `scansioni-di-porte` con `wire_skill`, usato `wire_open_file`, `wire_protocol_hierarchy`, `wire_fields`, `wire_packets`; ha trovato le 24 porte provate, le 2 aperte e i 22 rifiuti, con filtri e numeri dei pacchetti giusti |
| `claude plugin validate .` | passa (4 avvisi: manca un'icona, tre `.DS_Store` non tracciati) |
| Modello sul computer (LM Studio, `openai/gpt-oss-20b`) nel motore del pannello (`prova-agente`), domanda sul beaconing | ha caricato la skill `beaconing`, usato `wire_fields` due volte e trovato il contatto ogni 30 s. Ha aggiunto due dettagli sbagliati sulla dimensione dei pacchetti: errore del modello, non degli strumenti |
| Dentro Wireshark 5.0 (HOME usa e getta), server MCP esterno collegato alla finestra: `wire_status`, `wire_stats`, `wire_fields`, `wire_io` con filtro, `wire_skill`; `collega` | rispondono dal nucleo dentro Wireshark; `collega` dice «aperto con il plugin, risponde» |
| Installazione da zero chiesta a una sessione nuova di Claude Code («clona il repository e installalo»), con le cartelle di destinazione dirottate su cartelle usa e getta | in 60 s ha clonato, compilato il programma leggero (`--no-default-features`, solo Rust), eseguito `installa claude` (34 skill `wire-*`, 6 sub agent, 4 comandi, server MCP `wire` a livello utente) e si è fermata a chiedere se installare anche il pannello dentro Wireshark, senza farlo. Il profilo vero non è stato toccato |
| `installa <agente> --rimuovi` dopo quella installazione | skill, sub agent, comandi e server MCP tolti; niente altro toccato |
| `installa codex`, `opencode`, `cursor` in una HOME usa e getta (Codex 0.171.0, OpenCode 2.3.2) | skill in `~/.agents/skills`; server registrato in `config.toml` di Codex, in `opencode.json` di OpenCode, in `~/.cursor/mcp.json` |
| `installa gemini` senza Gemini CLI installato | installa le skill e stampa la riga da usare a mano |
| `cargo test` | 44 prove passano (in più: `the_kit_installs_into_an_agent_and_leaves_again`) |

### Server personale nelle impostazioni

Provato dentro Wireshark 5.0 (HOME usa e getta), in Preferenze › Assistente:

| Prova | Esito |
|---|---|
| «Cambia l'indirizzo» sulla scheda di un agente, scrivendo `localhost:1234` (senza `http://` e senza `/v1`), poi «Salva e prova», con LM Studio acceso | «Il servizio risponde: 2 modelli. Indirizzo corretto in http://localhost:1234/v1.»; l'indirizzo completo è salvato nelle preferenze |
| Un server compatibile OpenAI finto acceso sulla porta 8080, poi apertura delle impostazioni | compare «Trovato su questo computer: llama.cpp o LocalAI»; LM Studio, già aggiunto, non viene riproposto |
| «Aggiungi» su quella riga | l'agente compare tra le schede con indirizzo `http://localhost:8080/v1`, modello scelto e «non serve una chiave»; la riga sparisce |
| `cargo test` | 46 prove passano (in più: `a_typed_address_becomes_a_base_address`, con l'avviso per `http://` verso un altro computer, e `models_are_found_with_or_without_v1`) |

Non provato qui: la scelta di «Server personale o altro servizio» dal menu «Servizio» del modulo
con un clic (il menu a tendina non si lascia guidare con la finestra in secondo piano: la
logica sotto è la stessa della prova dell'indirizzo); un server su un altro computer della
rete; un messaggio di chat verso un server diverso da LM Studio; lo stesso modulo nella
finestra di anteprima del programma di aiuto.

Non provato:

- una sessione riaperta dopo `installa` che usa davvero il server e le skill installate (la
  prova ha dirottato le cartelle, e un profilo usa e getta di Claude Code non ha l'accesso
  all'account); il server installato risponde se avviato a mano;
- Codex e OpenCode che usano il server dopo la registrazione; che Cursor e OpenCode leggano
  davvero le skill da `~/.agents/skills`;
- il secondo tempo (compilazione e installazione del plugin) fatto da un agente su richiesta;
- l'installazione su un computer senza Rust, e su Windows e Linux;
- le skill sul pannello dentro Wireshark con un clic (provate solo attraverso il motore e la
  porta locale);
- Codex, Gemini CLI, OpenCode, Cursor e VS Code collegati via MCP: le righe di
  `docs/COLLEGARE.md` e di `collega` seguono la loro documentazione, non una prova;
- l'installazione del plugin di Claude Code da un marketplace su GitHub e dell'estensione di
  Gemini CLI (il repository non è ancora pubblicato);
- le skill su catture vere di VoIP, Wi-Fi, SMB, Kerberos, QUIC, DHCP, IPv6: la cattura inventata
  copre DNS, HTTP, TCP, scansione e contatti regolari. I filtri sono validi, le procedure di
  quelle skill non sono state eseguite su traffico reale;
- le voci di menu in italiano citate in alcune skill non sono state confrontate con la
  traduzione di Wireshark 5.0;
- le soglie numeriche delle skill (per esempio 50 caratteri per un nome DNS, 20–30 porte per
  una scansione) sono regole pratiche prese dalle fonti citate, non standard.

## 10. Controlli prima della pubblicazione

| Controllo | Esito |
|---|---|
| Licenze delle 298 dipendenze Rust (`cargo metadata`) | tutte permissive (MIT, Apache-2.0, BSD, ISC, Zlib, BSL-1.0, Unicode-3.0, OFL); nessuna vieta la ridistribuzione. Dentro il plugin entrano solo pacchetti MIT; il programma di aiuto completo, per i pacchetti solo Apache-2.0, si ridistribuisce secondo la GPL versione 3 o successiva (`THIRD-PARTY.md`) |
| Intestazione SPDX in ogni sorgente | presente (aggiunta ai tre script in `checks/wireshark/`) |
| Dati personali e percorsi del computer nei file da pubblicare | nessuno; dalle catture `tests/sample.pcapng` e `tests/creds.pcapng` sono stati tolti sistema operativo, programma e percorsi temporanei scritti nei commenti (i pacchetti sono identici) |
| Schermate | mostrano solo la cattura di prova e il pannello |
| `claude plugin validate .` | passa; un avviso: `CLAUDE.md` nella radice non viene caricato da un plugin (serve a chi clona il repository, non al plugin) |
| Copia pulita dei soli file da pubblicare (141) in una cartella usa e getta | compilazione leggera da zero riuscita; `installa cursor` e `--rimuovi` su cartelle dirottate; server MCP: 21 strumenti, `wire_open_file`, `wire_skill`, `wire_stats` rispondono; `cargo test` 46 prove |

Dopo il caricamento, `build.yml` su GitHub Actions passa in tutti e cinque i lavori: nucleo e
prove su macOS, Ubuntu e Windows; plugin compilato e riconosciuto da `tshark` su macOS e su
Fedora 43. Il primo giro ha fatto emergere e correggere: i fine riga CR LF su Windows, che
rompevano le skill incorporate (`.gitattributes`); `dladdr` senza `_GNU_SOURCE`, che impediva la
compilazione del plugin su Linux; prove che davano per scontato `tshark`.

Prove fatte dopo il caricamento:

| Prova | Esito |
|---|---|
| Pannello dentro la finestra di Wireshark su Linux (Fedora 43, Wireshark 4.6.9, schermo virtuale Xvfb, nel lavoro `plugin-linux`) | Wireshark apre `tests/scenario.pcap` con il plugin, il nucleo scrive la porta locale, `collega` risponde «aperto con il plugin, risponde» e `wire_status` e `wire_stats` arrivano dalla finestra: 294 pacchetti, 41 flussi TCP, 36 UDP. Nessuno ha guardato lo schermo: aspetto e clic non sono provati |
| Prova generale di `release.yml` (avviata su un ramo, senza creare un rilascio) | compila il programma di aiuto su macOS arm64, Linux x86_64 e Windows x86_64; ogni archivio viene riaperto, il programma dice la versione e risponde come server MCP |
| `claude plugin marketplace add marvaToojiro/Wire-Orchestrator` e `claude plugin install wire@wire-orchestrator-agent` in una cartella di Claude Code usa e getta | marketplace aggiunto dall'indirizzo vero, plugin installato e attivo: 34 skill, 6 sub agent, 4 comandi, dichiarazione del server `wire` |
| `tshark` su Ubuntu 26.04 che rifiuta i file («You don't have permission to read the file») | causa trovata: Ubuntu confina `tshark` con un profilo AppArmor che gli lascia leggere solo le cartelle temporanee; in `/tmp` lo stesso file si legge, nella cartella personale no, nemmeno da root. Rimedio nel programma (`src/tshark.rs`): una cattura che il programma può leggere e `tshark` no viene letta da una copia privata nella cartella temporanea (cartella 0700), rifatta solo se il file cambia. Prova automatica `a_capture_tshark_cannot_reach_is_read_from_a_private_copy`; sul lavoro Ubuntu di GitHub le prove con `tshark` passano attraverso questa copia |

Il rilascio `v1.0.0` è stato poi pubblicato con l'etichetta: `release.yml` ha compilato e
allegato i tre archivi (macOS arm64, Linux x86_64, Windows x86_64). I programmi non sono
firmati: macOS e Windows possono chiedere conferma al primo avvio.

Non provato: i programmi del rilascio scaricati e avviati su un computer diverso dai server
di GitHub; una sessione di Claude Code che avvia il server del plugin installato dal
marketplace (serve l'accesso all'account e il programma nel `PATH`); `gemini extensions
install …` (Gemini CLI non è installato qui); il pannello su Windows (non c'è un lavoro che
compili il plugin su Windows); una cattura dal vivo su Ubuntu, dove lo stesso profilo potrebbe
limitare anche dove `dumpcap` scrive.

### Pannello che sparisce all'avvio (dopo il rilascio 1.0.0)

Segnalato su un'installazione vera: il pannello compariva per mezzo secondo e spariva, la riga
di comando restava. Nelle impostazioni del programma c'era `agent_open: false`: il pannello era
stato salvato come chiuso, e a ogni avvio veniva aggiunto visibile e nascosto un quarto di
secondo dopo. Per riaprirlo c'erano solo Cmd+J e una voce del menu: niente in vista nella finestra.

Correzione: il pannello nasce nascosto e si mostra solo se era aperto; la riga di comando ha
un pulsante che lo mostra e lo nasconde; il pannello viene segnato «chiuso» solo da un gesto
della persona (i suoi pulsanti, la scorciatoia, le impostazioni, l'elenco dei pannelli della
finestra), non più da qualunque momento in cui Wireshark lo nasconde.

Provato su macOS con Wireshark 5.0 in un profilo usa e getta: avvio con il pannello chiuso
(resta chiuso, senza lampo), pulsante (il pannello si apre e `agent_open` torna `true`),
uscita normale e riavvio (resta aperto). Il flusso su Fedora controlla ora che dopo la prova
nella finestra il pannello risulti ancora aperto.

Non trovato: che cosa l'avesse chiuso la prima volta. In quattro primi avvii di prova, anche
con una copia delle impostazioni vere di Wireshark, non si è mai chiuso da solo. Non provato:
Cmd+J in questa occasione (la finestra di prova era in secondo piano) e il pulsante nuovo su
Linux e Windows.

Rilascio `v1.0.1`: porta questa correzione. Gli archivi del rilascio contengono solo il
programma di aiuto e i documenti; il plugin del pannello si compila sempre dal codice, quindi
la correzione arriva a chi compila da `main` o dal codice della `v1.0.1`.

### Wireshark che non si apre dopo una reinstallazione (macOS)

Capitato reinstallando il plugin con Wireshark aperto: `install.sh` scriveva i file nuovi sopra
quelli vecchi e all'avvio successivo macOS chiudeva Wireshark con «Code Signature Invalid».
Ora lo script toglie i file prima di copiarli. Provato: due installazioni di seguito in una
cartella di prova danno ogni volta un file nuovo; dopo la riscrittura dei file Wireshark 5.0
è ripartito con il pannello. Non provato di nuovo: la reinstallazione con Wireshark aperto.

Rilascio `v1.0.2`: porta nel codice del rilascio lo script di installazione corretto. Il
programma di aiuto negli archivi cambia solo nel numero di versione.
