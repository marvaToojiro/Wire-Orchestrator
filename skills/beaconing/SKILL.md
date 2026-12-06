---
name: beaconing
description: "Looks for command-and-control channels by recognising connections that repeat at regular intervals towards the same destination, with similar sizes, and tells them apart from updates, NTP and telemetry. Use it when they ask «is there a beacon?», «is this host calling home?», «why does it always connect there every so many seconds?»."
---

## When to use it
When a compromised host is suspected of contacting an outside server at a fixed rhythm, or when a rare destination shows up many times. A long capture is needed: at least a dozen repetitions, better hours. In a capture of a few minutes only fast beacons show. MITRE ATT&CK entries: T1071 (application protocols, .001 web, .004 DNS), T1573 (encrypted channel), T1571 (non-standard port), T1568 (dynamic resolution).

## Procedure
1. `wire_status`: duration of the capture. If it is under 10 minutes, say so: the absence of beacons proves nothing.
2. Count the connections per pair: `wire_fields {fields: ["ip.src","ip.dst","tcp.dstport"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0", group: true}`. The pairs with many connections to a single outside address are the candidates. For UDP and DNS: `wire_fields {fields: ["ip.src","dns.qry.name"], filter: "dns.flags.response == 0", group: true}`.
3. Give the destinations a name with `wire_names` and with `wire_fields {fields: ["ip.dst","tls.handshake.extensions_server_name"], filter: "tls.handshake.type == 1", group: true}`. Set aside the known and expected ones; keep the rare ones, those without a name, or those reached by a single host.
4. Measure the candidate's intervals: `wire_fields {fields: ["frame.time_relative","frame.time_delta_displayed","tcp.stream"], filter: "ip.src == <A> && ip.dst == <B> && tcp.flags.syn == 1 && tcp.flags.ack == 0", limit: 500}`. If the delta does not refer to the filtered packets only, work out the differences between consecutive `frame.time_relative` values yourself.
5. Judge the regularity: mean, minimum, maximum and deviation of the intervals. Deviation divided by mean under about 0.1 with dozens of connections = a machine's rhythm. With jitter (deliberate random variation) the deviation rises: up to about 0.3 it stays suspicious if the intervals all lie in a narrow band (for example 60 s ± 20 %). These are indicative values from practice, not official thresholds.
6. Measure the sizes: `wire_filter` on `ip.addr == <A> && ip.addr == <B>`, then `wire_conversations {layer: "tcp", only_displayed: true, sort: "start"}`. Nearly equal bytes at every connection, few packets, short duration: it is a check «is there anything for me?». One connection much larger than the others is a command or a transfer.
7. Look for the opposite shape too, a single very long connection: `wire_conversations {layer: "tcp", sort: "bytes"}` and look at the duration column. For a session that covers almost the whole capture: `wire_fields {fields: ["frame.time_relative","tcp.len"], filter: "tcp.stream == <N> && tcp.len > 0 && ip.src == <A>"}` and check whether the data leaves at a fixed rhythm.
8. `wire_io {interval_s: 60, only_displayed: true}` with the pair's filter applied: a beacon shows as equal steps, also at night and without user activity.
9. Gather the context: `wire_fields {fields: ["tls.handshake.ja3","tls.handshake.extensions_server_name","http.user_agent","http.request.uri"], filter: "ip.dst == <B> && (tls.handshake.type == 1 || http.request)", group: true}`. The same TLS fingerprint, the same path, the same user agent at every round strengthen the suspicion.
10. `wire_mark` on three or four consecutive connection starts with the interval in the comment. Report: internal host, destination (IP, name, port), mean interval and variation, typical size, number of repetitions, first and last.

## Filters and fields
- `tcp.flags.syn == 1 && tcp.flags.ack == 0` — start of each connection: it is the event to count and to time.
- `frame.time_relative`, `frame.time_delta_displayed`, `frame.time_epoch` — times to compute the intervals.
- `tcp.stream`, `tcp.len`, `ip.len` — flow number and sizes.
- `tls.handshake.extensions_server_name`, `tls.handshake.ja3`, `tls.handshake.ja4` — requested name and fingerprint of the TLS client.
- `http.host`, `http.request.uri`, `http.user_agent` — for clear-text HTTP beacons.
- `dns.qry.name`, `dns.flags.response == 0` — repeated DNS questions (beacon over DNS).
- `tcp.analysis.keep_alive`, `tcp.analysis.keep_alive_ack` — TCP keep-alives: they are harmless and must be left out of the count.
- `ntp` — NTP traffic, regular by nature.

## Reading the results
- Three signs together weigh more than one: regular interval, constant sizes, rare destination. One alone is not enough.
- Jitter shifts the intervals but usually not the sizes: if the times are scattered and the bytes nearly identical, it stays a candidate.
- A slow beacon (every hour) gives few samples: long captures are needed to tell.
- Surrounding signs: an IP address without a name, an unusual port, a self-signed certificate, activity also when the user is away, only one host of the network talking to that destination.
- Regularity says «program», not «malware». The conclusion comes from the destination and from the context.

## False positives and limits
- Regular by nature: NTP, update checks, antivirus and EDR, telemetry, cloud synchronisation, mail (IMAP IDLE, ActiveSync), push notifications, monitoring heartbeats, DHCP, connectivity checks, web tabs that reload.
- CDNs and large cloud services host both lawful traffic and C2: the address alone does not decide.
- With TLS the content is not visible. Behind a proxy all connections go to the proxy: look at `http.host` or the name in the CONNECT instead of the address.
- Lost connections or an interrupted capture create gaps that distort minimum and maximum: look at the most frequent value.
- The tools here do not compute statistics by themselves: you derive mean and deviation from the extracted values; for many candidates ask the person for an analysis with dedicated tools on flow logs.

## Sources
- https://activecm.github.io/threat-hunting-labs/beacons — procedure with time deltas and sizes per address pair; reading dispersion and skew.
- https://www.elastic.co/security-labs/identifying-beaconing-malware-using-elastic — characteristics (periodicity, constancy of bytes, jitter) and the warning that many lawful programs beacon.
- https://www.varonis.com/blog/jitter-trap — effect of jitter: intervals scattered in a band (60 s with 20 % give about 48–72 s) and sizes made variable.
- https://attack.mitre.org/techniques/T1071/ — technique and detection guidance (regular intervals, lopsided traffic, irregular ports).
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — how Wireshark recognises TCP keep-alives.
