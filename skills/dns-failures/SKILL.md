---
name: dns-failures
description: "Finds why name resolution fails or is slow (NXDOMAIN, SERVFAIL, REFUSED, queries without a response, retries, slow or truncated responses). Use it when someone says «DNS is not working», «sites do not open», «resolution is slow», «it takes ages to start»."
---

## When to use it
A name does not resolve, pages start late, an application gives «host not found» errors, or the DNS server is suspected of not answering.
It is not needed if the name resolves at once and the delay comes afterwards (TCP connection, TLS, slow server): in that case DNS is innocent.
For a suspected tunnel or exfiltration over DNS use the skill `dns-tunnelling`.

## Procedure
1. `wire_status` and `wire_protocol_hierarchy`: check that there is DNS in the capture. If it is missing altogether, the client may use encrypted DNS (DoH on 443, DoT on 853) or the capture point does not see port 53: say so and stop.
2. `wire_stats {kind: "dns"}`: look at the ratio between queries and responses, the distribution of rcodes and of query types. Many more queries than responses means responses lost or not captured.
3. `wire_fields {fields: ["ip.dst"], filter: "dns.flags.response == 0", group: true}`: find out which servers the client asks. Then the same with `ip.src` and the filter `dns.flags.response == 1` to see who really answers. A server that receives queries and does not appear among those answering is the first suspect.
4. Errors: `wire_fields {fields: ["dns.flags.rcode", "dns.qry.name", "ip.src"], filter: "dns.flags.response == 1 && dns.flags.rcode != 0", group: true}`. Note which names fail, with which code and from which server.
5. Queries without a response: `wire_packets {filter: "dns.flags.response == 0 && !dns.response_in"}`. For each one see whether a repetition follows a few seconds later: `wire_packets {filter: "dns.retransmission"}`. A client usually retries after 1–5 seconds and then moves on to the next server.
6. Slowness: `wire_fields {fields: ["dns.time", "dns.qry.name", "ip.src"], filter: "dns.time > 0.1"}`. `dns.time` is in seconds. Above 0.1 s is worth a look, above 1 s is certainly slow. Compare the servers with each other: if only one is slow, the problem is that server or the road to it.
7. Truncation: `wire_packets {filter: "dns.flags.truncated == 1"}`. After a truncated response the client must ask again over TCP: check with `wire_packets {filter: "dns && tcp"}`. If the repetition over TCP is not there or the connection to port 53 does not open, the long response never arrives.
8. Unexpected responses: `wire_packets {filter: "dns.unsolicited"}` (responses without a query seen) and responses from an address other than the one asked (compare the lists of step 3). Check also `wire_packets {filter: "icmp.type == 3 && icmp.code == 3 && udp.port == 53"}`: «port unreachable» means no DNS service is listening on that server.
9. For a name that gives trouble open a query/response pair with `wire_packet {number}`: read the flags, the answers, the TTLs (`dns.resp.ttl`) and the server that answered. Compare it with a resolution that went well for the same client.
10. `wire_mark` on the key packets (first query without a response, response with an error, slowest response) with a comment saying what they prove. Show the picture to the person with `wire_filter {filter: "dns.flags.rcode != 0 || dns.retransmission || dns.time > 1"}`.

## Filters and fields
- `dns.flags.response == 0` / `dns.flags.response == 1` — queries only / responses only.
- `dns.flags.rcode != 0` — responses with an error; `dns.flags.rcode == 3` NXDOMAIN, `dns.flags.rcode in {2, 5}` SERVFAIL and REFUSED.
- `dns.flags.response == 1 && dns.flags.rcode == 0 && dns.count.answers == 0` — a «no error» but empty response (the name exists, that record type does not).
- `dns.flags.response == 0 && !dns.response_in` — queries for which the capture shows no response.
- `dns.retransmission` — repeated query or response; `dns.retransmit_request_in` points to the original packet.
- `dns.time > 0.5` — responses that arrived after more than half a second; `dns.response_to` leads to the query.
- `dns.flags.truncated == 1`, `dns && tcp` — truncation and the switch to TCP.
- `dns.unsolicited` — response without a matching query.
- `dns.qry.name == "example.com"`, `dns.qry.name contains "example"`, `dns.id == 0x1234` — isolating a name or a transaction.
- `dns.resp.ttl < 30` — records with a very short life; `dns.qry.type`, `dns.a`, `dns.aaaa`, `dns.cname` — type asked and answers.
- `dns && !mdns && !llmnr` — removes local resolution, which has rules of its own.

## Reading the results
- NXDOMAIN (3): the name does not exist. Often it is a typo, a search suffix added by the system, or an internal name asked to a public server.
- SERVFAIL (2): the server did not manage to resolve. Typical causes: authoritative servers unreachable, DNSSEC validation failed, broken forwarding.
- REFUSED (5): the server refuses by policy. Typical when the client is not allowed to use it.
- No response and retries: loss on the path, a filter on port 53, or a server that is off. If the second server answers after the retries, the user only sees «slowness».
- Slow but correct response: the server had to resolve from scratch (empty cache) or is overloaded. A single slow response followed by fast ones for the same name is normal.
- Truncated response without a TCP follow-up: a firewall blocks DNS over TCP or large UDP responses.
- TTLs of a few seconds make queries repeat often: it is a choice of whoever runs the domain, not a fault.

## False positives and limits
- Isolated NXDOMAINs are normal: browser probes, search suffixes, reverse lookups (PTR) that have no record.
- A query «without a response» may have its response outside the capture: the capture ended first, or the capture point sees one direction only. Always say so.
- `dns.time` is computed at the capture point: near the client it measures network plus server, near the server almost only the server.
- A and AAAA pairs sent together are not retries. The same identifier reused can confuse `dns.retransmission`.
- mDNS (port 5353) and LLMNR have no server: the absence of a response there is normal.
- With DoH or DoT the content is not visible: the capture cannot say which name failed.

## Sources
- https://www.rfc-editor.org/rfc/rfc1035 — meaning of the rcodes, truncation bit, the 512-byte limit over UDP.
- https://isc.sans.edu/diary/Debugging+DNS+response+times+with+tshark/32592/ — using `dns.time` to rank slow responses and compare servers.
- https://www.packetsafari.com/blog/2022/02/23/analyzing-dns-in-wireshark — pairing query and response, retries, caution about queries without a response.
- https://unit42.paloaltonetworks.com/dns-tunneling-how-dns-can-be-abused-by-malicious-actors/ — normal behaviour of DNS (cache, retries, switch to TCP).
