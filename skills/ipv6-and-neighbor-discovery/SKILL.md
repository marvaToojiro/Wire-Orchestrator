---
name: ipv6-and-neighbor-discovery
description: "Analyses IPv6 in the capture (router advertisements, neighbor discovery, duplicate addresses, SLAAC and DHCPv6, tunnels, dual stack). Use it when the person says «IPv6 does not work», «the computer does not get an IPv6 address», «there is an IPv6 router I do not know», «sites are slow to open but then work», «duplicate IPv6 address»."
---

## When to use it
When the capture holds IPv6 and the question is about address configuration, who acts as router, reachability or the choice between IPv4 and IPv6.
It is not for the problems of a single application on top of IPv6: there the TCP, DNS and TLS skills apply.

## Procedure
1. `wire_protocol_hierarchy` and `wire_endpoints {layer: "ipv6"}`: how much IPv6 there is and who uses it. Only `fe80::` addresses = nobody has a global address.
2. `wire_fields {fields: ["icmpv6.type"], filter: "icmpv6", group: true}`: 133 router solicitation (RS), 134 router advertisement (RA), 135 neighbor solicitation (NS), 136 neighbor advertisement (NA), 1 destination unreachable, 2 packet too big.
3. Routers present: `wire_fields {fields: ["eth.src", "ipv6.src", "icmpv6.nd.ra.router_lifetime", "icmpv6.nd.ra.flag.m", "icmpv6.nd.ra.flag.o", "icmpv6.nd.ra.flag.prf", "icmpv6.opt.prefix"], filter: "icmpv6.type == 134", group: true}`. Each different row is a different router or configuration. Ask the person which routers are expected.
4. Detail of an RA with `wire_packet`: prefix option (length, A and L flags, lifetimes), MTU, DNS (option 25). A flag = 1 on a /64 prefix: the clients make their own address (SLAAC). M = 1: addresses over DHCPv6. Only O = 1: DHCPv6 gives only DNS and the like.
5. RS without RA: `wire_packets {filter: "icmpv6.type == 133 || icmpv6.type == 134"}`. Repeated solicitations without advertisements = no IPv6 router on the segment, or advertisements filtered.
6. Duplicate addresses (DAD): `wire_fields {fields: ["eth.src", "icmpv6.nd.ns.target_address"], filter: "icmpv6.type == 135 && ipv6.src == ::"}`. For each address probed look for a reply: `wire_packets {filter: "icmpv6.nd.na.target_address == <address>"}`. An NA towards `ff02::1` right after, or another NS from `::` with a different MAC for the same address, = duplicate.
7. Neighbor resolution: `wire_packets {filter: "icmpv6.type == 135 && ipv6.src != ::"}`. Repeated NSs for the same target without an NA = that neighbor (often the router) does not answer.
8. DHCPv6: `wire_fields {fields: ["ipv6.src", "dhcpv6.msgtype", "dhcpv6.iaaddr.ip", "dhcpv6.status_code"], filter: "dhcpv6"}`. Full exchange: 1 Solicit → 2 Advertise → 3 Request → 7 Reply. Only 11 (Information-request) and 7 = DHCPv6 without addresses. Repeated Solicits = no server.
9. Tunnels: `wire_packets {filter: "ip.proto == 41 || teredo || udp.port == 3544", limit: 20}` and `wire_packets {filter: "ipv6.addr == 2002::/16 || ipv6.addr == 2001::/32", limit: 20}`.
10. Dual stack: `wire_stats {kind: "dns"}` to see A and AAAA queries; then `wire_packets {filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0"}` and compare the IPv6 and IPv4 attempts towards the same service. Mark with `wire_mark` the unexpected RA, the duplicate or the IPv6 SYN without a response.

## Filters and fields
- `ipv6`, `icmpv6`, `icmpv6.type >= 133 && icmpv6.type <= 137` — IPv6, and all of neighbor discovery.
- `icmpv6.type == 134` — router advertisements. `icmpv6.nd.ra.router_lifetime == 0` — a router saying it is no longer a default gateway.
- `icmpv6.nd.ra.flag.m`, `icmpv6.nd.ra.flag.o`, `icmpv6.nd.ra.flag.prf` — DHCPv6 for addresses, for the rest, preference (1 = high).
- `icmpv6.opt.prefix`, `icmpv6.opt.prefix.length`, `icmpv6.opt.prefix.flag.a`, `icmpv6.opt.prefix.flag.l`, `icmpv6.opt.prefix.valid_lifetime`, `icmpv6.opt.prefix.preferred_lifetime` — advertised prefix.
- `icmpv6.opt.linkaddr`, `icmpv6.opt.mtu`, `icmpv6.opt.type == 25` — declared MAC, MTU, DNS in the RA.
- `icmpv6.type == 135 && ipv6.src == ::` — duplicate address probe. `icmpv6.nd.ns.target_address`, `icmpv6.nd.na.target_address` — address looked for or advertised.
- `icmpv6.nd.na.flag.s`, `icmpv6.nd.na.flag.o`, `icmpv6.nd.na.flag.r` — NA sent in response, overriding, from a router.
- `ipv6.hlim != 255 && icmpv6.type >= 133 && icmpv6.type <= 137` — messages that do not come from the local segment (to be discarded, suspicious).
- `ipv6.dst == ff02::1` all nodes; `ipv6.dst == ff02::2` all routers; `ipv6.dst == ff02::1:2` DHCPv6 servers.
- `ipv6.src_slaac_mac` — MAC derived from an old-style SLAAC address (EUI-64).
- `dhcpv6`, `dhcpv6.msgtype`, `dhcpv6.iaaddr.ip`, `dhcpv6.status_code`, `udp.port == 546 || udp.port == 547`.
- `ip.proto == 41`, `ipv6.src_6to4_gw_ipv4`, `ipv6.addr == 2002::/16` — 6to4 and IPv6 inside IPv4. `teredo`, `udp.port == 3544`, `ipv6.src_ts_ipv4`, `ipv6.addr == 2001::/32` — Teredo. `ipv6.addr == 64:ff9b::/96` — NAT64.
- `dns.qry.type == 28` AAAA queries; `dns.qry.type == 1` A queries; `dns.aaaa` responses with IPv6 addresses.
- `ipv6 && tcp.flags.syn == 1 && tcp.flags.ack == 0 && tcp.analysis.retransmission` — IPv6 connections that do not start.

## Reading the results
- Unexpected RA: a MAC the person does not recognise as a router, a prefix different from the official one, high preference, or a `2002:` prefix (typical of a Windows PC with connection sharing). The clients adopt it as gateway: connections lost or intermittent.
- Several routers with different prefixes = clients with several addresses and an unpredictable choice of gateway.
- DAD: normally a single NS from `::` per address, without a reply within about 1 second. A reply = the address is not used.
- Healthy dual stack: AAAA and A queries almost together; the IPv6 SYN first; if it gets no response within about 250 ms IPv4 starts too and whoever completes first wins. IPv6 SYN always without a response + IPv4 working = IPv6 advertised but broken: slow opening «but then it works».
- ICMPv6 type 2 (packet too big) is necessary: if it is filtered, large connections stall.
- 6to4 or Teredo tunnels in a network that has native IPv6, or should not have it, must be reported: they bypass the IPv4 controls.

## False positives and limits
- Many NS/NA are normal: each node periodically rechecks its neighbors with direct (not multicast) NSs.
- Several addresses per interface are normal: link-local, stable, temporary ones for privacy.
- Unsolicited NAs towards `ff02::1` happen without duplicates too (card change, failover): it counts only if a probe NS for the same address follows.
- On a switch you see only multicast and your own traffic: NAs directed to others do not appear, and certain RAs directed to a single client escape.
- If the capture starts after the client came up, RS, DAD and DHCPv6 are not there: ask to capture while the card reconnects.
- The capture does not say whether a router is authorised: only whoever runs the network knows.
- `2001::/32` is Teredo; other addresses starting with `2001:` are normal global addresses.

## Sources
- https://www.rfc-editor.org/rfc/rfc4861 — RS/RA/NS/NA messages, flags, hop limit 255, prefix option
- https://www.rfc-editor.org/rfc/rfc4862 — SLAAC and duplicate address detection
- https://www.rfc-editor.org/rfc/rfc6104 — rogue router advertisements: causes, symptoms, detection
- https://www.rfc-editor.org/rfc/rfc8305 — Happy Eyeballs: order of the DNS queries and the 250 ms delay
- https://www.wireshark.org/docs/dfref/i/icmpv6.html — names of the ICMPv6 fields (then checked on the installed Wireshark)
- https://www.rfc-editor.org/rfc/rfc8415 — DHCPv6 message types
