# Problemi frequenti

Se il tuo caso non è qui, apri una segnalazione con la versione di Wireshark, il sistema
operativo e l'agente che usi. Non allegare catture con dati di altre persone.

## Il server `wire` non compare nella sessione

- Dopo `installa` la sessione va chiusa e riaperta.
- `wire-orchestrator-agent collega <agente>` dice dove si trova il programma, se trova `tshark`
  e stampa la riga per registrare il server a mano.
- Se usi il repository come plugin di Claude Code o come estensione di Gemini CLI, il server
  viene avviato con il nome `wire-orchestrator-agent`: il programma deve essere nel `PATH`.
  Con `installa <agente>` non serve, perché registra il percorso completo.

## «tshark non trovato»

Gli strumenti leggono le catture con il `tshark` di Wireshark. Installa Wireshark, oppure
indica il percorso in Preferenze › Assistente › Wireshark.

## Ubuntu: «You don't have permission to read the file»

Ubuntu confina `tshark` con un profilo AppArmor che gli lascia leggere solo le cartelle
temporanee. Il programma se ne accorge e legge la cattura da una copia privata in `/tmp`
(cartella accessibile solo al tuo utente): non devi fare niente. Se usi `tshark` a mano, copia
prima il file in `/tmp`.

## Il pannello non compare in Wireshark

- Il plugin va costruito con le intestazioni della stessa serie di Wireshark che usi (5.0 o
  4.6): un plugin di un'altra serie viene ignorato.
- Controlla la cartella: `~/.local/lib/wireshark/plugins/5-0/ui` per la 5.0,
  `…/4-6/epan` per la 4.6. In Wireshark: Aiuto › Informazioni › Plugin.
- Se vedi la riga di comando in basso ma non il pannello, il pannello è chiuso: clicca la
  stella a destra nella riga di comando. Si apre anche con ⌘J / Ctrl+J e dal menu Wire
  Orchestrator Agent.

## Il pannello compare un attimo e poi sparisce

Il pannello è stato chiuso e Wireshark lo ricorda da un avvio all'altro. Per riaprirlo clicca la
stella a destra nella riga di comando in basso (è colorata quando il pannello è chiuso);
funzionano anche Cmd+J (Ctrl+J su Linux e Windows) e il menu Wire Orchestrator Agent. Da quando c'è quel pulsante il pannello chiuso non lampeggia più all'avvio, e solo
tu puoi chiuderlo: se Wireshark lo nasconde per conto suo, torna da solo.

## macOS: dopo aver reinstallato il plugin Wireshark non si apre

Succedeva reinstallando il plugin con Wireshark aperto, fino alla 1.0.1: i file nuovi venivano
scritti sopra quelli vecchi e macOS chiudeva Wireshark all'avvio («Code Signature Invalid» nel
rapporto dell'arresto). Rimedio: `./install.sh --rimuovi`, poi di nuovo `./install.sh`. Lo
script di adesso toglie i file vecchi prima di copiare i nuovi.

## Un server di modelli personale non risponde

- In Preferenze › Assistente premi «Prova» sulla scheda dell'agente: il messaggio dice se il
  servizio risponde e quanti modelli elenca.
- L'indirizzo deve essere quello di un servizio compatibile OpenAI (di solito finisce con
  `/v1`); «Prova» lo completa da solo quando può.
- Un server acceso dopo l'apertura delle impostazioni viene trovato riaprendole.

## Un filtro o uno strumento chiede conferma ogni volta

È il permesso «Chiedi». Si cambia dal compositore della chat o in Preferenze › Assistente ›
Autorizzazioni; «Consenti sempre» vale per il singolo strumento.

## L'agente riporta «[nascosto]»

È l'oscuramento dei segreti: password, token e cookie non arrivano al modello. Non è un errore.
