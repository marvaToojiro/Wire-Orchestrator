---
name: decrypting-tls
description: "Guides TLS decryption when the person has the keys (SSLKEYLOGFILE file or secrets inside the pcapng), checks that it works and then reads HTTP and HTTP/2 in clear. Use it for «I have the key file», «I want to look inside the HTTPS», «why does Wireshark not decrypt»."
---

## When to use it
When the content of TLS connections is needed and the person controls the client or the server (and can produce the session keys).
It is not needed when names, versions and certificates are enough (skill `tls-handshake`). Without keys nothing is decrypted: say so at once, do not look for alternatives.

## Procedure
1. `wire_protocol_hierarchy`: if `http` or `http2` already appear under `tls`, decryption is active (secrets embedded in the pcapng or file already set). Confirm with `wire_packets {filter: "tls && (http || http2)", limit: 5}` and jump to step 7.
2. Check that the handshake is in the capture: `wire_fields {fields: ["tcp.stream","tls.handshake.extensions_server_name"], filter: "tls.handshake.type == 1", limit: 200}`. A connection without a Client Hello is not decrypted, even with the right keys.
3. Ask the person what they have. (a) Key file: a text file written by the program when it is started with the environment variable `SSLKEYLOGFILE` (Firefox, Chrome, Edge, curl; not Safari). (b) Only the server's RSA private key: go to step 5. (c) Nothing: a new capture is needed, with `SSLKEYLOGFILE` set before opening the program and the capture started before the connection.
4. With the key file, ask the person to do this in the window: Edit › Preferences (on macOS: Wireshark menu › Preferences) › Protocols › TLS › field «(Pre)-Master-Secret log filename» › Browse, choose the file, OK. Alternatively: right-click a TLS packet › Protocol Preferences. To keep keys and capture together: Edit › Inject TLS Secrets, then save as pcapng. Never ask to paste the content of the file: they are secrets.
5. RSA private key: it works only if the key exchange is RSA. Check the chosen suite: `wire_fields {fields: ["tcp.stream","tls.handshake.ciphersuite","tls.handshake.extensions.supported_version"], filter: "tls.handshake.type == 2", group: true}` and read the name with `wire_packet` on a Server Hello. A `TLS_RSA_WITH_…` name and a Client Key Exchange (`tls.handshake.type == 16`) are needed. If the name contains `ECDHE` or `DHE`, or it is TLS 1.3, or the session is resumed: the private key is not enough, the session keys are needed. If it is fine: Edit › Preferences › RSA Keys › add the file.
6. After the person has confirmed, verify: `wire_protocol_hierarchy` must show `http`, `http2` (or another application protocol) under `tls`; `wire_packets {filter: "tls && (http || http2)"}` must give rows. Count how many flows are decrypted: `wire_fields {fields: ["tcp.stream"], filter: "tls && (http || http2)", group: true}` against the flows of step 2.
7. Decrypted HTTP/1.x: use the steps of the skill `http` (the same `http.*` fields).
8. Decrypted HTTP/2: `wire_fields {fields: ["tcp.stream","http2.streamid","http2.headers.method","http2.headers.authority","http2.headers.path"], filter: "http2.headers.method", limit: 200}`; responses with `wire_fields {fields: ["tcp.stream","http2.streamid","http2.headers.status","http2.headers.content_type"], filter: "http2.headers.status"}`. Request and response are paired by `tcp.stream` plus `http2.streamid`. Errors: `http2.headers.status >= 400`, `http2.rst_stream.error`, `http2.goaway.error`.
9. To read a message use `wire_packet {number: N, bytes: false}`. `wire_follow_stream` follows the TCP and shows the bytes still encrypted: to see the flow in clear ask the person for Analyze › Follow › TLS Stream (or HTTP/2). For the files: File › Export Objects › HTTP….
10. If it does not decrypt or decrypts halfway, see «Reading the results». Mark with `wire_mark` the clear-text packets that matter.

## Filters and fields
- `tls && (http || http2)` — decrypted application traffic: the proof that it works
- `tls && http2`, `http2.magic` — HTTP/2 connections and their start
- `tls.handshake.type == 1` — Client Hello (it must be there for each flow to decrypt)
- `tls.handshake.type == 16` — Client Key Exchange (required for the RSA key way)
- `tls.handshake.type == 2 && tls.handshake.ciphersuite in {0x002f, 0x0035, 0x003c, 0x003d, 0x009c, 0x009d}` — Server Hello with RSA exchange (the most common `TLS_RSA_WITH_AES…` suites)
- `tls.handshake.extensions.supported_version == 0x0304` — TLS 1.3
- `tls.resumed` — resumed session
- `tls.record.content_type == 23`, `tls.app_data` — application data records still encrypted
- `http2.headers.method`, `http2.headers.path`, `http2.headers.authority`, `http2.headers.status`, `http2.headers.user_agent`, `http2.headers.content_type`
- `http2.streamid == 1`, `http2.type == 3` (RST_STREAM), `http2.type == 7` (GOAWAY), `http2.rst_stream.error`, `http2.goaway.error`
- `http2.time > 1`, `http2.request.full_uri` — response time and full address
- `tcp.analysis.lost_segment || tcp.analysis.out_of_order` — holes that can stop decryption

## Reading the results
- The key file has one line per secret, tied to the random value of the Client Hello. TLS 1.2: one `CLIENT_RANDOM` line. TLS 1.3: four lines (two for the handshake, two for the data). Wireshark uses only the lines of the connections it sees.
- Nothing decrypted: the file belongs to another session or another program, the Client Hello is missing, or the path was not saved.
- Only some flows decrypted: the others belong to programs that do not write the keys, or started before the capture.
- Decryption stopping in the middle of a flow: segments lost or out of order. Ask to turn on Preferences › Protocols › TCP › «Reassemble out-of-order segments».
- TLS 1.3 with handshake lines only: you see the certificate but not the data.
- In HTTP/2 the headers are compressed with a state that starts at the beginning of the connection: if the beginning is missing, the header names may not appear.

## False positives and limits
- It cannot be decrypted: DHE/ECDHE exchange or TLS 1.3 with only the server's private key; any session without its secrets; clients that do not export keys (apps with their own library, many devices).
- Seeing `http` in the hierarchy is not enough: it must be under `tls`. Clear-text HTTP on port 80 is there without decryption too.
- Cookies, tokens and passwords stay redacted after decryption too: report where they are, not the value.
- The key file and a pcapng with embedded secrets let anybody read those sessions: warn the person before they share them (File › Export TLS Session Keys gives only the keys of that capture).
- The agent cannot set the preferences nor know which file was loaded: it deduces it only from the result.

## Sources
- https://wiki.wireshark.org/TLS — decryption methods, key file preference, limits of the RSA key, secrets in the pcapng, verification filter
- https://www.rfc-editor.org/rfc/rfc9850.txt — format of the SSLKEYLOGFILE file, labels, risks
- https://sharkfest.wireshark.org/retrospective/sfus/presentations24/02.pdf — how to produce the file, Inject TLS Secrets, out-of-order reassembly, RSA versus (EC)DHE
- https://lekensteyn.nl/files/wireshark-tls-debugging-sharkfest19us.pdf — capture and keys to analyse HTTP/2
- https://unit42.paloaltonetworks.com/wireshark-tutorial-decrypting-https-traffic/ — step-by-step procedure and what appears afterwards
- https://www.wireshark.org/docs/wsug_html_chunked/ChIOExportSection.html — Export TLS Session Keys, Export Objects
- https://wiki.wireshark.org/HTTP2 — HTTP/2 in Wireshark
