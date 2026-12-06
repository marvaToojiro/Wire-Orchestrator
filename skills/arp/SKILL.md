---
name: arp
description: "Analyses ARP traffic (resolution, gratuitous ARP, duplicate IP addresses, signs of ARP spoofing or poisoning, ARP storms and scans). Use it when someone says «there is an address conflict», «is someone pretending to be the gateway?», «the network is flooded with ARP», «who is scanning the network?»."
---

## When to use it
Duplicate address warnings, connections to the gateway dropping now and then, suspected interception on the local network, a lot of broadcast traffic.
It is not for problems between different networks: ARP lives only inside the local segment. The capture must be taken on that segment.

## Procedure
1. `wire_protocol_hierarchy` and `wire_status`: how much of the traffic is ARP and whether there are expert notices. In a quiet network ARP is a tiny fraction.
2. `wire_expert_info`: look for the duplicate IP address notice. Then `wire_packets {filter: "arp.duplicate-address-detected"}`. Wireshark flags it when it sees the same IP associated with two different MACs.
3. Build the IP → MAC table: `wire_fields {fields: ["arp.src.proto_ipv4", "arp.src.hw_mac"], filter: "arp", group: true, limit: 500}`. Look for an IP that appears with several MACs (conflict or spoofing) and a MAC that appears with many IPs (router or proxy ARP, or poisoning).
4. For each IP with two MACs open the packets with `wire_packet {number}`: `arp.duplicate-address-frame` points to the packet with the earlier association. See which MAC came first and which one insists.
5. Unsolicited replies: `wire_packets {filter: "arp.opcode == 2"}` and check whether the matching request comes before. Replies repeated every few seconds, without a request, telling a victim «I am the gateway» are the signature of poisoning. They often come in pairs: one to the victim and one to the gateway.
6. Gratuitous ARP: `wire_fields {fields: ["arp.src.proto_ipv4", "arp.src.hw_mac"], filter: "arp.isgratuitous == 1", group: true}`. One or two announcements at power-on or after a change are normal. The same host sending them all the time needs explaining.
7. Inconsistency between layers: `wire_packets {filter: "arp && eth.src != arp.src.hw_mac"}`. The MAC of the Ethernet frame differing from the one declared inside ARP is rare in honest traffic.
8. Scans: `wire_fields {fields: ["arp.src.proto_ipv4", "arp.src.hw_mac"], filter: "arp.opcode == 1 && arp.isgratuitous == 0", group: true}`, then for the top one `wire_fields {fields: ["arp.dst.proto_ipv4"], filter: "arp.opcode == 1 && arp.src.hw_mac == <mac>", limit: 300}`. Requests for many addresses in sequence (.1, .2, .3…) within a few seconds are a scan.
9. Storms: `wire_io {interval_s: 1, filter: "arp"}`. Hundreds of ARPs a second, repeated identically, suggest a network loop or a faulty device. See whether they are always the same packets with `wire_fields {fields: ["arp.src.hw_mac", "arp.dst.proto_ipv4"], filter: "arp.opcode == 1", group: true}`.
10. `wire_mark` on the evidence packets (first correct association, first conflicting association, an example of an unsolicited reply) and `wire_filter {filter: "arp.duplicate-address-detected || arp.isgratuitous == 1"}` to show them to the person.

## Filters and fields
- `arp` — all ARP; `arp.opcode == 1` requests, `arp.opcode == 2` replies.
- `arp.src.hw_mac`, `arp.src.proto_ipv4` — MAC and IP of the speaker; `arp.dst.proto_ipv4` — IP looked for; `arp.dst.hw_mac` — declared destination MAC.
- `arp.duplicate-address-detected` — notice of an IP seen with two MACs; `arp.duplicate-address-frame` — packet of the earlier use; `arp.seconds-since-duplicate-address-frame` — seconds elapsed since then.
- `arp.isgratuitous == 1` — gratuitous ARP (speaker and target have the same IP).
- `arp.isprobe == 1` — probe: a request with sender IP 0.0.0.0, used to check that an address is free.
- `arp.isannouncement == 1` — announcement after the probes.
- `arp.opcode == 2 && eth.dst == ff:ff:ff:ff:ff:ff` — replies sent to everyone.
- `arp.opcode == 1 && eth.dst != ff:ff:ff:ff:ff:ff` — requests addressed to one host only (checking an entry already known).
- `arp && eth.src != arp.src.hw_mac` — frame MAC different from the declared MAC.
- `arp.packet-storm-detected` — storm notice. It appears only if the person turns on in Wireshark Preferences → Protocols → ARP/RARP → «Detect ARP request storms» (default: off; threshold 30 packets in 100 ms).

## Reading the results
- Address conflict: two MACs claim the same IP, usually with probes and announcements, and it is settled in a few seconds (one of the two gives up). A host that wants an address sends 3 probes 1–2 seconds apart, then 2 announcements.
- Poisoning: a MAC sends unsolicited, repeated replies for the IP of the gateway (or of a server), addressed to precise victims. The same MAC ends up associated with several IPs. The real owner keeps answering with its own MAC, so the association «flips».
- Legitimate change: a single gratuitous announcement, then the old MAC stays silent for good (card replaced, failover to a standby node).
- Scan: a single sender, many IPs looked for in order, few replies.
- Storm: very high volume and identical packets; usually a network fault, not an attack.

## False positives and limits
- Redundant pairs (VRRP, HSRP, clusters) move an IP from one MAC to the other with gratuitous ARPs: it is their job.
- Proxy ARP: a router answers with its own MAC for many IPs. A MAC with many IPs is not necessarily hostile.
- A DHCP server reassigning an address, or a laptop moving from cable to Wi-Fi, produces a harmless «duplicate».
- Routers, inventory and monitoring systems run regular ARP scans.
- On a switch you see the broadcasts but not the replies addressed to other hosts: poisoning aimed at a victim may not show unless you capture from the victim or from a mirror port.
- ARP has no authentication: the capture says which MAC sent what, not who is behind it. Finding the physical port needs the switch's table.
- IPv6 does not use ARP: there look at Neighbor Discovery (skill `icmp`).

## Sources
- https://www.rfc-editor.org/rfc/rfc5227 — ARP probes and announcements, number and timing, how a conflict is recognised and defended.
- https://wiki.wireshark.org/Gratuitous_ARP — what gratuitous ARP is, how it looks, legitimate uses.
- https://attack.mitre.org/techniques/T1557/002/ — ARP cache poisoning and detection guidance.
- https://osqa-ask.wireshark.org/questions/58016/how-to-detect-arp-spoofing/ — use of `arp.duplicate-address-detected` and caution about normal updates.
