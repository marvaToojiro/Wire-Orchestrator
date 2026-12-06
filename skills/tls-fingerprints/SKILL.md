---
name: tls-fingerprints
description: "Computes and compares the TLS fingerprints of clients and servers (JA3, JA3S, JA4) to group identical programs and find the unusual one. Use it for «which program makes these encrypted connections», «is there a strange client», «is this HTTPS traffic from a browser or from something else»."
---

## When to use it
When the traffic is encrypted and you want to understand which programs generate it, or look for a client that does not resemble the others (an automatic tool, malware, an appliance).
It is of no use if the traffic is in clear text (the user agent is enough, skill `http`) and it says nothing about the content.

## Procedure
1. `wire_status` and `wire_protocol_hierarchy`: check that there is `tls` (or `quic`). Fingerprints come only from Client Hellos and Server Hellos: if the capture starts with connections already open there are none.
2. Client fingerprints, most frequent first: `wire_fields {fields: ["tls.handshake.ja4"], filter: "tls.handshake.type == 1", group: true}`. A few fingerprints with high counts are the usual programs. Look at the bottom: those seen 1–3 times are the unusual candidates.
3. Who uses what: `wire_fields {fields: ["ip.src","tls.handshake.ja4"], filter: "tls.handshake.type == 1", group: true}`. A host with a fingerprint nobody else has, or with many different fingerprints, deserves a look.
4. For each rare fingerprint: `wire_fields {fields: ["frame.time_relative","ip.src","ip.dst","tls.handshake.extensions_server_name","tls.handshake.extensions_alpn_str"], filter: "tls.handshake.ja4 == \"<fingerprint>\"", limit: 100}`. Destinations, names and the rhythm of the connections tell whether it is an update or something calling at regular intervals.
5. Read the JA4 fingerprint piece by piece (see below). To understand why two fingerprints differ: `wire_fields {fields: ["tls.handshake.ja4_r"], filter: "tls.handshake.ja4 == \"<fingerprint>\"", limit: 1}` shows the lists of suites and extensions in clear.
6. Client–server pair: `wire_fields {fields: ["ip.dst","tls.handshake.ja3s"], filter: "tls.handshake.type == 2", group: true}` and, for one flow, `wire_fields {fields: ["tls.handshake.ja3","tls.handshake.ja3s"], filter: "tcp.stream == N && tls.handshake.type in {1, 2}"}`. The same server answers the same client in the same way: the pair is more specific than the client fingerprint alone.
7. Comparison with JA3: `wire_fields {fields: ["tls.handshake.ja4","tls.handshake.ja3"], filter: "tls.handshake.type == 1", group: true}`. One JA4 with dozens of different JA3s is a modern browser shuffling its extensions: that is normal.
8. Show the group to the person with `wire_filter {filter: "tls.handshake.ja4 == \"<fingerprint>\""}` and mark with `wire_mark` the Client Hellos of the unusual client, with the fingerprint in the comment.

## Filters and fields
- `tls.handshake.ja4` — JA4 fingerprint of the Client Hello (Wireshark 4.2 and later; present in 4.6 and 5.0)
- `tls.handshake.ja4_r` — the same in readable form, not hashed
- `tls.handshake.ja3`, `tls.handshake.ja3_full` — JA3 (MD5) and the string it is computed from
- `tls.handshake.ja3s`, `tls.handshake.ja3s_full` — fingerprint of the Server Hello
- `tls.handshake.ja4 == "t13d1516h2_8daaf6152771_e5627efa2ab1"` — all the Client Hellos with that fingerprint
- `tls.handshake.ja4 matches "^t13i"` — TLS 1.3 clients without SNI
- `tls.handshake.ja4 matches "^t1[01]"` — clients that reach TLS 1.0 or 1.1 at most
- `tls.handshake.ja4 matches "^q"` — Client Hello inside QUIC
- `tls.handshake.ja4 matches "^.{8}00_"` — clients without ALPN (rarely a browser)
- `dtls.handshake.ja4` — the same fingerprint for DTLS
- Wireshark has no JA4S field: for the server side there is only `tls.handshake.ja3s`.

## Reading the results
- JA3: MD5 of version, suites, extensions, curves and formats, in the order the client sends them. JA3S: the same over version, suite and extensions of the Server Hello.
- JA4 has three parts `a_b_c`. Part `a` reads: `t` TCP, `q` QUIC, `d` DTLS; two digits of version (`13`, `12`); `d` if there is an SNI, `i` if it is missing; number of suites; number of extensions; first and last character of the first ALPN (`h2`, `h1` for `http/1.1`, `00` none). `b` is the hash of the sorted suites, `c` that of the sorted extensions plus the signature algorithms.
- Example: `t13d1516h2_…` = TLS 1.3 over TCP, with SNI, 15 suites, 16 extensions, ALPN `h2`: a browser profile.
- Same `a` and `c` but a `b` that always changes: a client rotating its suites to escape. It can be searched with `matches` on the stable parts only.
- Signs that deserve attention: a fingerprint unique in the network, no SNI and no ALPN, an old maximum version, regular connections to a single address.

## False positives and limits
- A fingerprint identifies the TLS library and its configuration, not the program. Different programs with the same library (for example the Windows system one, or Python) collide; malware using the system library has the fingerprint of half the office.
- Since 2023 Chromium-based browsers shuffle the order of the extensions: the JA3 changes at every connection and no longer groups. JA4 sorts the lists and stays stable. Use JA4 to group, JA3 only for comparisons with historical lists.
- GREASE values (random placeholders) are excluded from JA3 and JA4: they do not explain the differences.
- Fingerprints change when the program or the library is updated. A «new» fingerprint after an update is normal.
- A fingerprint can be imitated on purpose. Matching a list of malicious fingerprints is a clue to confirm with destination, name and behaviour, not a proof.
- Behind a proxy that terminates TLS you see the proxy's fingerprint, the same for everyone.
- Only the client JA4 is free (BSD); the others of the JA4+ family have a stricter licence and Wireshark does not compute them.

## Sources
- https://github.com/salesforce/ja3 — definition of JA3 and JA3S, handling of GREASE, intended uses
- https://engineering.salesforce.com/tls-fingerprinting-with-ja3-and-ja3s-247362855967/ — use of the JA3+JA3S pair, collisions between programs with the same library
- https://github.com/FoxIO-LLC/ja4/blob/main/technical_details/JA4.md — JA4 specification (parts a, b, c, the `_r` form)
- https://github.com/FoxIO-LLC/ja4 — reasons for JA4, searching by parts, licences
- https://fastly.com/blog/a-first-look-at-chromes-tls-clienthello-permutation-in-the-wild — effect of extension shuffling on JA3
- https://www.wireshark.org/docs/dfref/t/tls.html — JA3 (since 3.6) and JA4 (since 4.2) fields in Wireshark
