---
name: quic-and-http3
description: "Recognises and analyses QUIC and HTTP/3 — versions, server name in the Initial, handshake timing, closes, migration, fallback to TCP, decryption with a key file. Use it for «there is UDP 443 traffic», «does the site use HTTP/3?», «is QUIC blocked?», «why does the browser go back to TCP»."
---

## When to use it
When the capture has a lot of UDP on port 443, or a site is slow to open and QUIC is suspected of being filtered, or you need to know whom a host talks to over HTTP/3.
It is not for HTTPS over TCP (skill `tls-handshake`). The content needs the keys, as for TLS.

## Procedure
1. `wire_protocol_hierarchy`: look for `quic` under `udp` (and `http3` if it is decrypted). Then `wire_packets {filter: "udp.port == 443 && !quic", limit: 20}`: UDP 443 that Wireshark does not recognise as QUIC (another protocol, or a connection started before the capture).
2. Versions: `wire_fields {fields: ["quic.version"], filter: "quic.long.packet_type == 0", group: true}`. `0x00000001` is QUIC v1, `0x6b3343cf` is v2. Version negotiation: `wire_packets {filter: "quic.version == 0"}` (the server lists the versions it accepts in `quic.supported_version`).
3. With whom: `wire_fields {fields: ["quic.connection.number","ip.src","ip.dst","tls.handshake.extensions_server_name","tls.handshake.extensions_alpn_str"], filter: "quic && tls.handshake.type == 1", limit: 200}`. The server name and the ALPN (`h3`) can be read without keys: the Initial is protected with a key anybody can derive from the packet.
4. Handshake of one connection: `wire_packets {filter: "quic.connection.number == N && quic.header_form == 1"}`. Expected order: the client's Initial, the server's Initial, Handshake in both directions, then only short packets. Time between the client's first Initial and the server's first Initial = delay towards the server; between the server's first Handshake and the client's Handshake = delay towards the client.
5. Initial without a response: `wire_fields {fields: ["ip.dst","quic.connection.number"], filter: "quic.long.packet_type == 0 && quic && tls.handshake.type == 1", group: true}` and check for each connection whether a packet from the server exists. The same Initial repeated several times and no response = UDP 443 filtered or server without QUIC. Look also for `icmp.type == 3` towards the client.
6. Fallback to TCP: `wire_packets {filter: "tcp.port == 443 && tcp.flags.syn == 1 && tcp.flags.ack == 0"}` towards the same address, shortly after the failed Initials. The delay between the first Initial and the SYN is the time the person waited.
7. Readable closes and errors: `wire_fields {fields: ["quic.connection.number","ip.src","quic.cc.error_code","quic.cc.error_code.tls_alert","quic.cc.reason_phrase"], filter: "quic.frame_type in {0x1c, 0x1d}"}`. Without keys you see only those sent during the Initial. Retry: `wire_packets {filter: "quic.long.packet_type == 3"}`.
8. Migration: `wire_fields {fields: ["quic.connection.number","ip.src","udp.srcport"], filter: "quic.connection.number == N", group: true}`. The same connection with the client's port or address changing = new path (often a NAT renewing the port). Look also at `wire_packets {filter: "quic.connection.unknown"}`.
9. Decryption: the same way as TLS (skill `decrypting-tls`, `SSLKEYLOGFILE` file in the TLS preferences). Verify with `wire_packets {filter: "http3", limit: 5}`, then `wire_fields {fields: ["quic.connection.number","http3.headers.method","http3.headers.authority","http3.headers.path","http3.headers.status"], filter: "http3.headers.method || http3.headers.status", limit: 200}`.
10. `wire_mark` on the Initial, the server's first packet, the close and the fallback SYN.

## Filters and fields
- `quic`, `udp.port == 443`, `udp.port == 443 && !quic`
- `quic.header_form == 1` / `== 0` — long header (handshake) / short header (data)
- `quic.long.packet_type == 0` Initial, `== 1` 0-RTT, `== 2` Handshake, `== 3` Retry (numbers valid for QUIC v1)
- `quic.version == 0x00000001`, `quic.version == 0x6b3343cf`, `quic.version == 0`, `quic.supported_version`
- `quic.connection.number == 0` — all the packets of one connection (number given by Wireshark)
- `quic.dcid`, `quic.scid` — connection identifiers (destination, source)
- `quic && tls.handshake.type == 1`, `quic && tls.handshake.type == 2` — Client Hello and Server Hello inside QUIC
- `quic.frame_type in {0x1c, 0x1d}`, `quic.cc.error_code`, `quic.cc.error_code.tls_alert`, `quic.cc.error_code.app`, `quic.cc.reason_phrase` — close of the connection and reason
- `quic.connection.unknown` — packet Wireshark cannot attribute (Initial missing or connection migrated)
- `quic.decryption_failed` — packet that could not be decrypted
- `quic.path_challenge.data`, `quic.path_response.data`, `quic.nci.connection_id` — validation of a new path and new identifiers (only with the keys)
- `tls.quic.parameter.max_idle_timeout` — declared idle time (milliseconds)
- `http3`, `http3.frame_type`, `http3.headers.method`, `http3.headers.path`, `http3.headers.authority`, `http3.headers.status >= 400`, `http3.settings`
- `http.response.line contains "h3="`, `http2.header.name == "alt-svc"` — the server announces HTTP/3 on a TCP connection
- `dns.qry.type == 65` — DNS queries of type HTTPS (they can announce `h3`)
- 5.0 only: `http3.time`, `http3.request_in`, `http3.stream.id`. 4.6 only: `http3.frame_streamid`. Do not use them if you do not know the version.

## Reading the results
- A browser usually opens TCP first, reads the `alt-svc` announcement (or the DNS HTTPS record) and then moves to QUIC. TCP and QUIC towards the same server together are normal.
- The datagram with the client's Initial is at least 1200 bytes. A large Client Hello takes several Initials: the name may be in the second.
- Close errors between `0x0100` and `0x01ff` are TLS alerts: subtract `0x100` and read the code as in the skill `tls-handshake` (for example `0x0178` = no ALPN protocol in common).
- QUIC has no visible goodbye: a connection that stops talking has usually timed out for inactivity.
- Without keys `quic.decryption_failed` on the Handshake packets is normal, not a fault.

## False positives and limits
- UDP 443 is not always QUIC, and QUIC can use other ports. Google's old QUIC appears as `gquic`.
- Without keys you do not see: URLs, headers, HTTP codes, almost all the closes, the new connection identifiers.
- A real migration changes identifier: without keys it looks like a new, unknown connection that cannot be tied to the previous one.
- If the Initial is missing (capture started later) Wireshark does not decrypt even with the right keys.
- With Encrypted Client Hello the name read in the Initial is a cover name.
- `wire_follow_stream {protocol: "udp"}` shows encrypted bytes: it is of no use. `wire_conversations {layer: "udp"}` gives instead duration and volume of each connection.
- QUIC losses and retransmissions cannot be seen from outside: packet numbers and acknowledgements are encrypted.

## Sources
- https://www.rfc-editor.org/rfc/rfc9312.html — what an observer sees: version, identifiers, SNI in the Initial, measuring the times, migration, fallback to TCP
- https://www.rfc-editor.org/rfc/rfc9001.txt — derivable keys of the Initial, packet types and TLS messages, alerts as `0x01xx` errors
- https://www.rfc-editor.org/rfc/rfc9000.txt — version negotiation, identifiers, migration and path validation, idle timeout
- https://www.rfc-editor.org/rfc/rfc9114.txt — `alt-svc` announcement with `h3`, fallback to the TCP versions, HTTP/3 frame types
- https://sharkfest.wireshark.org/retrospective/sfus/presentations24/02.pdf — QUIC in Wireshark: SNI, `quic.connection.number`, keys
- https://wiki.wireshark.org/TLS — key file used for QUIC too
- https://www.wireshark.org/docs/dfref/q/quic.html — names of the fields
