---
name: dns-tunnelling
description: "Looks in a capture for the signs of a tunnel or of data exfiltration over DNS, from a defender's point of view. Use it when someone asks «is there a DNS tunnel?», «is someone taking data out through DNS?», «why does this host make so many strange queries?»."
---

## When to use it
There is a lot of DNS traffic from a single host, very long or unreadable names, many TXT queries, or a security alert that mentions DNS.
It is not for resolution failures (use `dns-failures`). It applies only to your own networks or those you are authorised to analyse.

## Procedure
1. `wire_stats {kind: "dns"}`: look at the query types. In a normal network A, AAAA, HTTPS and PTR dominate. High shares of TXT, NULL, CNAME, MX or KEY asked by ordinary clients are the first sign.
2. `wire_fields {fields: ["ip.src"], filter: "dns.flags.response == 0 && !mdns", group: true}`: who makes the most queries. A host making many more than the others (order of magnitude: over 1000 an hour, above all towards a single domain) is the first to examine.
3. Long names: `wire_fields {fields: ["dns.qry.name.len", "dns.qry.name", "ip.src"], filter: "dns.flags.response == 0 && dns.qry.name.len > 50", limit: 200}`. The protocol limit is 63 characters per label and 255 per name: tunnels get close to it to carry more data.
4. Unique subdomains: `wire_fields {fields: ["dns.qry.name"], filter: "dns.flags.response == 0 && ip.src == <host>", group: true, limit: 500}`. Group by eye per registered domain (the last two or three labels). Dozens or hundreds of different names, each asked only once, under the same domain: that is the most solid sign.
5. Look at the shape of the labels: letters and digits mixed with no recognisable words, hexadecimal only, or a base32/base64 alphabet. Several long labels in a row (`dns.count.labels > 5`) strengthen the suspicion.
6. Unusual types: `wire_fields {fields: ["dns.qry.type", "dns.qry.name", "ip.src"], filter: "dns.flags.response == 0 && dns.qry.type in {10, 16}", group: true}`. Then the large responses: `wire_fields {fields: ["dns.resp.type", "dns.resp.len", "dns.qry.name"], filter: "dns.flags.response == 1 && dns.resp.len > 100"}`. Incoming data travels in bulky TXT, NULL or CNAME records.
7. Rhythm: `wire_io {interval_s: 10, filter: "dns.qry.name contains \"<domain>\""}`. A continuous flow or one at regular intervals (for example one query every 30 seconds, day and night) points to a program, not a person.
8. Servers: `wire_fields {fields: ["ip.dst"], filter: "dns.flags.response == 0 && ip.src == <host>", group: true}`. Queries sent straight to an outside server, skipping the network's resolver, are a rule violation to report. Beware: almost all tunnels work through the internal resolver as well.
9. Cross-check: does the host have other traffic to that domain? `wire_names` and `wire_conversations {layer: "ip"}`. Bursts of DNS queries to a domain that are never followed by a connection («orphan queries») weigh in favour of a tunnel.
10. `wire_packet {number}` on two or three examples to check by hand, then `wire_mark` on the evidence (first query to the domain, an example of a long name, a bulky response) and `wire_filter {filter: "dns.qry.name contains \"<domain>\""}` to show them.

## Filters and fields
- `dns.qry.name.len > 50` — queried name longer than 50 characters (a field computed by Wireshark).
- `dns.count.labels > 5` — names with many labels.
- `dns.qry.type in {10, 16}` — NULL (10) and TXT (16) queries; `dns.qry.type == 255` — ANY.
- `dns.resp.type == 5`, `dns.cname` — CNAME responses and their content; `dns.txt`, `dns.txt.length > 100`, `dns.null` — TXT and NULL content.
- `dns.resp.len > 100` — response records with a lot of data; `dns && udp.length > 300` — large DNS messages over UDP.
- `dns.qry.name contains "example.com"` — all the traffic towards a domain.
- `dns.qry.name matches "[a-z0-9]{30,}"` — labels of 30 or more alphanumeric characters in a row.
- `dns.flags.rcode == 3` — NXDOMAIN (some tools produce a great many).
- `dns && tcp` — DNS over TCP (tunnels use it for large messages).
- `ip.src`, `ip.dst`, `frame.time_delta_displayed` — who talks to whom and the gap between one displayed packet and the next.

## Reading the results
No sign is enough on its own. The picture is strong when at least three of these add up: a single destination domain; a great many subdomains never repeated; long, meaningless labels; rare record types; high volume or a regular rhythm; no other traffic to that domain.
- Outgoing data: long names in the queries, small responses.
- Incoming data: short queries, large TXT/NULL/CNAME responses.
- Only the sign of life of a malicious program: a few short queries at fixed intervals. This is the hardest case to see.
Always report: source host, domain, number of distinct names, time range, record types, and what you could NOT verify.

## False positives and limits
- Content delivery networks (CDNs) use long names with random strings. Usually, though, the names repeat and an HTTPS connection follows.
- Antivirus and security products ask for a file's reputation by putting its hash in the name. Anti-spam filters query blocklists over DNS. These are «good» tunnels: recognise them from the vendor's domain.
- Legitimate TXT: SPF, DKIM, domain verifications, service discovery (mDNS/DNS-SD). Mass reverse PTR lookups from monitoring systems.
- The tools do not compute entropy: the judgement «random» is by eye. Say it as an estimate. The 50-character threshold is a rule of thumb, not a standard.
- The capture cannot tell how long a domain has been registered nor what is in the encoded data.
- If the capture is taken after the resolver, all the queries seem to come from the resolver: the real host is not visible.
- With DoH/DoT the DNS is not readable and this skill does not apply.

## Sources
- https://www.giac.org/paper/gcia/1116/detecting-dns-tunneling/108367 — analysis of content and of traffic: lengths, rare types, volume per host and per domain, names per domain, orphan queries.
- https://unit42.paloaltonetworks.com/dns-tunneling-how-dns-can-be-abused-by-malicious-actors/ — how tunnels, exfiltration and the periodic signal work; record types used.
- https://attack.mitre.org/techniques/T1071/004/ — ATT&CK technique and detection guidance.
- https://isc.sans.edu/diary/DNS+Query+Length+Because+Size+Does+Matter/22326 — query length as an indicator and the CDN false positive.
- https://cyberdefenders.org/blog/dns-tunneling-detection/ — practical thresholds (50 characters, 1000 queries an hour, regular intervals).
- https://www.rfc-editor.org/rfc/rfc1035 — the 63 and 255 character limits, NULL records.
