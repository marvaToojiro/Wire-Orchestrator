---
name: tls-handshake
description: "Reads the TLS handshake — versions offered and chosen, cipher suites, server name (SNI), ALPN, certificates, alerts, session resumption. Use it for «the HTTPS connection does not start», «certificate error», «which TLS version does it use», «which sites does it connect to» when the traffic is encrypted."
---

## When to use it
When an encrypted connection fails or is slow to open, or when you need to know whom a host talks to without being able to read the content.
It is not for reading the data inside TLS (skill `decrypting-tls`) nor for recognising the client program (skill `tls-fingerprints`).

## Procedure
1. `wire_names`: list of the TLS servers seen (SNI) with the first packet. Then `wire_expert_info {min_severity: "warning"}` for malformed packets and resets.
2. Client Hello: `wire_fields {fields: ["tcp.stream","ip.src","ip.dst","tls.handshake.extensions_server_name","tls.handshake.extensions.supported_version","tls.handshake.extensions_alpn_str"], filter: "tls.handshake.type == 1", limit: 200}`. You see what each client offers: versions, protocols (`h2`, `http/1.1`), requested name.
3. Server Hello: `wire_fields {fields: ["tcp.stream","tls.handshake.version","tls.handshake.extensions.supported_version","tls.handshake.ciphersuite","tls.handshake.extensions_alpn_str"], filter: "tls.handshake.type == 2", limit: 200}`. If `supported_version` is `0x0304` it is TLS 1.3. If it is empty, the version is `tls.handshake.version` (`0x0303` = 1.2, `0x0302` = 1.1, `0x0301` = 1.0).
4. Connections without a response: compare the `tcp.stream` values of step 2 with those of step 3. For each flow that has the Client Hello but not the Server Hello: `wire_packets {filter: "tcp.stream == N"}` and look at what follows (alert, RST, FIN, silence).
5. Alerts: `wire_fields {fields: ["tcp.stream","ip.src","tls.alert_message.level","tls.alert_message.desc"], filter: "tls.alert_message", limit: 100}`. Who sends it (`ip.src`) tells who refused. Rows with empty fields are encrypted alerts: the reason cannot be read.
6. Certificates (TLS 1.2 and earlier): `wire_fields {fields: ["tcp.stream","x509ce.dNSName","x509sat.printableString","x509sat.uTF8String","x509af.utcTime"], filter: "tls.handshake.type == 11", limit: 50}`. For the detail of a chain use `wire_packet {number: N, bytes: false}`: subject, issuer, validity of each certificate, in order from the server towards the root.
7. Session resumption: `wire_packets {filter: "tls.resumed"}` (flagged by Wireshark). In TLS 1.3 look for the pre-shared key: `wire_packets {filter: "tls.handshake.type == 2 && tls.handshake.extension.type == 41"}`.
8. Timing: in the chosen flow look with `wire_packets {filter: "tcp.stream == N && tls.handshake"}` at the time between Client Hello and Server Hello and compare it with `tcp.analysis.initial_rtt`. Much more than the network time = slow server (or slow inspection in the middle).
9. `wire_filter {filter: "tcp.stream == N"}` to show the case to the person, and `wire_mark` on Client Hello, Server Hello and alert.

## Filters and fields
- `tls.handshake.type == 1` / `== 2` — Client Hello / Server Hello; `tls.handshake.type in {1, 2}` both
- `tls.handshake.type == 11` — Certificate; `== 4` new session ticket; `== 13` certificate request to the client; `== 16` Client Key Exchange (TLS ≤ 1.2 only)
- `tls.handshake.type == 1 && !tls.handshake.extensions_server_name` — Client Hello without SNI
- `tls.handshake.extensions_server_name contains "example"` — connections towards a name
- `tls.handshake.type == 2 && tls.handshake.extensions.supported_version == 0x0304` — TLS 1.3 sessions
- `tls.handshake.type == 2 && !tls.handshake.extensions.supported_version` — TLS 1.2 or older sessions
- `tls.handshake.version < 0x0303` — Hello with a version below 1.2 (obsolete)
- `tls.handshake.ciphersuite`, `tls.handshake.extensions_alpn_str`, `tls.handshake.extensions_key_share_group`
- `tls.alert_message`, `tls.alert_message.level == 2` (fatal), `tls.alert_message.desc != 0`
- `tls.alert_message.desc == 40` handshake failure; `== 70` protocol version not supported; `== 112` unrecognised name; `tls.alert_message.desc in {42, 45, 46, 48}` certificate problems
- `tls.handshake.random == cf:21:ad:74:e5:9a:61:11:be:1d:8c:02:1e:65:b8:91:c2:a2:11:16:7a:bb:8c:5e:07:9e:09:e2:c8:a8:33:9c` — Hello Retry Request (the server asks for another key group)
- `tls.resumed`, `tls.handshake.session_ticket`, `tls.handshake.session_id_length > 0`, `tls.handshake.extensions.psk.identity.selected`
- `x509ce.dNSName`, `x509sat.printableString`, `x509sat.uTF8String`, `x509af.utcTime`, `x509af.serialNumber`, `x509ce.cA`
- `tls.handshake.extension.type == 65037` — Encrypted Client Hello (the real name is hidden)

## Reading the results
- TLS 1.2 in a capture: Client Hello, Server Hello, Certificate, Server Key Exchange, Server Hello Done, Client Key Exchange, Change Cipher Spec, then encrypted data. The certificate is readable.
- TLS 1.3: after the Server Hello everything is encrypted. The certificate is not visible. The records look like application data and the version in the record stays `0x0303`: look only at `supported_version`. A fake Change Cipher Spec is normal (compatibility).
- Most useful alerts: 40 no suite or parameter in common; 70 version refused; 42/45/46/48 certificate invalid, expired, unknown, untrusted authority (usually sent by the client); 112 the server does not know that name; 116 the server wanted a certificate from the client; 120 no ALPN protocol in common; 0 orderly close, not an error.
- Client Hello followed by RST or FIN without a Server Hello: refusal by the server or by a device in the middle (name filter, version too old). Client Hello never acknowledged by an ACK, with a very large Hello: suspect an MTU problem.
- Resumption in TLS 1.2: same session identifier in the Server Hello, no Certificate. Expiry: in `x509af.utcTime` each certificate gives two dates, start and end; compare the second with the time of the capture.
- SNI missing: old clients, connections made to an IP address, or non-browser tools.

## False positives and limits
- Encrypted alerts after the handshake are almost always the orderly close, not a fault.
- A device that inspects TLS (corporate proxy, antivirus) presents its own certificate: the same internal issuer for every site is not necessarily an attack, but it must be confirmed with whoever runs the network.
- With TLS 1.3 the capture can say nothing about certificate and expiry. With Encrypted Client Hello the visible SNI is a cover name.
- The capture shows the certificate presented, not whether the client considered it valid: that is deduced only from the alert or from the data going on.
- If the capture starts after the handshake there is nothing to read: a new capture from the start of the connection is needed.

## Sources
- https://www.rfc-editor.org/rfc/rfc8446.txt — TLS 1.3: encrypted messages, `supported_versions`, Hello Retry Request, list of the alerts, resumption with a pre-shared key
- https://wiki.wireshark.org/TLS — how Wireshark handles TLS, TCP reassembly
- https://sharkfest.wireshark.org/retrospective/sfus/presentations24/02.pdf — what to look for in Client/Server Hello, MTU problems and Hello Retry Request
- https://lekensteyn.nl/files/wireshark-tls-debugging-sharkfest19us.pdf — method for investigating TLS problems
- https://www.rfc-editor.org/rfc/rfc9850.txt — role of the Client Hello Random
- https://www.wireshark.org/docs/dfref/t/tls.html — names of the fields
