---
name: mtu-and-fragmentation
description: "Analyses packet size problems, that is MTU, IP fragmentation, MSS, Path MTU Discovery and «black holes» where large packets vanish. Use it when the person says «it connects but then hangs», «small pages work and downloads do not», «it works without the VPN», «ping goes through but the transfer does not»."
---

## When to use it
Connections that open and then stop at the first large send, faults that appeared with a VPN, a tunnel or PPPoE, DNS or VoIP failing only with large responses.
It is not needed if the connection does not open at all: for that use `tcp-handshake`.

## Procedure
1. Which MSS the two ends declare: `wire_fields {fields: ["ip.src", "ip.dst", "tcp.options.mss_val"], filter: "tcp.flags.syn == 1", group: true}`. 1460 (IPv4) and 1440 (IPv6) are full Ethernet. Less points to a narrower path or to a device that lowered the value.
2. How large the packets that really pass are: `wire_stats {kind: "packet_lengths"}` and `wire_fields {fields: ["ip.src", "ip.len"], filter: "ip.len > 1400", group: true}`. One direction never exceeding a certain size while the other does is a clue.
3. Look for the «too big» messages: `wire_packets {filter: "icmp.type == 3 && icmp.code == 4 || icmpv6.type == 2"}`. If there are any, `wire_packet` on one: `icmp.mtu` (or `icmpv6.mtu`) gives the accepted size, `ip.src` says which router refused, and inside is the start of the discarded packet.
4. Does the sender adapt after the message? `wire_fields {fields: ["frame.time_relative", "ip.len", "tcp.seq"], filter: "tcp.stream == N && ip.src == 10.0.0.1 && tcp.len > 0"}` with the sender's address: the packets must shrink to within `icmp.mtu`.
5. Black hole: `wire_fields {fields: ["tcp.stream", "ip.src", "ip.len", "tcp.analysis.rto"], filter: "tcp.analysis.retransmission && tcp.len > 1300"}`. Handshake succeeded, small packets acknowledged, the first full segment retransmitted several times with waits that double and no ICMP message: the «too big» message is blocked somewhere.
6. Check the DF bit: `wire_fields {fields: ["ip.src", "ip.flags.df"], filter: "ip.len > 1400", group: true}`. With DF at 1 routers cannot fragment and must give notice. With DF at 0 they fragment.
7. Fragments: `wire_packets {filter: "ip.flags.mf == 1 || ip.frag_offset > 0"}` and `wire_packets {filter: "ipv6.fraghdr"}`. Who fragments and for which protocol: `wire_fields {fields: ["ip.src", "ip.dst", "ip.proto"], filter: "ip.flags.mf == 1 || ip.frag_offset > 0", group: true}`.
8. Do all the fragments arrive? `wire_packets {filter: "ip.fragment.count"}` shows the reassembled packets. First fragments without `ip.reassembled_in` mean the following ones are missing.
9. `wire_mark` on: the SYN with the MSS, the first large segment lost, its retransmissions, the ICMP if any.

## Filters and fields
- `tcp.options.mss_val` — MSS declared in the SYN. `tcp.flags.syn == 1 && tcp.options.mss_val < 1400` — reduced values.
- `ip.len`, `ipv6.plen` — length of the IP packet (for IPv6 without the 40 bytes of header).
- `ip.flags.df == 1` — fragmenting forbidden. `ip.flags.mf == 1`, `ip.frag_offset > 0` — fragments.
- `icmp.type == 3 && icmp.code == 4` — «fragmentation needed but DF is set»; `icmp.mtu` — MTU of the next hop.
- `icmpv6.type == 2` — «packet too big» in IPv6; `icmpv6.mtu`.
- `ip.reassembled_in`, `ip.fragment.count`, `ip.reassembled.length` — reassembly of the fragments.
- `ip.fragment.overlap`, `ip.fragment.toolongfragment` — anomalous fragments.
- `ipv6.fraghdr`, `ipv6.fraghdr.more`, `ipv6.fraghdr.offset` — IPv6 fragmentation.
- `(ip.flags.mf == 1 || ip.frag_offset > 0) && udp` — fragmented UDP (large DNS, VoIP, tunnels).
- `frame.len > 1514` — frames beyond normal Ethernet: a card that segments after the capture, or jumbo frames.
- `pppoes`, `gre`, `vxlan`, `esp` — encapsulations that take room away from the packet.

## Reading the results
- The largest TCP segment is the MTU minus 40 bytes in IPv4 (minus 60 in IPv6). PPPoE brings the MTU to 1492; tunnels and VPNs lower it further. IPv6 does not go below 1280.
- Healthy path: either the MSS is already right for the narrowest hop, or an ICMP «too big» appears and right after it the packets shrink.
- Black hole: large packets with DF set that are never acknowledged, no ICMP, a connection that stalls after the first request or at the first long response. Typical with HTTPS: TCP handshake succeeded, then the server's certificate never arrives.
- ICMP present but the sender does not adapt: the message reaches the capture point and not the sender (a filter further on, a load balancer delivering it to the wrong server) or the sender ignores it.
- `icmp.mtu` at 0: an old router that does not give the size; the sender must proceed by trial.
- IPv4 fragments with DF at 0: it works but it costs, and many firewalls and NATs drop the fragments after the first because they carry no ports. Large UDP failing «at random» is often this.
- In IPv6 only the sender fragments: a router cannot.
- After a few retransmissions the sender sends smaller segments on its own and they pass: it has a probing mechanism that works around the black hole. It works, but with seconds of delay at every connection.

## False positives and limits
- Capture on the machine itself: packets of tens of thousands of bytes are normal, the card splits them afterwards. They indicate neither jumbo frames nor a wrong MTU.
- Fragmentation in itself is not a fault. It becomes one if fragments get lost.
- The missing ICMP may be missing only in the capture: from one side you do not see what is blocked before getting there.
- The MSS in the SYN may have been rewritten by a device along the path: it is a deliberate correction, not an error.
- Proving a black hole requires seeing the large packet leave one side and not arrive at the other: two captures. The practical test is a ping with DF and growing size, which the person must run.
- Wireshark reassembles IPv4 fragments by default: the upper protocol appears only in the last fragment.

## Sources
- https://www.rfc-editor.org/rfc/rfc1191.txt — Path MTU Discovery: DF, ICMP type 3 code 4, MTU field, old routers.
- https://www.rfc-editor.org/rfc/rfc2923.txt — black holes: symptoms, causes, MSS and PMTUD.
- https://www.rfc-editor.org/rfc/rfc8201.txt — PMTUD in IPv6 and connections that open and then hang.
- https://www.rfc-editor.org/rfc/rfc8900.txt — why fragmentation is fragile (firewalls, NAT, load balancers).
- https://www.rfc-editor.org/rfc/rfc4821.txt — probing the size without ICMP.
- https://www.rfc-editor.org/rfc/rfc9293.txt — default MSS and how it is computed.
- https://blog.cloudflare.com/path-mtu-discovery-in-practice/ — ICMP lost behind load balancers, advertised MSS, minimum MTUs.
- https://wiki.wireshark.org/CaptureSetup/Offloading — frames larger than the MTU in local captures.
