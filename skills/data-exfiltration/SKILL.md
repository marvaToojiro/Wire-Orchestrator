---
name: data-exfiltration
description: "Looks for anomalous data leaving the network: flows with far more traffic going out than coming in, uploads to cloud services or rare destinations, data hidden in DNS, ICMP or HTTP POSTs, unusual hours; and tells them apart from backups and synchronisation. Use it when they ask «did any data leave?», «who uploaded all these bytes?», «is there a DNS tunnel?»."
---

## When to use it
After an incident or a suspected data leak, or when an internal host sends unusual volumes to the outside. You need to know which addresses are internal. It does not tell what left if the channel is encrypted: it tells how much, when, from whom and to where. MITRE ATT&CK entries: T1041 (exfiltration over the C2 channel), T1048 and sub-techniques (alternative protocol), T1567 (web and cloud services), T1071.004 (DNS), T1030 (size limits), T1029 (scheduled transfer).

## Procedure
1. `wire_status` and `wire_io {interval_s: 60}`: duration and byte peaks. Note the time of the peaks: night and weekend weigh more.
2. `wire_conversations {layer: "ip", sort: "bytes", limit: 30}`: for each internal → external pair compare the bytes in the two directions. A normal client receives more than it sends. Flag the pairs where the internal side sends far more than it receives (rule of thumb: a ratio above 5–10 to 1 with at least a few megabytes; it is not an official threshold).
3. For each suspect pair `wire_filter` on `ip.addr == <A> && ip.addr == <B>`, then `wire_conversations {layer: "tcp", only_displayed: true}` and `wire_io {interval_s: 10, only_displayed: true}`: one large session, many sessions of equal size (data in chunks) or a slow, steady flow.
4. Give the destination a name: `wire_names` and `wire_fields {fields: ["ip.dst","tls.handshake.extensions_server_name"], filter: "ip.src == <A> && tls.handshake.type == 1", group: true}`. Tell expected services (backup, company storage) from personal cloud services, sharing or «paste» sites, addresses without a name.
5. Clear-text HTTP: `wire_fields {fields: ["ip.src","http.host","http.request.uri","http.content_length","http.user_agent"], filter: "http.request.method in {\"POST\", \"PUT\"}"}`. Large bodies or many POSTs of equal size towards the same address. Look at the headers and the start of the body with `wire_follow_stream {protocol: "tcp", packet: <n>, max_bytes: 2000}`.
6. DNS: `wire_stats {kind: "dns"}`, then `wire_fields {fields: ["ip.src","dns.qry.name","dns.qry.type"], filter: "dns.flags.response == 0 && (dns.qry.name.len > 50 || dns.count.labels > 6)", limit: 300}`. Signs of a tunnel: long names with random-looking labels, hundreds of different subdomains under the same domain, many TXT, NULL or CNAME, high volume from a single host.
7. ICMP: `wire_stats {kind: "icmp"}` and `wire_fields {fields: ["ip.src","ip.dst","data.len"], filter: "icmp.type == 8", group: true}`. A normal ping has a small payload that is always the same (32–64 bytes), and the reply copies it. Large payloads, of varying sizes, different in each packet, or replies different from the requests point to a channel.
8. Other clear-text channels: `ftp.request.command in {"STOR", "APPE"}` (FTP uploads), `smtp.req.command == "DATA"` from hosts that are not mail servers, `ssh` or `tcp.port == 22` towards the outside with many bytes going out, `quic` or `udp.port == 443` for uploads over QUIC.
9. Look for the collection that comes before the exit: many SMB reads by the same host from internal file servers shortly before (`wire_stats {kind: "smb2"}`, `smb2.cmd == 8`), then a large outgoing flow.
10. `wire_mark` on the start and the end of the transfer and on examples of the anomalous requests. Report: internal host, destination (IP, name, port, protocol), bytes out and in, start, duration, shape (single, in chunks, slow), what cannot be known.

## Filters and fields
- `ip.src in {10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16} && !(ip.dst in {10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 224.0.0.0/4, 169.254.0.0/16})` — traffic from inside to outside (adapt the ranges to the network).
- `tcp.len > 0 && ip.src == <A>` — only the packets with data sent by the host.
- `http.request.method == "POST"`, `http.content_length`, `http.content_type`, `mime_multipart` — HTTP uploads.
- `dns.qry.name.len`, `dns.count.labels`, `dns.qry.type` (16 = TXT, 10 = NULL), `dns.resp.len`, `dns.txt` — shape of the DNS queries and responses.
- `dns && udp.length > 300`, `tcp.port == 53` — large DNS messages or DNS over TCP.
- `icmp.type == 8 && data.len > 64` — ping with a payload larger than normal.
- `tls.handshake.extensions_server_name`, `tls.record.content_type == 23` — TLS destination and data records.
- `ftp-data`, `ftp.request.command == "STOR"`, `smtp.data.fragment`, `smb2.cmd == 9`, `smb2.write_length` — transfers over FTP, mail, SMB.
- `frame.time`, `frame.len` — time and size of each packet.

## Reading the results
- DNS limits: 63 characters per label, 255 in all. Names close to these limits, with Base32, Base64 or hexadecimal characters, are encoded data. Count how many different subdomains a domain has: more than the volume, it is the ratio between unique names and requests that gives a tunnel away. Practical indication from one of the sources: a subdomain above 180 characters, or two labels above 52, is very suspicious.
- A DNS or ICMP channel carries few bytes per packet: large files need thousands of packets, so the volume is the signal.
- Many flows of identical size towards the same destination suggest data split into blocks; a slow, steady flow suggests a deliberate bandwidth limit.
- What weighs more: a destination never seen before, a single host using it, an hour without users, a host that normally does not upload (server, printer), internal collection just before.
- With TLS you can state volume, timing and destination, not the content. Say it explicitly.

## False positives and limits
- Cloud backup and synchronisation, photo and video uploads, video calls and screen sharing, sending attachments, replication between sites, telemetry and log shipping: all of them send more than they receive.
- Legitimate long DNS names: CDNs, antivirus and reputation services, mail verification (DKIM, SPF), service discovery. Look at the base domain.
- Legitimate large pings: MTU tests, diagnostic and monitoring tools.
- If the capture is taken after a proxy or a NAT, the real source or destination is hidden. If it is sampled or partial, the bytes are underestimated.
- Without a baseline («how much does this host usually upload?») the judgement stays a suspicion: ask for historical flow or firewall data.
- Decrypting TLS needs the session key file, which only the person can give to Wireshark (**Preferences → Protocols → TLS**).

## Sources
- https://attack.mitre.org/techniques/T1048/ — exfiltration over an alternative protocol, sub-techniques, signals (high volume, off hours, unusual protocols).
- https://attack.mitre.org/techniques/T1041/ — exfiltration over the command and control channel.
- https://isc.sans.edu/diary/22326 — DNS as a channel: length limits, TXT records, false positives from CDNs.
- https://www.elastic.co/blog/plight-end-tunnel — ratio between unique subdomains and requests, suspicious lengths, unusual record types.
- https://www.extrahop.com/blog/detect-and-stop-icmp-tunneling — ICMP tunnels: unusual payloads that differ in each request, similar legitimate cases.
- https://datatracker.ietf.org/doc/html/rfc1035 — the 63 and 255 octet limits of DNS names.
- https://unit42.paloaltonetworks.com/using-wireshark-display-filter-expressions/ — filters for FTP and SMTP used to take data out.
