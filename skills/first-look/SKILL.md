---
name: first-look
description: "First pass over a capture you do not know, to understand what it contains, where it was taken and whether it is complete. Use it when the person says «have a look at this capture», «what is in here», «where do I start», or before any more targeted analysis."
---

## When to use it
At the start of any work on a file or on a capture just stopped, when you do not yet know what to look for.
It also helps when the numbers do not add up and you suspect the capture is incomplete or taken at the wrong point.
It is not needed if the person has already pointed at a precise flow or packet: go to the specific skill.

## Procedure
1. `wire_status`: note the number of packets, the duration (first and last time) and the counts of expert notices. A few seconds or a few hundred packets limit every conclusion.
2. `wire_protocol_hierarchy`: which protocols are there and in what proportion. The percentages add up to more than 100 %, that is normal: each packet counts for all its layers. A lot of `data` under TCP or UDP means traffic Wireshark does not recognise (unusual port, encrypted, or a flow caught midway).
3. `wire_conversations {layer: "ip", sort: "bytes", limit: 15}`, then `layer: "tcp"` and `layer: "udp"`: who talks to whom, how much and for how long. See whether the bytes go in both directions.
4. `wire_endpoints {layer: "ip", sort: "bytes"}` and `wire_names`: give a name to the most active addresses.
5. `wire_expert_info {min_severity: "note"}`: read the groups, not the single packets. Separate the notices that speak about the capture (segments not captured) from those that speak about the network (retransmissions, zero window, resets).
6. Where it was taken. `wire_stats {kind: "ip_ttl"}` or `wire_fields {fields: ["ip.src", "ip.ttl"], filter: "tcp.flags.syn == 1", group: true}`: whoever starts with a TTL of exactly 64, 128 or 255 has crossed no router, so it sits on the same segment as the capture point (or is the capturing machine). Each router takes 1 away.
7. Confirm with the timing of the handshake: `wire_fields {fields: ["tcp.stream", "tcp.flags.str", "frame.time_relative", "tcp.time_delta"], filter: "tcp.flags.syn == 1 || tcp.time_relative < 1", limit: 60}`. A long wait between SYN and SYN/ACK and an immediate ACK: you are near the client. An immediate SYN/ACK and an ACK that is late: you are near the server. Two similar waits: you are in the middle.
8. Capture taken on the machine itself: `wire_packets {filter: "frame.len > 1514"}` (packets larger than the network carries: the card splits them after the capture) and `wire_packets {filter: "eth && frame.len < 60"}` (outgoing frames without padding). They appear in one direction only: that direction starts from the capturing machine.
9. One side or two: in `wire_conversations` at the TCP layer, conversations with data in one direction only and zero in the other point to a one-way capture (a port mirror configured for one direction, an asymmetric path). `wire_packets {filter: "tcp.analysis.ack_lost_segment"}` in large numbers confirms it.
10. Completeness: `wire_packets {filter: "frame.cap_len < frame.len", limit: 5}` (packets cut by the capture limit), `tcp.analysis.lost_segment` (gaps in the sequence numbers), `wire_fields {fields: ["tcp.completeness.str"], filter: "tcp", group: true}` (how many conversations have a beginning and an end). Close by telling the person, in three lines: what is there, where it was taken, what is missing.

## Filters and fields
- `frame.cap_len < frame.len` — packet saved only in part (snaplen): the content beyond the cut is not there.
- `tcp.analysis.ack_lost_segment` — an ACK acknowledges data the capture does not have: the capturer lost it, not the network.
- `tcp.analysis.lost_segment` — a jump forward in the sequence numbers: real loss or an incomplete capture.
- `tcp.completeness` — sum of SYN 1, SYN/ACK 2, ACK 4, data 8, FIN 16, RST 32. `tcp.completeness == 7` is the handshake alone; `tcp.completeness.str` gives the same in letters.
- `ip.ttl`, `ipv6.hlim` — hops left; they serve to estimate the distance from the sender.
- `frame.len > 1514`, `eth && frame.len < 60` — signs of a local capture.
- `frame.interface_name` — interface of each packet, if the file records it (pcapng).
- `vlan`, `gre`, `vxlan`, `erspan` — encapsulations that reveal a remote mirror or a tunnel.
- `_ws.malformed` — packets Wireshark cannot read to the end.

## Reading the results
- Many «ACKed unseen segment» with few retransmissions: the capture lost packets. Loss percentages computed afterwards do not hold.
- «Previous segment not captured» followed by the retransmission of the same stretch: real loss, which happened before the capture point.
- `tcp.completeness.str` almost always without SYN: the capture started with connections already open. MSS, window scale and iRTT are missing; the computed windows are unreliable.
- Every packet appears twice a few microseconds apart, with the same `ip.id`: a port mirror copying ingress and egress, or two VLANs. They are not retransmissions.
- Client TTL full and server TTL reduced: capture on the client side; the opposite for the server side.

## False positives and limits
- Packets dropped during the capture are written only in the file's properties. Ask the person to open Statistics › Capture File Properties and read the line of dropped packets per interface; the classic pcap format does not keep it.
- «Not captured» notices at the start of the file are normal: the capture started in the middle of the flows.
- Checksum validation is off by default; «wrong» checksums on outgoing packets in a local capture are an effect of the card, not a fault.
- The starting TTL is inferred (64, 128, 255 are the common values): a device may use others.
- A port mirror alters times slightly and drops packets under load: do not mistake its gaps for network loss.

## Sources
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatSummary.html — what the capture file properties show.
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatHierarchy.html — columns of the hierarchy and why the percentages exceed 100.
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatConversations.html — conversations, start and duration.
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — meaning of the TCP notices and of `tcp.completeness`.
- https://wiki.wireshark.org/CaptureSetup/Ethernet — capture points (host, mirror, tap) and their flaws.
- https://wiki.wireshark.org/CaptureSetup/Offloading — giant frames and checksums in local captures.
- https://blog.packet-foo.com/2014/05/the-drawbacks-of-local-packet-captures/ — signs of a capture taken on the machine.
- https://osqa-ask.wireshark.org/questions/43100/how-to-locate-wireshark-location-using-trace-file — TTL and handshake timing to locate the capture.
