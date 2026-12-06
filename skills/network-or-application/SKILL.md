---
name: network-or-application
description: "Separates the time lost in the network from the time lost by the server or by the client, to answer «is the network slow or the application?». Use it when the person says «the site is slow», «the server takes too long», «is it the network's fault?», «where is the time lost» about HTTP, DNS, SMB, databases or anything else that works by request and response."
---

## When to use it
Complaints of slowness where network and system people blame each other.
It is not for connections that do not open at all (`tcp-handshake`) nor for knowing who takes the bandwidth (`top-talkers`).

## Procedure
1. Establish which side the capture is on (skill `first-look`, steps 6 and 7). Without this the times cannot be attributed.
2. Baseline network time: `wire_fields {fields: ["ip.dst", "tcp.dstport", "tcp.analysis.initial_rtt"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0 || tcp.analysis.initial_rtt", group: true}`. The iRTT is one network round trip without the application: it is the yardstick for everything else.
3. Health of the network: `wire_expert_info {min_severity: "note"}` and `wire_fields {fields: ["tcp.stream"], filter: "tcp.analysis.retransmission || tcp.analysis.zero_window", group: true}`. Note which flows have loss or window stalls.
4. Application response times. HTTP: `wire_fields {fields: ["tcp.stream", "http.time", "http.response.code", "http.request_in"], filter: "http.time > 1"}`. DNS: `wire_fields {fields: ["dns.qry.name", "dns.time"], filter: "dns.time > 0.2"}`. SMB: `wire_stats {kind: "smb2"}` (minimum, maximum and mean per command). Others: `ldap.time`, `kerberos.time`, `dcerpc.time`, `rpc.time`, `icmp.resptime`.
5. Lower the threshold until you find the worst cases and sort them in your head: which requests, towards which server, always or at times.
6. Break down a slow request: `wire_fields {fields: ["frame.time_relative", "ip.src", "tcp.len", "tcp.time_delta", "tcp.flags.str", "tcp.analysis.ack_rtt"], filter: "tcp.stream == N", limit: 200}`. Find: the request, the ACK of the request, the first packet with data of the response, the last one.
7. Measure three legs. Request → its ACK: network (plus a possible delayed ACK). ACK → first byte of the response: server processing. First → last byte: transfer (network, window, size).
8. Requests without a response: `wire_packets {filter: "dns.flags.response == 0 && !dns.response_in"}` and `wire_packets {filter: "http.request && !http.response_in"}`; repetitions with `dns.retransmission`.
9. Hidden dependencies: `wire_packets {filter: "frame.time_relative >= A && frame.time_relative < B"}` in the waiting interval, without a flow filter. If during the wait the server queries DNS, a database or another service, the time belongs to that dependency.
10. Conclude with numbers: iRTT, server time, transfer time. `wire_mark` on the request, the ACK and the first byte of the response.

## Filters and fields
- `tcp.analysis.initial_rtt` — network round trip measured at the opening.
- `tcp.analysis.ack_rtt` — time between a segment and its ACK, at the capture point.
- `http.time` — time from the request to the response, written in the response packet. `http.request_in`, `http.response_in` — linked packets.
- `http2.time` — the same for HTTP/2 (only if decrypted).
- `dns.time` — time between DNS query and response. `dns.response_in`, `dns.retransmission`.
- `smb2.time`, `smb.time` — time per SMB command; `smb2.cmd` — which command.
- `ldap.time`, `kerberos.time`, `dcerpc.time`, `rpc.time` — other call-and-response protocols.
- `icmp.resptime` — ping response time, in milliseconds.
- `tcp.time_delta`, `tcp.time_relative` — waits inside the flow.
- `tls.handshake.type == 2 && tcp.time_delta > 0.5` — Server Hello arrived late: slowness already in the TLS negotiation.
- `tcp.reassembled_in` — in which packet Wireshark reassembles a split message.

## Reading the results
- Response time close to the iRTT: the server answers at once, all the delay is distance. Response time many times the iRTT, with the ACK of the request arrived on time: it is the server or what it depends on.
- The request is retransmitted or its ACK takes much longer than the iRTT: it is the network (or the server is so loaded that it does not acknowledge).
- A response that starts at once but takes long to finish: look at retransmissions and zero window in that flow. If they are clean, it is just large.
- Client-side capture: the response times include one network round trip; subtract the iRTT to estimate the server. Server-side capture: the time between request and response is almost all the server's, and the network shows in the delay of the client's ACKs.
- A pause before the client's next request: client time (program, browser, user), not the server's.
- DNS: responses above 100–200 ms or repeated queries slow everything down even before the connection.
- All the requests slow in the same way: network or overloaded server. Only some slow (one page, one SMB command, one query): the application on that operation.

## False positives and limits
- `http.time` is computed in the packet where Wireshark shows the response. With reassembly on (the default) and a response over several packets it can be the last one, so it includes the transfer. For the first byte use step 6.
- Encrypted traffic: `http.time` is not there. The breakdown on the flow still holds: the client's block of data, the wait, the server's block of data. With HTTP/2 and HTTP/3 several requests interleave in the same flow and the method holds less well.
- A proxy, a load balancer or a firewall that terminates the connection answers with its own iRTT: the network beyond the device is not visible.
- A delayed ACK (up to 500 ms by the standard, usually much less) can look like a slow network: compare it with the iRTT.
- A single capture shows the symptom and the side; full proof needs two simultaneous captures, client and server.
- «It is the server» includes what the server waits for behind itself (database, storage, other services), which this capture may not see.

## Sources
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — iRTT and the TCP analysis the network time rests on.
- https://www.wireshark.org/docs/man-pages/tshark.html — response-time statistics (SMB, SMB2, ICMP) and their columns.
- https://sharkfest.wireshark.org/retrospective/sfeu/presentations17eu/23.pdf — `dns.time` as a column and a threshold of about 200 ms.
- https://sharkfest.wireshark.org/retrospective/sfeu/presentations21eu/06.pdf — `http.time` to find the server's waits, and its dependence on reassembly.
- https://qacafe.com/resources/slow-application-troubleshooting-with-packet-captures — high HTTP times as a sign of processing, not of the network.
- https://osqa-ask.wireshark.org/questions/2613/how-can-i-observe-http-request-response-latency/ — ready-made time fields in the response packets.
- https://osqa-ask.wireshark.org/questions/31375/rtt-calculation-for-server-when-wireshark-is-installed-and-capturing-on-client-side/ — the times change with the capture side.
- https://www.rfc-editor.org/rfc/rfc5681.txt — delayed ACK and its limit.
