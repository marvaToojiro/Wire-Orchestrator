# Il progetto del pannello

Come è fatto l'agente di Wire Orchestrator Agent: il pannello «Assistente», la conversazione, i
motori, gli strumenti, i permessi, la riga di comando, le preferenze e lo stile. I valori esatti
sono in `MECHANICS.md`.

## 1. Pannello («Assistente»)

Intestazione: maniglia, titolo «Assistente», icona nuova chat, separatore, «···», riduci, chiudi.
Poi la riga con la tendina dell'agente e, quando l'agente risponde, quella del modello; sotto
**Connetti** / **Arresta** / **Riprova**. Il corpo è la conversazione; in una chat nuova è la scelta
dell'agente (elenco, «Aggiungi agente…», «Aggiorna») e il testo introduttivo. In fondo il
compositore: casella del messaggio, «+» (allega file), tendina permessi «Chiedi | Modifiche |
Tutto», pulsante rotondo invia/arresta, «Metti in coda» mentre lavora, «Allega vista», «Allega
selezione», «Scegli il contesto» (pacchetti segnati, filtro applicato, flusso del pacchetto
selezionato), contatore «N modifiche» durante il turno.

## 2. Elementi della conversazione

Bolla della persona (con i chip del contesto allegato, «Copia messaggio», «12 s fa»), prosa
dell'agente in Markdown ridotto (titoli, elenchi, **grassetto**, `codice`, blocchi), «Ragionamento»
ripiegabile, righe degli strumenti raggruppate in una scheda (cerchio vuoto / arco che gira / segno
verde / × rossa, riepilogo, «completato|fallito|in corso», «Dettagli» con argomenti e risultato),
scheda «Piano» con i passi, scheda di approvazione (scudo, «Consentire questa azione all'agente?»,
Nega / Consenti sempre / Consenti una volta), fine turno («Modifiche: N, un solo passo di
annullamento», «Annulla queste modifiche», «Risposto in 21 s · costo»), messaggi in coda
(«In coda», Modifica, ×, «Invia subito»).

## 3. Motori

1. **Servizio con chiave** (`api`): HTTP via curl, protocollo Anthropic Messages o compatibile
   OpenAI (chat). Preset: Anthropic (claude-sonnet-5-5), OpenAI, OpenRouter, Mistral, Google
   Gemini, DeepSeek, LM Studio (localhost:1234), Ollama (localhost:11434), «Server personale o
   altro servizio (compatibile OpenAI)»: un server di modelli proprio, su questo computer o su
   un altro, senza chiave se non serve. L'indirizzo si scrive anche senza `http://` e senza
   `/v1`: «Prova» lo completa e tiene quello che risponde; si cambia poi dalla scheda
   dell'agente («Cambia l'indirizzo»). All'apertura delle impostazioni vengono cercati sul
   computer i server più comuni (LM Studio, Ollama, llama.cpp o LocalAI, vLLM, Jan,
   text-generation-webui, KoboldCpp) alle loro porte abituali. Chiavi nel portachiavi di macOS o da variabili d'ambiente. Ciclo orchestratore con
   strumenti, `squadra` (delega a un sotto agente) e `piano`.
2. **Agente installato** (`acp`): Agent Client Protocol (JSON-RPC su stdio) con Claude Code
   (`npx @agentclientprotocol/claude-agent-acp`), Codex (`@agentclientprotocol/codex-acp`),
   OpenCode (`opencode acp`), Gemini CLI (`gemini --experimental-acp`). Gli strumenti del
   programma arrivano all'agente come server MCP «wire» che parla con la finestra
   su una porta locale.

## 4. Strumenti (18) e kit

`status, interfaces, capture_start, capture_stop, wait, open_file, save_file, filter, packets,
packet, follow_stream, conversations, endpoints, protocol_hierarchy, expert_info, names, io,
fields, stats, skill, mark`
(tutti con il prefisso `wire_`). Kit: sei sotto agenti di sola lettura (inventario,
dns, web-tls, prestazioni, anomalie, relatore), 34 skill di analisi (cartella `skills/`),
quattro comandi (/riassunto, /problemi, /controllo-difensivo, /resoconto);
i sotto agenti possono usare solo i tredici strumenti di sola lettura.

## 5. Permessi, annullamento, coda

Permessi `chiedi | modifiche | tutto`: con «chiedi» ogni strumento che cambia la finestra
chiede (Nega / Consenti sempre / Consenti una volta); «Consenti sempre» finisce in Preferenze ›
Sempre consentito. Prima di ogni messaggio il programma fotografa la finestra (file o cattura,
filtro, segni e commenti, selezione) e «Annulla queste modifiche» la rimette com'era in un passo.
I messaggi scritti mentre l'agente lavora vanno in coda (Invio) o interrompono e partono subito
(⌘Invio).

## 6. Riga di comando

`>_` sotto i pacchetti. Comandi: AIUTO, AGENTE, APRI, CATTURA, FERMA, FILTRO, VAI, SEGNA, SALVA,
USA, PERMESSI, NUOVA, PULISCI, STOP; tutto il resto (o «? domanda») va all'agente. Completamento
della prima parola (Tab, frecce), storia delle righe digitate, «Cronologia comandi» sopra la riga
con la stessa conversazione del pannello, puntino blu quando c'è qualcosa di non visto.

## 7. Preferenze › Assistente

Intestazione (Preferenze, cerca, ×), barra laterale (ESTENDI › Assistente), pagina con
«Controlli dell'assistente» (Mostra l'assistente, Ripiega il ragionamento), «Autorizzazioni» (tre
schede), «Sempre consentito», «Agenti» (schede con Predefinito / Prova / Rimuovi, modello, chiave;
agenti installati; «Aggiungi agente…» con servizio, nome, indirizzo, protocollo, chiave, modello,
Prova/Aggiungi), «Wireshark» (percorso di tshark), «Avanzate» (passi per turno, istruzioni in
più, registro). Piè di pagina: Ripristina i valori predefiniti della pagina, Applica, Annulla, OK.

## 8. Stile

Tavolozza della chat: sfondo #1e2128, scheda #272b34, bordo #3f4552, campo #1c1f26, testo
#dee2e8, attenuato #b4bbc8, accento #3a88ee, accento morbido #2a466e, riuscito #8fdb9a, errore
#f06460. Carattere IBM Plex Sans (400/500/600), Plex Mono per codice e argomenti; etichette
12,5 pt, messaggi 13 pt, didascalie 11,5 pt. Riga di comando: tela #22282f, barra #363f4d con
bordo #555f70, prompt `>_` in mono. (vedi MECHANICS.md)

## 9. Scelte

I pacchetti non vengono letti da codice proprio: lo fa tshark, il motore di Wireshark stesso, così
i risultati coincidono con quello che la persona vede nella finestra.
