---
name: icmp
description: "Reads the ICMP messages of a capture (ping and its times, destination unreachable and its codes, TTL exceeded and traceroute, redirects, «fragmentation needed»; a note on ICMPv6 and Neighbor Discovery). Use it when someone asks «why does the ping not answer?», «what does this unreachable mean?», «where does the traceroute stop?», «is there an MTU problem?»."
---

## When to use it
A ping that fails or is slow, connections refused or blocked, transfers that hang after opening, a suspected wrong path.
ICMP is how the network says what is wrong: it is worth a look even when the declared problem is about TCP or UDP.
It is not for a capture without ICMP (many firewalls drop it: its absence does not prove that all is well).

## Procedure
1. `wire_protocol_hierarchy`, then `wire_fields {fields: ["icmp.type", "icmp.code"], filter: "icmp", group: true}`: which messages there are and how many.
2. Ping: `wire_stats {kind: "icmp"}` gives requests, replies, loss and minimum, mean and maximum times. For the detail: `wire_fields {fields: ["ip.src", "icmp.seq", "icmp.resptime"], filter: "icmp.type == 0"}`. `icmp.resptime` is in milliseconds. On a local network less than a few milliseconds is expected; what counts most is whether the time is stable or jumps.
3. Requests without a reply: `wire_packets {filter: "icmp.type == 8 && !icmp.resp_in"}`. Look at whether the losses are scattered (noisy line, rate limit) or continuous (host off or filter).
4. Unreachable: `wire_fields {fields: ["ip.src", "icmp.code", "ip.dst"], filter: "icmp.type == 3", group: true}`. `ip.src` here is who reports the error; the first `ip.dst` is who receives it.
5. Open an example with `wire_packet {number}`: inside the message there is the start of the original packet (IP header and first 8 bytes), so you can read destination, protocol and ports of the failed attempt. Tie the error to the right flow with those ports.
6. MTU: `wire_fields {fields: ["ip.src", "icmp.mtu"], filter: "icmp.type == 3 && icmp.code == 4"}`. The router says the packet is too big and cannot be fragmented, and gives the maximum size. Check whether the sender then sends smaller packets. If the connection opens and then stalls on large packets, and these messages are not there, suspect a firewall dropping them.
7. Traceroute: `wire_fields {fields: ["ip.src", "icmp.code"], filter: "icmp.type == 11", group: true}`. Each sender is a router of the path. For the order of the hops look at the TTL of the probes: `wire_fields {fields: ["ip.ttl", "ip.dst"], filter: "ip.ttl < 30 && (icmp.type == 8 || udp.dstport >= 33434)", limit: 200}`. The probes start with TTL 1, 2, 3… and the end is a ping reply or a «port unreachable» from the destination.
8. Redirect: `wire_fields {fields: ["ip.src", "icmp.redir_gw", "icmp.code"], filter: "icmp.type == 5", group: true}`. The gateway tells the host to use another router (`icmp.redir_gw`) on the same network. Check that whoever sends it really is the host's gateway.
9. ICMPv6, if there is IPv6: `wire_fields {fields: ["icmpv6.type", "icmpv6.code"], filter: "icmpv6", group: true}`. Types 133–137 are Neighbor Discovery, 1 unreachable, 2 packet too big, 3 time exceeded, 128/129 ping.
10. `wire_mark` on the messages that explain the fault (the first unreachable, the «fragmentation needed», the last hop that answers) and `wire_filter {filter: "icmp.type == 3 || icmp.type == 11 || icmp.type == 5"}` to show them.

## Filters and fields
- `icmp.type == 8` ping request, `icmp.type == 0` reply; `icmp.seq`, `icmp.ident` — sequence number and identifier.
- `icmp.resptime > 100` — replies above 100 ms; `icmp.resp_in` — packet of the reply; `icmp.resp_not_found` — the «no response seen» note.
- `icmp.type == 3` — destination unreachable. Codes: 0 network, 1 host, 2 protocol, 3 port, 4 fragmentation needed, 9 and 10 network or host prohibited, 13 communication administratively prohibited.
- `icmp.type == 3 && icmp.code == 3` — closed port (the normal answer to UDP towards a port without a service).
- `icmp.type == 3 && icmp.code in {9, 10, 13}` — blocked by rule (firewall or access list).
- `icmp.type == 3 && icmp.code == 4`, `icmp.mtu` — packet too big and allowed size; `ip.flags.df == 1` — packets with fragmentation forbidden.
- `icmp.type == 11` — time exceeded: code 0 TTL ran out in transit, code 1 fragment reassembly timed out.
- `icmp.type == 5`, `icmp.redir_gw` — redirect and suggested router.
- `ip.ttl == 1`, `ip.ttl < 5`, `udp.dstport >= 33434 && udp.dstport <= 33534` — traceroute probes (the UDP ones usually use these ports).
- `icmp.type == 8 && data.len > 64` — ping with an unusually large payload.
- `icmpv6.type in {133, 134, 135, 136, 137}` — Neighbor Discovery; `icmpv6.nd.ns.target_address`, `icmpv6.nd.na.target_address` — address looked for or advertised; `icmpv6.nd.ra.router_lifetime`, `icmpv6.opt.prefix` — router advertisements.
- `icmpv6.type == 2`, `icmpv6.mtu` — packet too big on IPv6; `icmpv6.resptime` — ping time on IPv6 (ms).

## Reading the results
- Codes 0 and 1 come from a router: it has no route or the host does not answer ARP. Codes 2 and 3 come from the host itself: it is on, but that service is not there.
- Codes 9, 10, 13: someone forbids the traffic on purpose. The address of whoever sends the error tells which device.
- Code 4 is needed for things to work: if it is blocked, connections open but stop on large data.
- Traceroute: a hop that does not answer while the following ones do is not a fault (the router limits or does not send these messages). What counts is the last hop that answers and whether the destination is reached.
- Redirect: occasional is a routing hint; repeated points to a badly configured gateway on the host. From an address that is not the gateway it is suspicious.
- On IPv6, Neighbor Discovery does ARP's job: a solicitation (135) with source `::` is the duplicate address check; an unexpected router advertisement (134) is the equivalent of a rogue DHCP server.

## False positives and limits
- Many hosts and firewalls do not answer ping by choice: no reply does not mean the host is off. Verify with other traffic of the same host.
- Routers generate ICMP errors at low priority and with a rate limit: high times or losses towards an intermediate router do not measure the traffic crossing it.
- «Port unreachable» after a program closed its port (for example DNS responses arriving late) is normal noise.
- The response time depends on the capture point: it is exact only when capturing near whoever sends the ping.
- The capture shows only the errors passing there: an error sent to another host or dropped earlier is not visible.
- A ping with a lot of data can be a legitimate MTU test; it is not enough to speak of a hidden channel.

## Sources
- https://www.rfc-editor.org/rfc/rfc792 — types and codes, who sends them, content of the original packet in the errors, when a redirect is sent.
- https://www.iana.org/assignments/icmp-parameters/icmp-parameters.xhtml — full list of the codes (including 9, 10, 13).
- https://wiki.wireshark.org/Internet_Control_Message_Protocol — Wireshark's support and basic filter.
- https://www.rfc-editor.org/rfc/rfc4861 — Neighbor Discovery messages and their numbers, content of the router advertisements.
- https://blog.cloudflare.com/path-mtu-discovery-in-practice — «fragmentation needed» blocked by firewalls and connections that hang (read in summary).
- https://kb.wisc.edu/uwsysnet/41690 — traceroute hops that do not answer because of router limits (read in summary).
