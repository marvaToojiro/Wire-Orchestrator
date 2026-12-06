---
name: ntp-and-clocks
description: "Checks NTP and the clock problems visible from the network. Use it when the person says «the computer's time is wrong», «NTP does not synchronise», «Kerberos clock skew error», «certificate not yet valid or expired but it is fine», «the time server does not answer»."
---

## When to use it
When a wrong clock is suspected: NTP not answering or answering badly, Kerberos logons refused because of the time, certificate validity errors.
It is not for precision PTP nor for measuring offsets below the millisecond: a capture is not precise enough.

## Procedure
1. `wire_packets {filter: "ntp", limit: 50}`: is there NTP traffic (UDP 123)? If not, the client is not even asking: see whether it resolves the server's name (`wire_names`).
2. `wire_fields {fields: ["ip.src", "ip.dst", "ntp.flags.mode", "ntp.flags.vn", "ntp.stratum"], filter: "ntp", group: true}`: who asks (mode 3) and who answers (mode 4), with which stratum. Windows often uses modes 1 and 2 instead of 3 and 4.
3. Requests without a response: `wire_packets {filter: "ntp.flags.mode == 3 && !ntp.response_in"}`. Many = server unreachable or UDP 123 blocked. Look also for `icmp.type == 3` towards the client.
4. Quality of the response: `wire_fields {fields: ["ip.src", "ntp.stratum", "ntp.flags.li", "ntp.refid", "ntp.rootdelay", "ntp.rootdispersion", "ntp.delta_time"], filter: "ntp.flags.mode == 4"}`. Stratum 1–15 and a leap indicator other than 3 = a synchronised server.
5. Kiss-of-death: `wire_packets {filter: "ntp.stratum == 0 && ntp.flags.mode == 4"}`. Open it with `wire_packet`: the Reference ID is a 4-letter code (RATE, DENY, RSTR).
6. Clock offset: on a response `wire_fields {fields: ["frame.time_utc", "ntp.org", "ntp.rec", "ntp.xmt"], filter: "ntp.flags.mode == 4", limit: 10}`. T1 = `ntp.org`, T2 = `ntp.rec`, T3 = `ntp.xmt`, T4 = time of the response packet. Offset ≈ ((T2 − T1) + (T3 − T4)) / 2; delay ≈ (T4 − T1) − (T3 − T2). It holds only if the capture is taken on the client.
7. Kerberos: `wire_stats {kind: "kerberos"}` and `wire_packets {filter: "kerberos.error_code == 37"}`. Open the error with `wire_packet`: `kerberos.stime` is the server's time; compare it with the `frame.time_utc` of the same packet.
8. TLS: `wire_packets {filter: "tls.alert_message.desc == 45 || tls.alert_message.desc == 42 || tls.alert_message.desc == 46"}`. Then on the Certificate packet of the same connection (`tls.handshake.type == 11`) use `wire_packet` and read notBefore and notAfter (`x509af.utcTime`). Compare them with the time of the capture.
9. Other clues about the servers' time: `wire_fields {fields: ["ip.src", "http.date", "frame.time_utc"], filter: "http.date", limit: 20}`.
10. Mark with `wire_mark` the request without a response, the kiss-of-death or the Kerberos error, with the computed offset in the comment.

## Filters and fields
- `ntp`, `udp.port == 123` — all NTP.
- `ntp.flags.mode == 3` client request; `ntp.flags.mode == 4` server response; `ntp.flags.mode == 1 || ntp.flags.mode == 2` symmetric mode; `ntp.flags.mode == 6`, `ntp.flags.mode == 7` control and private messages (not needed for the time).
- `ntp.stratum` — distance from the reference source. `ntp.flags.li == 3` — clock not synchronised.
- `ntp.refid` — the server's reference (in bytes). `ntp.refid == 52:41:54:45` = RATE; `ntp.refid == 44:45:4e:59` = DENY; `ntp.refid == 52:53:54:52` = RSTR.
- `ntp.org`, `ntp.rec`, `ntp.xmt`, `ntp.reftime` — the times inside the packet.
- `ntp.rootdelay`, `ntp.rootdispersion`, `ntp.ppoll`, `ntp.precision` — declared quality and polling interval.
- `ntp.response_in`, `ntp.request_in`, `ntp.delta_time` — request/response pairing and response time.
- `kerberos.error_code == 37` — clock skew too great. `kerberos.error_code == 33` — ticket not yet valid. `kerberos.stime`, `kerberos.ctime` — time of the server and of the client.
- `tls.alert_message.desc == 45` certificate expired; `tls.alert_message.desc == 42` bad certificate; `tls.alert_message.desc == 46` certificate unknown.
- `x509af.utcTime`, `x509af.notBefore`, `x509af.notAfter` — validity of the certificate.
- `http.date`, `frame.time_utc` — time declared by a web server, time of the capture.

## Reading the results
- Stratum 1 = server with its own source (GPS, atomic clock); 2–15 = synchronised down a chain; 16, or leap indicator 3, = the server itself is not synchronised and clients discard it.
- Kiss-of-death: RATE = the client asks too often and must slow down; DENY and RSTR = access refused, the client must stop.
- Kerberos tolerates 5 minutes of skew (the default). Beyond that, logon fails with error 37 even if password and network are fine.
- An NTP offset above about 128 ms makes the daemon correct with a step; above 1000 s many daemons refuse to correct and stop.
- Certificate «not yet valid»: the client's clock is behind notBefore. «Expired» with a notAfter in the future: the client's clock is ahead.
- NTP answers well but the clock stays wrong: see whether the client really polls (interval `ntp.ppoll`), or whether the offset is so large that the client rejects it.

## False positives and limits
- In client requests stratum 0 and indicator 3 are normal: judge these fields only in responses.
- T4 and `frame.time_utc` are the time of the capturing computer. If that is the wrong clock, all the others will look off by the same amount.
- The offset calculation assumes the outbound and return paths are equally slow; with asymmetric paths the error is up to half the delay.
- TLS alerts are visible only up to TLS 1.2; in TLS 1.3 alerts and certificates are encrypted. You only see the connection closing early.
- Kerberos error 25 (pre-authentication required) is normal and has nothing to do with the time.
- A single request without a response proves nothing: UDP gets lost. Several failed attempts are needed.
- Authenticated NTP or NTS: the basic content stays readable, the keys do not.

## Sources
- https://www.rfc-editor.org/rfc/rfc5905 — modes, stratum, leap indicator, kiss codes, offset and delay formulas
- https://wiki.wireshark.org/NTP — NTP port and filter in Wireshark
- https://www.ntp.org/documentation/4.2.8-series/clock/ — step (128 ms) and panic (1000 s) thresholds
- https://techcommunity.microsoft.com/blog/askds/kerberos-errors-in-network-captures/400066 — harmless Kerberos errors and KRB_AP_ERR_SKEW
- https://learn.microsoft.com/en-us/previous-versions/windows/it-pro/windows-server-2003/cc780011(v=ws.10) — 5-minute tolerance and unsynchronised clocks
- https://www.iana.org/assignments/tls-parameters/tls-parameters.xhtml — numbers of the TLS alerts about certificates
