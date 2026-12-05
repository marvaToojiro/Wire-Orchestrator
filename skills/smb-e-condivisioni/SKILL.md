---
name: smb-e-condivisioni
description: "Analizza il funzionamento delle condivisioni di file Windows (SMB2/SMB3) nella cattura. Usala quando la persona dice «non riesco ad aprire la cartella di rete», «accesso negato alla condivisione», «il file risulta in uso», «la copia sul server è lenta», «che versione di SMB usano?»."
---

## Quando usarla
Quando il traffico va alla porta 445 e la domanda è perché una condivisione non si apre, dà errore o è lenta.
Non serve per cercare attacchi o movimenti laterali (c'è una skill di sicurezza apposta), né per leggere il contenuto dei file.

## Procedura
1. `wire_protocol_hierarchy` e `wire_conversations {layer: "tcp"}`: trova le connessioni verso la porta 445. Se ci sono SYN senza risposta o RST subito, il problema è prima di SMB (rete o firewall): fermati lì.
2. Negoziazione: `wire_fields {fields: ["ip.src", "ip.dst", "smb2.dialect", "smb2.sec_mode.sign_required", "smb2.capabilities.encryption"], filter: "smb2.cmd == 0"}`. Nella risposta `smb2.dialect` è la versione scelta: 0x0202, 0x0210, 0x0300, 0x0302, 0x0311. Nella richiesta c'è l'elenco offerto dal client.
3. Accesso: `wire_packets {filter: "smb2.cmd == 1"}`. Con NTLM è normale vedere prima una risposta STATUS_MORE_PROCESSING_REQUIRED e poi quella finale. Con `wire_fields {fields: ["smb2.acct", "smb2.domain", "smb2.host", "smb2.nt_status"], filter: "smb2.cmd == 1"}` leggi chi entra e con che esito.
4. Condivisione: `wire_fields {fields: ["smb2.tree", "smb2.share_type", "smb2.nt_status", "smb2.share_flags.encrypt_data"], filter: "smb2.cmd == 3"}`. `smb2.tree` è il percorso `\\server\condivisione` chiesto.
5. Errori veri: `wire_fields {fields: ["smb2.cmd", "smb2.nt_status", "smb2.filename"], filter: "smb2.flags.response == 1 && smb2.nt_status != 0 && smb2.nt_status != 0x00000103 && smb2.nt_status != 0xc0000016 && smb2.nt_status != 0x80000006", group: true}`. Per ogni errore importante apri la risposta con `wire_packet` e risali alla richiesta (campo `smb2.response_to`) per vedere file e tipo di accesso chiesto.
6. Tempi per comando: `wire_stats {kind: "smb2"}`. Per ogni comando guarda numero di chiamate, tempo minimo, massimo e medio. Ignora Notify e, in parte, Ioctl: aspettano eventi.
7. Risposte lente: `wire_fields {fields: ["smb2.cmd", "smb2.time", "smb2.filename", "smb2.read_length", "smb2.write_length"], filter: "smb2.time > 0.5 && smb2.cmd != 15"}`. Adatta la soglia: in rete locale il normale è di pochi millisecondi.
8. Dimensione dei blocchi: `wire_fields {fields: ["smb2.read_length"], filter: "smb2.cmd == 8 && smb2.flags.response == 0", group: true}` (e `smb2.write_length` con `smb2.cmd == 9`). Blocchi piccoli (pochi KB) = moltissimi scambi = copia lenta se la rete ha latenza.
9. Rete sotto SMB: `wire_expert_info` e `wire_packets {filter: "tcp.port == 445 && (tcp.analysis.retransmission || tcp.analysis.zero_window)"}`. Ritrasmissioni = perdita di pacchetti; finestra zero = chi riceve non riesce a smaltire (disco o applicazione lenti).
10. Cifratura: `wire_packets {filter: "smb2.header.transform.flags.encrypted == 1", limit: 5}`. Se ci sono, da lì in poi comandi, nomi ed errori non si vedono. Segna con `wire_mark` l'errore decisivo o la prima risposta lenta.

## Filtri e campi
- `smb2`, `tcp.port == 445` — tutto SMB2/3. `smb` — SMB1 (vecchio; all'inizio può comparire un solo Negotiate SMB1, è normale).
- `smb2.cmd == 0` negoziazione, `smb2.cmd == 1` session setup, `smb2.cmd == 3` tree connect, `smb2.cmd == 5` create (apertura), `smb2.cmd == 6` close.
- `smb2.cmd == 8` read, `smb2.cmd == 9` write, `smb2.cmd == 14` find (elenco cartella), `smb2.cmd == 15` notify, `smb2.cmd == 16` getinfo.
- `smb2.flags.response == 1` — solo risposte. `smb2.nt_status != 0` — risposte non riuscite.
- `smb2.nt_status == 0xc0000022` accesso negato; `smb2.nt_status == 0xc0000034` nome non trovato; `smb2.nt_status == 0xc000003a` percorso non trovato.
- `smb2.nt_status == 0xc0000043` violazione di condivisione; `smb2.nt_status == 0xc000006d` accesso fallito; `smb2.nt_status == 0xc00000cc` condivisione inesistente.
- `smb2.time`, `smb2.response_to`, `smb2.response_in` — tempo tra richiesta e risposta, e collegamento tra le due.
- `smb2.filename`, `smb2.tree`, `smb2.fid`, `smb2.sesid`, `smb2.tid`, `smb2.msg_id` — che cosa, su quale sessione e condivisione.
- `smb2.create.disposition`, `smb2.create.action`, `smb2.create.oplock` — come si apre il file e che cosa è successo.
- `smb2.read_length`, `smb2.write_length`, `smb2.file_offset`, `smb2.max_read_size`, `smb2.max_write_size` — dimensione dei blocchi e limiti negoziati.
- `smb2.flags.signature == 1`, `smb2.sec_mode.sign_required`, `smb2.sec_mode.sign_enabled` — firma dei messaggi.
- `smb2.ses_flags.encrypt`, `smb2.share_flags.encrypt_data`, `smb2.negotiate_context.cipher_id`, `smb2.header.transform.flags.encrypted == 1` — cifratura chiesta e in uso.
- `smb2.ses_flags.guest == 1` — sessione entrata come ospite.

## Come leggere i risultati
- Accesso negato sul tree connect: mancano i permessi sulla condivisione. Sul create: mancano i permessi sul file o la cartella (o è chiesto un accesso più ampio del necessario).
- Condivisione inesistente (0xc00000cc): nome sbagliato o condivisione rimossa. Controlla `smb2.tree`.
- Violazione di condivisione: il file è già aperto da un altro in modo incompatibile. Cerca gli altri create sullo stesso `smb2.filename`.
- Accesso fallito nel session setup: credenziali sbagliate o account bloccato. Se si usa Kerberos, guarda gli errori sulla porta 88 subito prima.
- Lento con `smb2.time` alto su read/write e TCP pulito: è il server (disco). `smb2.time` basso ma lunghe pause tra risposta e richiesta successiva: è il client o l'applicazione. Ritrasmissioni o latenza alta: è la rete.
- Molti file piccoli sono sempre più lenti di un file grande: ogni file costa create, getinfo, close.
- La firma lascia tutto leggibile. La cifratura SMB3 nasconde tutto dopo il session setup: restano indirizzi, id di sessione, dimensioni e tempi dei messaggi.

## Falsi positivi e limiti
- Stati non di errore: STATUS_PENDING (0x103, risposta provvisoria), STATUS_MORE_PROCESSING_REQUIRED (accesso in più passi), STATUS_NO_MORE_FILES (fine elenco), STATUS_BUFFER_OVERFLOW (0x80000005, dati parziali).
- «Nome non trovato» è frequentissimo e innocuo: Windows cerca `desktop.ini`, miniature, file che non esistono.
- La somma dei tempi può superare la durata della cattura: SMB2 manda più richieste in parallelo.
- Senza l'inizio della connessione non si vedono dialetto, utente e nome della condivisione.
- Per decifrare serve la chiave di sessione, che la persona inserisce in Preferenze › Protocolli › SMB2; l'agente non può farlo e non deve chiederla in chat.
- Catturando sul client i tempi includono la rete; sul server solo l'elaborazione. Il confronto tra i due punti dice quanto pesa la rete.

## Fonti
- https://learn.microsoft.com/en-us/troubleshoot/windows-server/networking/negotiate-session-setup-tree-connect-fails — che cosa guardare quando falliscono negoziazione, sessione, tree connect
- https://techcommunity.microsoft.com/blog/coreinfrastructureandsecurityblog/introduction-to-network-trace-analysis-5-smb-sounds-good-to-me/4180024 — ordine dell'analisi, stati innocui, peso dei file piccoli
- https://wiki.wireshark.org/SMB2 — codici dei comandi, dialetti, firma
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatSRT.html — statistica dei tempi di risposta per comando
- https://ask.wireshark.org/questions/56304/how-can-smb2-srt-sum-be-higher-than-the-whole-capture — richieste in parallelo e somma dei tempi
- https://sharkfest.wireshark.org/retrospective/sfeu/presentations16eu/19.pdf — soglia sui tempi, Notify da ignorare
- https://www.snia.org/sites/default/files/SDCEMEA/2019/SMB3seminar/Aptel-New_SMB3_features_in_Wireshark.pdf — decifratura SMB3 con chiave di sessione
