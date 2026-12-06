---
name: tcp-handshake
description: "Analyses how TCP connections open: initial latency (iRTT), negotiated options (MSS, window scale, SACK), SYNs without a response, resets and refused connections. Use it when the person says «it does not connect», «connection refused», «it times out», «how far is the server» or «the connection starts slowly»."
---

## When to use it
Connections that do not open, that open late or that drop at once; or to measure the network distance between the two ends.
It is not for a capture that starts with the connection already open: without a SYN there is nothing to read here.

## Procedure
1. Overall picture: `wire_fields {fields: ["tcp.completeness.str"], filter: "tcp", group: true}`. The letters say what the capture saw for each connection (SYN, SYN/ACK, ACK, data, FIN, RST). SYN only: no response. SYN plus RST: refused.
2. List the openings: `wire_fields {fields: ["tcp.stream", "ip.src", "ip.dst", "tcp.dstport", "tcp.options.mss_val", "tcp.options.wscale.shift", "tcp.options.sack_perm", "tcp.window_size_value"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0"}`.
3. The responses: same fields with the filter `tcp.flags.syn == 1 && tcp.flags.ack == 1`. Compare SYN and SYN/ACK of the same connection.
4. Latency: `wire_fields {fields: ["tcp.stream", "ip.dst", "tcp.analysis.initial_rtt"], filter: "tcp.analysis.initial_rtt", group: true}`. It is the time from the SYN to the final ACK, that is about one full round trip, wherever the capture point is.
5. Where the delay is: `wire_fields {fields: ["tcp.stream", "tcp.flags.str", "tcp.time_delta"], filter: "tcp.stream == N && tcp.time_relative < 1"}`. Look at the two waits: SYN→SYN/ACK and SYN/ACK→ACK.
6. Repeated SYNs: `wire_packets {filter: "tcp.analysis.retransmission && tcp.flags.syn == 1"}`. Group by destination: `wire_fields {fields: ["ip.dst", "tcp.dstport"], filter: "tcp.analysis.retransmission && tcp.flags.syn == 1 && tcp.flags.ack == 0", group: true}`.
7. Refusals: `wire_fields {fields: ["ip.src", "tcp.srcport"], filter: "tcp.flags.reset == 1 && tcp.seq == 1 && tcp.ack == 1", group: true}`: RST in direct response to a SYN, so a closed port or a filter that refuses. Also look for `wire_packets {filter: "icmp.type == 3"}`: a router or a firewall declaring the destination unreachable.
8. Resets after the opening: `wire_packets {filter: "tcp.flags.reset == 1 && tcp.completeness.str contains \"D\""}`. Open the packet with `wire_packet` and look at who sends it and what comes before it.
9. Mark with `wire_mark` the SYN and its response (or the last SYN without a response) for each case to show.

## Filters and fields
- `tcp.flags.syn == 1 && tcp.flags.ack == 0` — the client's SYN. `tcp.flags.syn == 1 && tcp.flags.ack == 1` — the server's SYN/ACK.
- `tcp.analysis.initial_rtt` — iRTT, present in the packets of the connections whose full handshake is in the capture. `tcp.analysis.initial_rtt > 0.2` — connections with a round trip above 200 ms.
- `tcp.options.mss_val` — declared maximum segment size. `tcp.flags.syn == 1 && tcp.options.mss_val < 1400` — low values.
- `tcp.options.wscale.shift`, `tcp.options.wscale.multiplier` — window scale (shift from 0 to 14).
- `tcp.options.sack_perm` — SACK permitted. `tcp.options.timestamp.tsval` — TCP timestamps in use.
- `tcp.window_size_scalefactor` — factor applied: `-1` unknown (SYN not captured), `-2` scaling not used.
- `tcp.completeness == 7` — handshake only; `tcp.completeness == 1` — SYN only; `tcp.completeness == 33` — SYN and RST.
- `tcp.connection.syn`, `tcp.connection.synack`, `tcp.connection.rst` — the same events as expert notes.
- `tcp.analysis.reused_ports` — new SYN on the same ports as an earlier connection.
- `icmp.type == 3` — destination unreachable; the code inside the packet tells why.

## Reading the results
- SYN repeated at doubling intervals (about 1, 2, 4 seconds; 3 seconds on older systems) without a response: the SYN or the response is lost. Typical causes: a firewall dropping silently, a host that is off, wrong routing on the way back.
- SYN followed at once by RST: the host is reachable but nobody listens on that port, or a firewall refuses explicitly.
- Repeated SYN/ACK: the server answered but does not see the final ACK. It is lost towards the server.
- On the client side, SYN→SYN/ACK is almost the whole iRTT. On the server side SYN/ACK→ACK is. If on the server side the SYN/ACK is late, it is the server (overload, full connection queue), not the network.
- iRTT as an order of magnitude: under 1 ms same local network, from a few to tens of ms same region, above 100 ms an intercontinental or satellite leg. It is the baseline against which to compare every other time.
- MSS 1460 (IPv4) or 1440 (IPv6) is normal Ethernet. Lower values point to tunnels, VPNs, PPPoE or a device lowering the MSS. The smaller of the two declared applies.
- Window scale and SACK work only if both sides declare them. Scale missing on one side: window at most 65535 bytes, slow on long, fast paths. SACK missing: recovery from loss is slower.
- The window written in the SYN and in the SYN/ACK is never scaled.

## False positives and limits
- Wireshark calls a repeated SYN a «retransmission» too: it is not data loss, it is a missing response.
- Scans and availability checks produce many SYNs without a follow-up and many RSTs: they are intended. Ask whether a check is running.
- An RST instead of a FIN after a complete exchange is often a hasty close by browsers and load balancers, not an error.
- A firewall or a proxy in the middle can answer in place of the server: an iRTT much lower than expected and a different TTL between SYN/ACK and data give it away.
- The options can be rewritten along the path: from one capture point you see what passes there, not what the other end sent.
- From one side alone you cannot tell whether the SYN was lost on the way out or the SYN/ACK on the way back: a capture near the server is needed.

## Sources
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — `tcp.completeness`, reused ports, role of the iRTT in the analysis.
- https://www.rfc-editor.org/rfc/rfc9293.txt — handshake, when an RST is sent, default MSS and its calculation.
- https://www.rfc-editor.org/rfc/rfc7323.txt — window scale and timestamps: only in the SYN, both must declare them, maximum 14.
- https://www.rfc-editor.org/rfc/rfc6298.txt — initial timer of 1 second (3 in the past) and doubling.
- https://osqa-ask.wireshark.org/questions/43100/how-to-locate-wireshark-location-using-trace-file — handshake waits and TTL according to the capture side.
- https://leanpub.com/read/practical-wireshark/chapter-9-tcp-under-the-microscope-handshakes-retransmissions-and-sequence-analysis — SYN without a response versus RST, filters on completeness.
- https://blog.packet-foo.com/2013/06/spurious-retransmissions/ — repeated SYNs flagged as retransmissions and repeated SYN/ACKs.
