---
name: wifi-802-11
description: "Analizza una cattura Wi-Fi fatta in modalità monitor (frame 802.11, associazione, handshake WPA, disconnessioni, segnale). Usala quando la persona dice «il Wi-Fi si disconnette», «non riesce a collegarsi alla rete», «il Wi-Fi è lento», «chi manda le deautenticazioni?», «perché non vedo i frame 802.11?»."
---

## Quando usarla
Quando la cattura viene da una scheda Wi-Fi e la domanda riguarda il collegamento radio: associazione che fallisce, cadute, lentezza, segnale.
Non serve se la cattura è fatta su cavo o senza modalità monitor: in quel caso dillo subito (passo 1) e usa le skill per IP/TCP.

## Procedura
1. `wire_protocol_hierarchy`: se vedi `radiotap` (o `ppi`, `prism`) e `wlan`, è una cattura in modalità monitor. Se vedi solo `eth` e sopra IP, NON lo è: la scheda ha tradotto i frame in Ethernet e mancano beacon, ACK, ritentativi e segnale. Conferma con `wire_fields {fields: ["frame.encap_type"], group: true, limit: 5}` (23 = 802.11 con radiotap, 20 = 802.11, 1 = Ethernet). Spiega alla persona che deve rifare la cattura in modalità monitor, su canale fisso.
2. `wire_fields {fields: ["wlan.fc.type", "wlan.fc.type_subtype"], group: true}`: quanti frame di gestione (0), controllo (1), dati (2). Solo beacon e controllo = canale giusto ma niente traffico del client.
3. Reti presenti: `wire_fields {fields: ["wlan.bssid", "wlan.ssid", "wlan.ds.current_channel", "wlan.rsn.akms.type"], filter: "wlan.fc.type_subtype == 8", group: true}`. `wlan.ssid` è in byte: il nome leggibile sta nella riga di `wire_packets`.
4. Scegli il client (MAC) e guarda la sua storia: `wire_packets {filter: "wlan.addr == <MAC> && (wlan.fc.type == 0 || eapol) && wlan.fc.type_subtype != 8"}`. Ordine atteso: probe → autenticazione (2 frame, 4 con SAE) → richiesta e risposta di associazione → EAPOL 1, 2, 3, 4 → dati.
5. Esiti: `wire_fields {fields: ["wlan.sa", "wlan.da", "wlan.fc.type_subtype", "wlan.fixed.status_code"], filter: "wlan.fixed.status_code != 0"}`. Uno stato diverso da 0 in autenticazione o associazione è un rifiuto.
6. Handshake: `wire_fields {fields: ["wlan.sa", "wlan.da", "wlan_rsna_eapol.keydes.msgnr"], filter: "eapol"}`. Completo = messaggi 1, 2, 3, 4 di seguito tra AP e client. Il messaggio 1 ripetuto con 2 e mai 3 fa pensare a una password sbagliata. Solo 1 ripetuto = il client non risponde o non lo sente.
7. Disconnessioni: `wire_fields {fields: ["wlan.sa", "wlan.da", "wlan.fixed.reason_code"], filter: "wlan.fc.type_subtype == 12 || wlan.fc.type_subtype == 10", group: true}`. Guarda chi le manda (AP o client) e il codice. Con `wire_io {filter: "wlan.fc.type_subtype == 12"}` vedi se arrivano a raffiche.
8. Ritentativi: `wire_fields {fields: ["wlan.fc.retry"], filter: "wlan.fc.type == 2 && wlan.ta == <MAC>", group: true}`. Percentuale = frame con 1 diviso il totale. Ripeti con il MAC dell'AP per l'altro verso.
9. Segnale e velocità: `wire_fields {fields: ["wlan_radio.signal_dbm", "wlan_radio.data_rate", "wlan_radio.channel"], filter: "wlan.ta == <MAC>", limit: 200}`. Guarda il valore tipico e come cambia nel tempo.
10. Segna con `wire_mark` il rifiuto, l'handshake incompleto o la prima deautenticazione di ogni raffica.

## Filtri e campi
- `wlan.fc.type == 0` gestione, `wlan.fc.type == 1` controllo, `wlan.fc.type == 2` dati.
- `wlan.fc.type_subtype == 8` beacon; `wlan.fc.type_subtype == 4` e `wlan.fc.type_subtype == 5` probe richiesta/risposta; `wlan.fc.type_subtype == 11` autenticazione.
- `wlan.fc.type_subtype == 0` e `wlan.fc.type_subtype == 1` associazione; `wlan.fc.type_subtype == 2` e `wlan.fc.type_subtype == 3` riassociazione (roaming).
- `wlan.fc.type_subtype == 10` disassociazione; `wlan.fc.type_subtype == 12` deautenticazione.
- `wlan.fc.type_subtype == 0x1b`, `wlan.fc.type_subtype == 0x1c`, `wlan.fc.type_subtype == 0x1d` — RTS, CTS, ACK.
- `wlan.addr`, `wlan.sa`, `wlan.da`, `wlan.ta`, `wlan.ra`, `wlan.bssid` — indirizzi (ta/ra = chi trasmette e riceve via radio).
- `wlan.fc.retry == 1` — frame ritrasmesso. `wlan.fc.protected == 1` — contenuto cifrato.
- `wlan.fixed.reason_code`, `wlan.fixed.status_code` — motivo della disconnessione, esito di autenticazione/associazione.
- `wlan.fixed.auth.alg == 3` — autenticazione SAE (WPA3). `wlan.rsn.akms.type`, `wlan.rsn.capabilities.mfpr` — tipo di sicurezza, protezione dei frame di gestione obbligatoria.
- `eapol`, `wlan_rsna_eapol.keydes.msgnr == 1` (fino a 4) — passi dell'handshake. `eap` — WPA Enterprise.
- `radiotap.dbm_antsignal`, `radiotap.datarate`, `radiotap.channel.freq`, `radiotap.mcs.index` — dati radio grezzi.
- `wlan_radio.signal_dbm < -75`, `wlan_radio.data_rate <= 6`, `wlan_radio.channel`, `wlan_radio.snr` — segnale debole, velocità minime.
- `wlan.fcs.status == "Bad"` — frame ricevuto rovinato dallo sniffer.

## Come leggere i risultati
- Codici di motivo frequenti: 1 non specificato; 2 autenticazione non più valida; 3 e 8 il mittente lascia la rete (normale allo spegnimento o nel roaming); 4 inattività; 5 AP troppo carico; 6 e 7 frame da un client che l'AP non considera autenticato o associato (spesso dopo un riavvio dell'AP); 15 handshake a 4 vie scaduto; 23 autenticazione 802.1X fallita.
- Ritentativi: non c'è una soglia ufficiale. Come regola pratica pochi punti percentuali sono normali, oltre il 10 % circa il collegamento soffre, e valori molto alti indicano interferenza o segnale scarso.
- Segnale: intorno a −55 dBm ottimo, fino a −67 affidabile, verso −80 inaffidabile, −90 quasi inutilizzabile.
- Velocità bassa (1, 2, 6 Mbit/s) sui frame dati insieme a molti ritentativi = segnale cattivo. Beacon e frame di gestione viaggiano sempre a velocità bassa: è normale.
- Per decifrare WPA2 Personal servono password, nome della rete e tutti e 4 i messaggi EAPOL di quella sessione. Chiedi alla persona: Preferenze › Protocolli › IEEE 802.11 › «Abilita decifratura» › Chiavi di decifratura › aggiungi `wpa-pwd` come `password:SSID`. Non chiedere la password in chat. Dopo, i dati compaiono come IP.

## Falsi positivi e limiti
- Lo sniffer sente dalla sua posizione: frame che lui perde possono essere arrivati bene, e viceversa. Handshake «incompleto» può voler dire solo che lo sniffer ha perso un messaggio.
- Un frame con retry non visto in originale è normale: l'originale l'ha perso lo sniffer.
- Si cattura un canale per volta; con il cambio canale automatico mancano pezzi.
- WPA3 (SAE): password e handshake non bastano; serve la chiave PMK di quella singola connessione, presa dal client o dall'AP. WPA Enterprise: serve la PMK dal client o dal server RADIUS.
- Con la protezione dei frame di gestione (802.11w) le deautenticazioni vere sono cifrate: quelle in chiaro vengono ignorate dal client.
- Molte deautenticazioni verso broadcast da un «AP» possono essere un attacco o un sistema di contenimento: riporta il fatto, non l'intenzione.

## Fonti
- https://wiki.wireshark.org/CaptureSetup/WLAN — differenza tra cattura normale e modalità monitor, intestazioni radio
- https://wiki.wireshark.org/HowToDecrypt802.11 — chiavi di decifratura, necessità dei 4 messaggi EAPOL, limiti WPA3 e Enterprise
- https://documentation.meraki.com/General_Administration/Tools_and_Troubleshooting/Analyzing_Wireless_Packet_Captures — ordine dei controlli, filtri per sottotipo, soglie di segnale
- https://semfionetworks.com/blog/calculate-802-11-retry-rate-with-wireshark — calcolo della percentuale di ritentativi sui frame dati
- https://networkingdocs.hpe.com/documentation/us/en/software/mist/mist-wireless/topics/ref/mist-wifi-error-codes.html — codici di motivo e di stato 802.11 (confrontati con la tabella interna di Wireshark)
