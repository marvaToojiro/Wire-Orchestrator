---
name: timeline
description: "Rebuilds the timeline of an incident from a capture (first contact, DNS resolution, connection, transfer), correlating the flows of the same host and marking the evidence with packet number and time. Use it when someone asks «what happened and in which order?», «rebuild the sequence», «when did it start?», «give me the chronology for the report»."
---

## When to use it
There is already a suspicion (a host, a domain, a time, an alert) and the facts must be put in order with the evidence.
It is not for finding out whether there is a problem: first the anomaly is found with the other skills, then it is put in order here.
The capture must cover the period: what happened before the first packet cannot be rebuilt.

## Procedure
1. `wire_status`: note the file name, the number of packets, the time of the first and of the last packet. It is the window inside which the whole reconstruction holds. Ask the person which time zone they work in: report the times in UTC, or state the zone.
2. Identify the main actor: `wire_endpoints {layer: "ip"}` to find the internal host. Then give it a name: `wire_fields {fields: ["dhcp.option.hostname", "dhcp.hw.mac_addr", "dhcp.option.requested_ip_address"], filter: "dhcp.option.dhcp == 3"}`; failing that `wire_packets {filter: "nbns"}` and `wire_fields {fields: ["kerberos.CNameString"], filter: "kerberos.CNameString", group: true}` for the user. Use IP, MAC and name together: one alone is not enough.
3. Overview in time order: `wire_packets {filter: "(http.request or tls.handshake.type eq 1 or (tcp.flags.syn eq 1 and tcp.flags.ack eq 0) or dns) and !(ssdp) and ip.addr == <host>", limit: 300}`. It is the skeleton: each row is a resolution, a connection attempt or a request.
4. `wire_io {interval_s: 60, filter: "ip.addr == <host>"}`: find the moments when the traffic changes (peaks, start of regular activity). Narrow the interval around the peaks.
5. For each important destination build the chain. Resolution: `wire_fields {fields: ["frame.time_utc", "dns.qry.name", "dns.a"], filter: "dns.flags.response == 1 && dns.a == <ip>"}`. First contact: `wire_packets {filter: "ip.dst == <ip> && tcp.flags.syn == 1 && tcp.flags.ack == 0", limit: 5}`. The first SYN must come after the DNS response: if there is no resolution before it, the address was already known to the host (cache, or written in the program) and this must be said.
6. What passed: `wire_conversations {layer: "tcp", sort: "start"}` gives start, duration and bytes in the two directions for each flow. Many bytes towards the outside mean upload, towards the inside download. For clear-text content `wire_follow_stream {protocol: "tcp", stream: <n>, max_bytes: 4000}`; for the requests `wire_stats {kind: "http_requests"}`.
7. End of the flows: `wire_packets {filter: "tcp.stream == <n> && (tcp.flags.fin == 1 || tcp.flags.reset == 1)"}`. Note who closes and how.
8. Correlation: look for the link between events close in time. A file downloaded at 10:02 and a new connection towards a never-seen domain at 10:03 from the same host are probably cause and effect. Look for the same indicators (domain, IP, name in the certificate) on other hosts with `wire_names` and `wire_packets {filter: "ip.addr == <ip>"}`.
9. For each event of the sequence `wire_mark {numbers: [n], comment: "T1 10:02:07 UTC — first resolution of <domain>"}`. Number the events (T1, T2…) and write in the comment what that packet proves. With `wire_filter {filter: "frame.comment"}` the person sees only the marked packets.
10. Hand over the table: UTC time, packet number, source → destination, event, evidence or deduction. Separate the facts observed from the hypotheses. Propose `wire_save_file` as `.pcapng` to keep the comments.

## Filters and fields
- `frame.number`, `frame.time_utc`, `frame.time_relative`, `frame.time_epoch` — number, UTC time, seconds from the start, time in absolute seconds.
- `frame.time_relative >= 10 && frame.time_relative <= 20` — a time window; `frame.time >= "2024-01-01 10:00:00"` — from a time onwards (in the time zone of the analysing computer).
- `ip.addr == 10.0.0.5`, `eth.addr == 00:11:22:33:44:55` — everything about one host.
- `tcp.flags.syn == 1 && tcp.flags.ack == 0` — connection attempts; `tcp.flags.fin == 1 || tcp.flags.reset == 1` — closes.
- `tcp.stream == 5`, `udp.stream == 5` — one flow; `tcp.time_relative` — time from the start of the flow; `tcp.completeness` — whether the flow was seen from opening to close.
- `dns.qry.name`, `dns.a`, `dns.aaaa`, `dns.a == 10.0.0.9` — name asked and addresses obtained; who resolved towards a given IP.
- `http.request`, `http.host`, `http.request.full_uri`, `http.request.method == "POST"`, `http.user_agent`, `http.response.code` — clear-text requests.
- `tls.handshake.type == 1`, `tls.handshake.extensions_server_name` — start of an encrypted session and name of the server requested.
- `tcp.len > 0` — only packets with data; `frame.len` — size.
- `dhcp.option.hostname`, `nbns`, `kerberos.CNameString` — name of the host and of the user.
- `frame.comment` — packets with a comment (the marked ones).

## Reading the results
A typical sequence: the host gets its address (DHCP) → resolves a name → opens the connection → makes a request and receives a file → shortly after talks to new destinations, sometimes at regular intervals → possibly uploads data.
- The time of an event is that of the packet proving it: the SYN for the connection, the request for the action, the last packet with data for the end of the transfer.
- An «incomplete» flow (without the opening) was already running when the capture started: the real start is earlier and unknown.
- Connection attempts without a response are events too: they tell what the host tried to do.
- Write «observed» when a packet shows it, «deduced» when you derive it from the order of the facts.

## False positives and limits
- Closeness in time is not cause: updates, telemetry and synchronisation always run and fall next to everything by chance.
- The times are those of the clock of the capturing machine. If it was wrong or in the wrong zone, the whole line is shifted: compare it with an event of known time before crossing it with other logs.
- Wireshark shows the times in the zone of whoever looks; the file normally keeps them in UTC. Two people in different zones see different hours for the same packet.
- Captures merged from several points can have packets out of order or doubled: check the order with the TCP sequence numbers, not only with the time.
- In encrypted sessions you see when, with whom and how much, not what. Extracting the transferred files requires the person to use File → Export Objects in Wireshark.
- The capture sees only the network: what was executed on the host must be confirmed with the host's logs.

## Sources
- https://unit42.paloaltonetworks.com/using-wireshark-display-filter-expressions/ — overview filter (web requests, SYN, DNS) and order for reviewing the traffic.
- https://unit42.paloaltonetworks.com/using-wireshark-identifying-hosts-and-users/ — identifying host and user with DHCP, NBNS, Kerberos.
- https://unit42.paloaltonetworks.com/wireshark-tutorial-emotet-infection/ — example of reconstructing an infection in sequence with times.
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTimestamps.html — origin and precision of the timestamps.
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTimezones.html — UTC in the file, local time on screen, wrong clocks.
- https://www.wireshark.org/docs/wsug_html_chunked/ChWorkTimeFormatsSection.html — time display formats.
