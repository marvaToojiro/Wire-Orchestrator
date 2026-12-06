---
name: http
description: "Analyses clear-text HTTP/1.x traffic — requests, responses, errors, response times, most requested hosts and URIs, user agents, redirects, files transferred. Use it for «why is the site slow», «what did this PC download», «are there HTTP errors», «which sites did it visit»."
---

## When to use it
When the capture holds readable HTTP (port 80, proxies, internal APIs) and the person asks about errors, slowness, downloads or sites visited.
It is not for HTTPS that is still encrypted: there only the names are visible (skill `tls-handshake`); if the person has the keys use `decrypting-tls` first.

## Procedure
1. `wire_protocol_hierarchy`: check that `http` is there and how much it weighs. If it is missing but there is a lot of TCP on unusual ports, look at a flow with `wire_follow_stream {protocol: "tcp", stream: N}`: if it starts with `GET` or `POST` it is HTTP on a non-standard port (ask the person: Analyze › Decode As… › HTTP).
2. `wire_stats {kind: "http"}`: methods and response codes. Note how many 4xx and 5xx against the total. Then `wire_stats {kind: "http_requests"}` (most requested hosts and URIs) and `wire_stats {kind: "http_servers"}`.
3. Compact list of the requests: `wire_fields {fields: ["ip.src","http.host","http.request.method","http.request.uri","http.user_agent"], filter: "http.request", limit: 200}`. For the clients: the same with `group: true` and only `["ip.src","http.user_agent"]`.
4. Errors: `wire_fields {fields: ["tcp.stream","http.request_in","http.response.code","http.server"], filter: "http.response.code >= 400"}`. For each row read the request that caused the error with `wire_packet {number: <value of http.request_in>}`.
5. Slowness: `wire_fields {fields: ["tcp.stream","http.request_in","http.response.code","http.time","http.content_length"], filter: "http.time > 1", limit: 100}`. `http.time` is in the response and measures the seconds since the request. Compare it with the `tcp.analysis.initial_rtt` of the same flow (`wire_fields` with the filter `tcp.stream == N && tcp.analysis.initial_rtt`): if the network takes 20 ms and the response 3 s, the time is the server's.
6. Requests without a response: `wire_packets {filter: "http.request && !http.response_in"}`. They are timeouts, truncated captures or closed connections.
7. Redirects: `wire_fields {fields: ["http.request_in","http.response.code","http.location"], filter: "http.location"}`. Follow the chain host by host.
8. Objects transferred: `wire_fields {fields: ["http.request_in","http.content_type","http.content_length","http.content_encoding"], filter: "http.response && http.content_length > 100000"}`. For the real type look at the start of the body with `wire_follow_stream {protocol: "tcp", packet: N, max_bytes: 2000}`: `MZ` = Windows executable, `PK` = zip or Office document, `%PDF` = PDF.
9. If the file is needed on disk, ask the person: File › Export Objects › HTTP…, select the row (columns: packet, host, content type, size, file name) and Save. The agent cannot export. Warn not to open suspicious files: compute their hash and no more.
10. `wire_mark {numbers: [...], comment: "..."}` on the packets that prove the conclusion (request, slow response, download).

## Filters and fields
- `http.request` / `http.response` — requests only / responses only
- `http.response.code >= 400`, `http.response.code >= 500` — client errors / server errors
- `http.response.code in {301, 302, 303, 307, 308}` and `http.location` — redirects and their destination
- `http.time > 1` — responses that arrived after more than 1 s
- `http.request && !http.response_in` — requests left without a response
- `http.request_in`, `http.response_in` — packet number of the other half of the exchange
- `http.host`, `http.request.uri`, `http.request.full_uri`, `http.request.method`, `http.referer`
- `http.user_agent`, `http.request && !http.user_agent` — declared client; requests without a user agent
- `http.content_type`, `http.content_length`, `http.content_encoding`, `http.transfer_encoding`, `http.server`
- `http.request.method in {"PUT", "POST"}` — data sent towards the server
- `http.request.uri matches "\\.(exe|dll|zip|ps1)$"` — downloads with a suspicious name
- `http.authorization || http.cookie || http.set_cookie`, `http.authbasic`, `http.www_authenticate` — where credentials pass (the value arrives redacted: report only packet and type)
- `http.x_forwarded_for` — original address behind a proxy
- `tcp.stream == 3 && http` — all the HTTP of one connection

## Reading the results
- 4xx: the request is wrong or not authorised (404 resource absent, 401/403 access denied). 5xx: the server failed (500 internal error, 502/504 a proxy had no response from the server behind it, 503 overload).
- Practical thresholds for `http.time`: under 0.2 s normal, above 1 s a person notices, several seconds is a problem. They are rules of thumb: what counts is the comparison with the other responses of the same server.
- High `http.time` with a fast network = slow server. High `http.time` together with `tcp.analysis.retransmission` in the same flow = loss in the network. A large, slow download with a low `http.time` = the delay is in the transfer, not in the processing.
- A declared type different from the first bytes (for example `image/png` starting with `MZ`) is a serious sign: a hostile server lies about the type.
- A script's user agent (`curl`, `python-requests`, `PowerShell`) from an office PC, or none at all, deserves a look; alone it proves nothing.

## False positives and limits
- Many 304s and 404s on `favicon.ico` are normal. Many 301/302s towards `https://` are the switch to HTTPS.
- System updates and antivirus download large files and executables in clear: check the host before raising the alarm.
- `http.time` is missing if the request or the response is not in the capture.
- `http.content_length` comes from the header: with `Transfer-Encoding: chunked` it is missing. The body may be compressed (`gzip`).
- If the capture starts midway or loses segments, Wireshark does not reassemble the response and the object does not appear in Export Objects.
- Capturing behind a proxy or a load balancer you see the proxy, not the real client or server.
- HTTP/2 and HTTP/3 use other fields (`http2.*`, `http3.*`): see `decrypting-tls` and `quic-and-http3`.

## Sources
- https://www.wireshark.org/docs/wsug_html_chunked/ChIOExportSection.html — the Export Objects window and its columns
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatHTTP.html — HTTP statistics (counter, requests, load distribution)
- https://unit42.paloaltonetworks.com/using-wireshark-exporting-objects-from-a-pcap/ — export procedure, comparison between declared and real type, precautions
- https://wiki.wireshark.org/Hyper_Text_Transfer_Protocol — typical ports, basic filters
- https://osqa-ask.wireshark.org/questions/4900/http-response-time-filter/ — meaning of `http.time`
- https://qacafe.com/resources/slow-application-troubleshooting-with-packet-captures — finding slow responses with `http.time`
- https://www.wireshark.org/docs/dfref/h/http.html — names of the fields
