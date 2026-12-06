---
name: port-scans
description: "Recognises reconnaissance and scans in a capture (SYN, connect, FIN/NULL/Xmas, UDP, ICMP and ARP sweeps) and tells them apart from legitimate monitoring. Use it when they ask «is someone scanning the network?», «who is trying all these ports?», «why do I see so many SYNs or RSTs?»."
---

## When to use it
When a host opens connections to many ports or many addresses, when there are many SYNs without a response, many RSTs or many «port unreachable». It also serves to understand what the scanner discovered. It is not for analysing an attack that already succeeded on a service: for that move on to the skills about the protocol. MITRE ATT&CK entries: T1046 (network service discovery), T1018 (remote system discovery), T1595 (active scanning from outside).

## Procedure
1. `wire_status` and `wire_protocol_hierarchy`: duration of the capture and weight of TCP without data, ICMP and ARP. A scan produces many small packets and few bytes.
2. `wire_fields {fields: ["ip.src","ip.dst"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0", group: true}`: who opens connections and towards whom. Look for a source that dominates.
3. For the suspect source: `wire_fields {fields: ["ip.dst","tcp.dstport"], filter: "ip.src == <IP> && tcp.flags.syn == 1 && tcp.flags.ack == 0", group: true, limit: 500}`. Many different ports on a single host = vertical scan. The same port on many hosts = horizontal scan (sweep). Rule of thumb, not an official threshold: more than 20–30 distinct ports or hosts in a few seconds or minutes deserves attention; hundreds or a thousand ports (the default set of many scanners) leave little doubt.
4. Look at the responses: `wire_fields {fields: ["tcp.srcport"], filter: "ip.dst == <IP> && tcp.flags.syn == 1 && tcp.flags.ack == 1", group: true}` lists the ports found open; `tcp.flags.reset == 1 && ip.dst == <IP>` the closed ones. In a scan the SYNs without a response and the RSTs far outnumber the SYN/ACKs.
5. Tell SYN scan and connect scan apart on the open ports with `wire_packets {filter: "ip.addr == <IP> && tcp.completeness == 35"}`: SYN, SYN/ACK and then RST without completing (value 35 = 1+2+32) points to a «half-open» scan. A complete handshake and an immediate close without data (`tcp.completeness.data == 0` with `tcp.completeness.syn-ack == 1`) points to a connect scan.
6. Look for anomalous flag combinations: `wire_packets {filter: "tcp.flags in {0x000, 0x001, 0x029}"}` (NULL, FIN only, Xmas). An isolated FIN outside an existing connection is not normal.
7. UDP: `wire_fields {fields: ["ip.dst","udp.dstport"], filter: "ip.src == <IP> && udp", group: true}` and then `icmp.type == 3 && icmp.code == 3` towards the source: many different UDP ports with empty datagrams (`udp.length == 8`) and many «port unreachable» responses.
8. Host sweeps: `wire_fields {fields: ["ip.src","ip.dst"], filter: "icmp.type in {8, 13, 17}", group: true}` for pings to many addresses; `wire_fields {fields: ["arp.src.proto_ipv4","arp.dst.proto_ipv4"], filter: "arp.opcode == 1 && !arp.isgratuitous", group: true}` for ARP requests in sequence over the whole subnet.
9. `wire_io {interval_s: 1}` after `wire_filter` on the source: rhythm (a burst, or slow and constant) and the moment it starts and ends.
10. `wire_mark` on the first and on the last packet of the scan and on one SYN/ACK for each port found open, with a comment. Report: source, targets, type, time range, open ports discovered.

## Filters and fields
- `tcp.flags.syn == 1 && tcp.flags.ack == 0` — connection attempts (first SYN).
- `tcp.flags.syn == 1 && tcp.flags.ack == 1` — an open port answering.
- `tcp.flags.reset == 1` — refusals and abrupt closes.
- `tcp.flags == 0x000`, `tcp.flags == 0x001`, `tcp.flags == 0x029` — NULL, FIN only, Xmas (FIN+PSH+URG).
- `tcp.completeness` — summary of the conversation: 1 SYN only, 33 SYN and RST, 35 SYN, SYN/ACK, RST. It holds for the whole conversation, not for the single packet.
- `tcp.analysis.retransmission && tcp.flags.syn == 1` — SYNs repeated because nobody answers (filtered port).
- `tcp.window_size_value`, `tcp.options.mss_val`, `ip.ttl` — fingerprint of the tool: SYNs all alike, a small window (for example 1024) and none of the usual options are typical of a scanner, not of an operating system.
- `icmp.type == 3 && icmp.code == 3` — closed UDP port; other codes (1, 2, 9, 10, 13) point to a filter.
- `icmp.type == 8`, `icmp.type == 13`, `icmp.type == 17` — ping, timestamp request, mask request.
- `arp.opcode == 1`, `arp.dst.proto_ipv4`, `arp.src.proto_ipv4` — ARP requests and the addresses looked for.

## Reading the results
- Open port: SYN → SYN/ACK. Closed: SYN → RST. Filtered: SYN repeated without a response, or ICMP type 3.
- NULL, FIN and Xmas: a closed port answers RST, an open one stays silent. Windows and some devices always answer RST, so the result is worth little.
- UDP: silence means «open or filtered»; only the ICMP response says «closed». UDP scans are slow because hosts limit their ICMP responses.
- Ports in sequence or in random order but all different, regular timing, identical packets: it is a tool. A few well-known ports (80, 443, 445, 3389) on many hosts: a targeted search for a service.
- What matters most is what answered: the list of open ports is what the scanner learned.

## False positives and limits
- Corporate vulnerability scanners, monitoring systems, inventory, load balancers with health checks: the same look. Ask whether the source is one of these before raising the alarm.
- Clients retrying towards a server that is off produce many SYNs, but towards a single port and a single host.
- Peer-to-peer applications, discovery of printers and services, the ARP of a router or of a DHCP server touch many hosts without being reconnaissance.
- A slow scan (one attempt every few minutes) does not show in a short capture. A capture taken on a single host shows only the part that concerns it; behind NAT the real source is hidden.
- If the capture is in one direction only, the responses are missing: do not conclude «filtered» without seeing both directions.

## Sources
- https://nmap.org/book/man-port-scanning-techniques.html — what shows on the network for each kind of scan and how open, closed and filtered ports answer.
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — meaning of the `tcp.completeness` values.
- https://attack.mitre.org/techniques/T1046/ — technique and detection guidance (rapid connections to many services or hosts).
- https://osqa-ask.wireshark.org/questions/3303/tcp-stealth-scan-display-filter/ — flag filters for «stealth» scans.
- https://www.infosecmatter.com/?p=11946 — table of filters for SYN, NULL, Xmas, UDP, ICMP and ARP sweeps (cross-checked with the other sources).
- https://www.wireshark.org/docs/dfref/t/tcp.html — names of the TCP fields.
