---
name: wifi-802-11
description: "Analyses a Wi-Fi capture taken in monitor mode (802.11 frames, association, WPA handshake, disconnections, signal). Use it when the person says «the Wi-Fi disconnects», «it cannot join the network», «the Wi-Fi is slow», «who sends the deauthentications?», «why do I not see the 802.11 frames?»."
---

## When to use it
When the capture comes from a Wi-Fi card and the question is about the radio link: association failing, drops, slowness, signal.
It is not for a capture taken on a cable or without monitor mode: in that case say so at once (step 1) and use the IP/TCP skills.

## Procedure
1. `wire_protocol_hierarchy`: if you see `radiotap` (or `ppi`, `prism`) and `wlan`, it is a monitor-mode capture. If you see only `eth` with IP on top, it is NOT: the card translated the frames into Ethernet and beacons, ACKs, retries and signal are missing. Confirm with `wire_fields {fields: ["frame.encap_type"], group: true, limit: 5}` (23 = 802.11 with radiotap, 20 = 802.11, 1 = Ethernet). Explain to the person that the capture must be taken again in monitor mode, on a fixed channel.
2. `wire_fields {fields: ["wlan.fc.type", "wlan.fc.type_subtype"], group: true}`: how many management (0), control (1), data (2) frames. Only beacons and control = right channel but no traffic of the client.
3. Networks present: `wire_fields {fields: ["wlan.bssid", "wlan.ssid", "wlan.ds.current_channel", "wlan.rsn.akms.type"], filter: "wlan.fc.type_subtype == 8", group: true}`. `wlan.ssid` is in bytes: the readable name is in the row of `wire_packets`.
4. Pick the client (MAC) and look at its history: `wire_packets {filter: "wlan.addr == <MAC> && (wlan.fc.type == 0 || eapol) && wlan.fc.type_subtype != 8"}`. Expected order: probe → authentication (2 frames, 4 with SAE) → association request and response → EAPOL 1, 2, 3, 4 → data.
5. Outcomes: `wire_fields {fields: ["wlan.sa", "wlan.da", "wlan.fc.type_subtype", "wlan.fixed.status_code"], filter: "wlan.fixed.status_code != 0"}`. A status other than 0 in authentication or association is a refusal.
6. Handshake: `wire_fields {fields: ["wlan.sa", "wlan.da", "wlan_rsna_eapol.keydes.msgnr"], filter: "eapol"}`. Complete = messages 1, 2, 3, 4 in a row between AP and client. Message 1 repeated with 2 and never 3 suggests a wrong password. Only 1 repeated = the client does not answer or does not hear it.
7. Disconnections: `wire_fields {fields: ["wlan.sa", "wlan.da", "wlan.fixed.reason_code"], filter: "wlan.fc.type_subtype == 12 || wlan.fc.type_subtype == 10", group: true}`. Look at who sends them (AP or client) and at the code. With `wire_io {filter: "wlan.fc.type_subtype == 12"}` you see whether they come in bursts.
8. Retries: `wire_fields {fields: ["wlan.fc.retry"], filter: "wlan.fc.type == 2 && wlan.ta == <MAC>", group: true}`. Percentage = frames with 1 divided by the total. Repeat with the AP's MAC for the other direction.
9. Signal and rate: `wire_fields {fields: ["wlan_radio.signal_dbm", "wlan_radio.data_rate", "wlan_radio.channel"], filter: "wlan.ta == <MAC>", limit: 200}`. Look at the typical value and at how it changes over time.
10. Mark with `wire_mark` the refusal, the incomplete handshake or the first deauthentication of each burst.

## Filters and fields
- `wlan.fc.type == 0` management, `wlan.fc.type == 1` control, `wlan.fc.type == 2` data.
- `wlan.fc.type_subtype == 8` beacon; `wlan.fc.type_subtype == 4` and `wlan.fc.type_subtype == 5` probe request/response; `wlan.fc.type_subtype == 11` authentication.
- `wlan.fc.type_subtype == 0` and `wlan.fc.type_subtype == 1` association; `wlan.fc.type_subtype == 2` and `wlan.fc.type_subtype == 3` reassociation (roaming).
- `wlan.fc.type_subtype == 10` disassociation; `wlan.fc.type_subtype == 12` deauthentication.
- `wlan.fc.type_subtype == 0x1b`, `wlan.fc.type_subtype == 0x1c`, `wlan.fc.type_subtype == 0x1d` — RTS, CTS, ACK.
- `wlan.addr`, `wlan.sa`, `wlan.da`, `wlan.ta`, `wlan.ra`, `wlan.bssid` — addresses (ta/ra = who transmits and receives over the radio).
- `wlan.fc.retry == 1` — retransmitted frame. `wlan.fc.protected == 1` — encrypted content.
- `wlan.fixed.reason_code`, `wlan.fixed.status_code` — reason for the disconnection, outcome of authentication/association.
- `wlan.fixed.auth.alg == 3` — SAE authentication (WPA3). `wlan.rsn.akms.type`, `wlan.rsn.capabilities.mfpr` — kind of security, management frame protection required.
- `eapol`, `wlan_rsna_eapol.keydes.msgnr == 1` (up to 4) — steps of the handshake. `eap` — WPA Enterprise.
- `radiotap.dbm_antsignal`, `radiotap.datarate`, `radiotap.channel.freq`, `radiotap.mcs.index` — raw radio data.
- `wlan_radio.signal_dbm < -75`, `wlan_radio.data_rate <= 6`, `wlan_radio.channel`, `wlan_radio.snr` — weak signal, minimum rates.
- `wlan.fcs.status == "Bad"` — frame received damaged by the sniffer.

## Reading the results
- Frequent reason codes: 1 unspecified; 2 authentication no longer valid; 3 and 8 the sender leaves the network (normal at power-off or when roaming); 4 inactivity; 5 AP too loaded; 6 and 7 frame from a client the AP does not consider authenticated or associated (often after an AP restart); 15 4-way handshake timed out; 23 802.1X authentication failed.
- Retries: there is no official threshold. As a rule of thumb a few percent are normal, above about 10 % the link suffers, and very high values point to interference or a poor signal.
- Signal: around −55 dBm excellent, down to −67 reliable, towards −80 unreliable, −90 almost unusable.
- A low rate (1, 2, 6 Mbit/s) on data frames together with many retries = bad signal. Beacons and management frames always travel at a low rate: it is normal.
- Decrypting WPA2 Personal needs the password, the network name and all 4 EAPOL messages of that session. Ask the person: Preferences › Protocols › IEEE 802.11 › «Enable decryption» › Decryption keys › add `wpa-pwd` as `password:SSID`. Do not ask for the password in chat. Afterwards the data shows up as IP.

## False positives and limits
- The sniffer hears from its own position: frames it loses may have arrived fine, and the other way round. An «incomplete» handshake may only mean that the sniffer lost a message.
- A frame with retry whose original was not seen is normal: the sniffer lost the original.
- One channel at a time is captured; with automatic channel hopping pieces are missing.
- WPA3 (SAE): password and handshake are not enough; the PMK of that single connection is needed, taken from the client or from the AP. WPA Enterprise: the PMK from the client or from the RADIUS server is needed.
- With management frame protection (802.11w) the real deauthentications are encrypted: the clear-text ones are ignored by the client.
- Many deauthentications towards broadcast from an «AP» can be an attack or a containment system: report the fact, not the intention.

## Sources
- https://wiki.wireshark.org/CaptureSetup/WLAN — difference between a normal capture and monitor mode, radio headers
- https://wiki.wireshark.org/HowToDecrypt802.11 — decryption keys, need for the 4 EAPOL messages, WPA3 and Enterprise limits
- https://documentation.meraki.com/General_Administration/Tools_and_Troubleshooting/Analyzing_Wireless_Packet_Captures — order of the checks, filters by subtype, signal thresholds
- https://semfionetworks.com/blog/calculate-802-11-retry-rate-with-wireshark — computing the retry percentage on data frames
- https://networkingdocs.hpe.com/documentation/us/en/software/mist/mist-wireless/topics/ref/mist-wifi-error-codes.html — 802.11 reason and status codes (compared with Wireshark's internal table)
