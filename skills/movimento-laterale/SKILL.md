---
name: movimento-laterale
description: "Cerca in una cattura i segni di movimento laterale in una rete Windows: SMB verso condivisioni amministrative, creazione remota di servizi (PsExec e simili), DCE/RPC, anomalie Kerberos e NTLM, RDP e WinRM tra postazioni. Usala quando chiedono «si sono spostati su altre macchine?», «questo PC ha attaccato gli altri?», «c'è PsExec o Kerberoasting?»."
---

## Quando usarla
Dopo un sospetto di compromissione, per capire se un host interno ha raggiunto altri host con strumenti di amministrazione. Il segnale più semplice è una postazione che parla SMB, RPC, RDP o WinRM con un'altra postazione. Non serve per il traffico verso Internet (vedi `beaconing` ed `esfiltrazione-dati`). Voci MITRE ATT&CK: T1021.001 (RDP), T1021.002 (condivisioni SMB), T1021.003 (DCOM), T1021.006 (WinRM), T1569.002 (esecuzione tramite servizio), T1053.005 (attività pianificata), T1047 (WMI), T1570 (trasferimento di strumenti), T1558.003 e .004 (Kerberoasting, AS-REP roasting), T1550.002 (pass the hash), T1003.006 (DCSync).

## Procedura
1. Chiedi o ricava quali indirizzi sono server (controller di dominio, file server) e quali postazioni. `wire_stats {kind: "kerberos"}` e `wire_endpoints {layer: "ip"}` aiutano: il controller di dominio è chi riceve Kerberos e LDAP da tutti.
2. Mappa chi apre connessioni di amministrazione: `wire_fields {fields: ["ip.src","ip.dst","tcp.dstport"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0 && tcp.dstport in {135, 139, 445, 3389, 5985, 5986}", group: true}`. Segna le coppie postazione → postazione e le sorgenti che toccano molti host.
3. Condivisioni: `wire_fields {fields: ["ip.src","ip.dst","smb2.tree"], filter: "smb2.cmd == 3 && smb2.flags.response == 0", group: true}`. `ADMIN$` e `C$` verso una postazione sono rari nell'uso normale; `IPC$` da solo è comune.
4. File e named pipe: `wire_fields {fields: ["ip.src","ip.dst","smb2.filename"], filter: "smb2.cmd == 5 && smb2.flags.response == 0", group: true}`. Cerca eseguibili scritti (`.exe`, `.dll`, `.bat`, `.ps1`) e le pipe `svcctl` (gestione servizi), `atsvc` (attività pianificate), `winreg` (registro remoto), `samr`, `lsarpc`. Nomi come `PSEXESVC` o pipe che finiscono in `-stdin`, `-stdout`, `-stderr` indicano PsExec.
5. Operazioni RPC: `wire_fields {fields: ["ip.src","ip.dst","svcctl.opnum"], filter: "svcctl", group: true}`. 12 e 24 = crea servizio, 19 e 31 = avvia servizio, 2 = elimina. La sequenza scrittura in `ADMIN$` → crea → avvia → elimina è la firma dell'esecuzione remota tramite servizio. Guarda anche `atsvc`, `winreg`, `drsuapi.opnum == 3` (replica della directory: lecita solo tra controller di dominio).
6. Kerberos: `wire_fields {fields: ["ip.src","kerberos.CNameString","kerberos.SNameString","kerberos.etype"], filter: "kerberos.msg_type == 13", group: true}`. Un solo host che in poco tempo ottiene ticket per molti servizi diversi, con cifratura 23 (RC4) dove il resto usa 17 o 18 (AES), fa pensare a Kerberoasting. Poi `wire_fields {fields: ["ip.dst","kerberos.error_code","kerberos.CNameString"], filter: "kerberos.msg_type == 30", group: true}` per gli errori.
7. NTLM e accessi falliti: `wire_fields {fields: ["ip.src","ip.dst","ntlmssp.auth.domain","ntlmssp.auth.username","ntlmssp.auth.hostname"], filter: "ntlmssp.messagetype == 0x00000003", group: true}` e `wire_packets {filter: "smb2.nt_status == 0xc000006d"}`. Molti utenti provati dallo stesso host = tentativi di password; lo stesso utente verso molti host = riuso di credenziali.
8. RDP e WinRM: `wire_conversations {layer: "tcp"}` dopo `wire_filter` su `tcp.port == 3389 || tcp.port == 5985 || tcp.port == 5986`. Guarda sorgente, durata e byte; `rdp.rt_cookie` mostra il nome utente annunciato all'inizio; per WinRM `http.request.uri contains "/wsman"`.
9. Metti gli eventi in ordine di tempo per ogni sorgente (`wire_packets` con il filtro della coppia) e costruisci la catena: da dove, verso dove, con quale account, con quale mezzo.
10. `wire_mark` sui pacchetti chiave (connessione alla condivisione, creazione del file, crea/avvia servizio, ticket anomalo). Riporta account e nomi host, mai hash o risposte di autenticazione.

## Filtri e campi
- `smb2.cmd == 3`, `smb2.tree` — connessione a una condivisione e suo nome.
- `smb2.cmd == 5`, `smb2.filename` — apertura o creazione di file e pipe; `smb2.cmd == 9` scrittura.
- `smb2.cmd == 1`, `smb2.nt_status` — apertura di sessione ed esito (`0xc000006d` accesso fallito, `0xc0000022` accesso negato).
- `dcerpc.cn_bind_to_uuid` — interfaccia RPC richiesta; `367abb81-9844-35f1-ad32-98f038001003` è la gestione servizi.
- `svcctl.opnum`, `atsvc`, `winreg`, `samr`, `lsarpc`, `srvsvc`, `drsuapi` — interfacce RPC riconosciute da Wireshark.
- `kerberos.msg_type` — 10 AS-REQ, 11 AS-REP, 12 TGS-REQ, 13 TGS-REP, 30 errore.
- `kerberos.CNameString`, `kerberos.SNameString`, `kerberos.etype`, `kerberos.error_code`, `kerberos.padata_type` — chi chiede, per quale servizio, con quale cifratura, con quale esito.
- `ntlmssp.auth.username`, `ntlmssp.auth.domain`, `ntlmssp.auth.hostname` — identità nell'autenticazione NTLM.
- `rdp.rt_cookie`, `rdp.neg_type`, `tcp.port == 3389` — avvio di una sessione RDP.
- `smb.cmd`, `smb.path`, `smb.file` — gli equivalenti per SMB1, che già da solo va segnalato.

## Come leggere i risultati
- Errori Kerberos: 25 (serve la pre-autenticazione) è normale al primo tentativo. 24 ripetuto = password sbagliate; 6 su molti nomi = ricerca di utenti esistenti; 18 = account bloccato; 14 = cifratura non supportata.
- `kerberos.etype` compare in più punti: nella richiesta è l'elenco di ciò che il client accetta, e 23 lì è comune. Conta la cifratura del ticket nella risposta.
- Un AS-REP ottenuto senza che la richiesta porti `kerberos.padata_type == 2` indica un account senza pre-autenticazione: è il bersaglio dell'AS-REP roasting.
- Dalla rete un «pass the hash» è uguale a un normale accesso NTLM: si può dire solo chi, da dove e verso dove, non come ha avuto la credenziale.
- Più mezzi usati dalla stessa sorgente in pochi minuti, verso host in sequenza, pesano più di un singolo evento.

## Falsi positivi e limiti
- Amministratori, distribuzione software, inventario, backup, antivirus e scanner di vulnerabilità usano `ADMIN$`, `svcctl` e PsExec legittimamente. Chiedi se sorgente e account sono previsti.
- Sistemi vecchi e alcuni apparati usano ancora RC4 o NTLM: confronta con il resto della cattura.
- SMB 3 cifrato nasconde nomi di condivisioni, file e pipe dopo l'apertura di sessione; RDP e WinRM sono cifrati: restano chi, quando, quanto.
- Nomi di servizio e pipe si possono cambiare: l'assenza di `PSEXESVC` non esclude nulla.
- La cattura vede solo il traffico che passa dal punto di ascolto: il traffico tra due postazioni sullo stesso switch spesso manca. La conferma viene dai registri eventi di Windows (7045, 4624, 4769, 5145).

## Fonti
- https://attack.mitre.org/techniques/T1021/002/ — tecnica, condivisioni amministrative e tecniche collegate.
- https://attack.mitre.org/techniques/T1558/003/ — Kerberoasting: cifratura RC4 e volume anomalo di richieste di ticket.
- https://www.praetorian.com/blog/threat-hunting-how-to-detect-psexec/ — tracce di PsExec (file in `ADMIN$`, servizio, pipe) e falsi positivi.
- https://www.extrahop.com/blog/psexec-explanation-and-lateral-movement — sequenza SMB e RPC verso il gestore dei servizi.
- https://unit42.paloaltonetworks.com/wireshark-tutorial-examining-trickbot-infections/ — esempio di traffico 445 da client a controller di dominio dopo un'infezione.
- https://www.wireshark.org/docs/dfref/k/kerberos.html — nomi dei campi Kerberos (valori di tipo, errore e cifratura controllati sul Wireshark installato).
