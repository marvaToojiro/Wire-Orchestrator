---
name: top-talkers
description: "Finds who uses the most bandwidth, towards where, with which protocol and at which moments. Use it when the person asks «who is saturating the line», «who talks the most», «top talkers», «what is eating the bandwidth», or wants a baseline of normal traffic."
---

## When to use it
The network is slow for everyone, the line is saturated, the data bill is unexpected, or a picture of normal traffic is needed to compare against later.
It is not for understanding why a single connection is slow: for that use `network-or-application`.

## Procedure
1. `wire_status`: note the duration D of the capture in seconds. Every volume must be divided by D to become a rate: average bit/s = bytes × 8 / D.
2. `wire_endpoints {layer: "ip", sort: "bytes", limit: 15}`: the top ones by total bytes, with sent and received apart. Repeat with `layer: "ipv6"` if the hierarchy shows IPv6. Work out each one's share of the total.
3. `wire_conversations {layer: "ip", sort: "bytes", limit: 15}`: the pairs. An address can be first because it talks to many (server, proxy, resolver) or because of one heavy pair: this is where it shows.
4. `wire_conversations {layer: "tcp", sort: "bytes", limit: 15}` and `layer: "udp"`: the single connections with their ports. The low or well-known port tells the service. `wire_stats {kind: "ip_destinations"}` sums up destinations and ports.
5. `wire_protocol_hierarchy`: share of bytes per protocol. `wire_names` to give a name (DNS, SNI, HTTP host) to the addresses at the top of the list.
6. `wire_io {interval_s: 1}` (for long captures pick an interval that gives 50–200 rows): look for peaks and steps. Note the start and end of each peak.
7. For each peak: `wire_filter {filter: "frame.time_relative >= 120 && frame.time_relative < 130"}` with your own times, then `wire_conversations {layer: "ip", sort: "bytes", only_displayed: true}` and `wire_protocol_hierarchy {only_displayed: true}`: who and what was there at that moment.
8. To follow one address over time: `wire_filter {filter: "ip.addr == 192.0.2.10"}` and `wire_io {interval_s: 1, only_displayed: true}`. Flat, continuous traffic: a copy, a backup, streaming. Regular bursts: synchronisations or periodic checks.
9. `wire_stats {kind: "packet_lengths"}`: many large packets mean transfers; many small ones mean interactive traffic, voice, scans or acknowledgements.
10. Background noise: `wire_packets {filter: "eth.dst.ig == 1", limit: 20}` for broadcast and multicast. Then clear the filter with `wire_filter {filter: ""}` and mark with `wire_mark` one packet of each conversation worth showing.

## Filters and fields
- `ip.addr == 192.0.2.10` — all the traffic from or to an address; `ip.src`, `ip.dst` for one direction only.
- `ip.addr == 10.0.0.0/8` — a whole network.
- `frame.time_relative >= 120 && frame.time_relative < 130` — a time window, in seconds from the start.
- `tcp.stream == 0`, `udp.stream == 0` — one conversation only.
- `frame.len` — length of the packet on the wire; `tcp.len` — application data only.
- `eth.dst.ig == 1` — broadcast and multicast; `eth.dst == ff:ff:ff:ff:ff:ff` — broadcast only.
- `ip.dst == 224.0.0.0/4` — IPv4 multicast.
- `tcp.port in {80, 443, 8000..8100}` — a group of ports.
- `ip.dsfield.dscp` — class of service, if the network uses it to give priority.
- `wire_fields {fields: ["ip.src", "ip.dst", "tcp.dstport"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0", group: true}` — who opens the most connections and towards where (it counts connections, not bytes).

## Reading the results
- Count bytes, not packets: a thousand acknowledgements weigh less than ten full segments.
- Look at the direction. Many bytes received by a client: it downloads. Many sent: it uploads (backup, synchronisation, or data leaving that is worth explaining).
- One address above half of the total is the first suspect; many addresses with similar shares mean widespread use, not a culprit.
- The average hides the peaks: a line can be saturated for 10 seconds a minute with a low average. What counts is the maximum of `wire_io` compared with the capacity of the line.
- Many short connections to many destinations from one address: that is not bandwidth, it is a scan or an application that retries.
- Baseline: note, per time of day, average and peak bytes/s, the top five addresses, the shares per protocol. Without a comparison with a normal period you cannot say a value is anomalous.

## False positives and limits
- You only see what passes the capture point. On an access port the first is always that machine; behind a NAT or a proxy all users share one address.
- Volume is not capacity: knowing that the line is saturated requires knowing its speed. Ask the person.
- With a duplicated capture (a mirror of both ingress and egress) volumes are doubled; with dropped packets they are underestimated. Check first with `first-look`.
- Local captures with frames larger than 1514 bytes: the bytes are right, the packet count is lower than the real one.
- Backups, updates and video calls are legitimate top talkers. Ask before calling them a problem.
- Encrypted or tunnelled traffic (VPN, `esp`, `gre`) shows only the two ends of the tunnel, not who is inside.

## Sources
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatConversations.html — columns of the conversations and limiting to the displayed filter.
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatHierarchy.html — share of bytes and bit/s per protocol.
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatIOGraphs.html — traffic per interval and values that can be computed.
- https://www.wireshark.org/docs/man-pages/tshark.html — the `conv`, `endpoints`, `io,stat` statistics, destinations and lengths.
- https://osqa-ask.wireshark.org/questions/25575/sort-by-bandwidth-used-and-show-ip-addressnetwork-name — volume versus bandwidth: divide by time.
- https://www.golinuxcloud.com/measure-bandwidth-wireshark/ — sorting endpoints by bytes and reading the graph over time.
- https://wiki.wireshark.org/CaptureSetup/Ethernet — what each capture point sees.
