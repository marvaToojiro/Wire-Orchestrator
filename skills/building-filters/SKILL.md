---
name: building-filters
description: "Writes correct Wireshark display filters and explains why one does not work. Use it when the person asks «how do I filter…», «show me only…», «exclude…», when a filter gives an error or a strange result, or when a capture filter is needed."
---

## When to use it
Whenever you must isolate packets and are not sure of the syntax, or when a filter returns too much, nothing or an error.
It is not for deciding what to look for: the other skills say that.

## Procedure
1. Find the right name of the field: `wire_packet {number: N, bytes: false}` on a sample packet shows beside each line the name to use. Do not invent names.
2. Try the filter without touching the window: `wire_packets {filter: "...", limit: 5}`. If the syntax is wrong the tool answers with an error: read it and correct.
3. Check the result on two packets with `wire_packet`: one that must pass and one that must not. A valid filter can still say something different from what was meant.
4. For an exact value use `==`; for part of a text `contains` (case-sensitive); for a pattern `matches` (regular expression, case-insensitive).
5. To exclude, wrap the positive condition in `!(…)`: `!(ip.addr == 10.0.0.1)`. It is the form that never betrays you in any version.
6. For several values use the set: `tcp.port in {80, 443, 8000..8100}`. For a whole conversation use `tcp.stream == N` (the number comes from `wire_fields {fields: ["tcp.stream"], …}` or `wire_packet`).
7. To see the values instead of the packets: `wire_fields {fields: [...], filter: "...", group: true}`.
8. Only when the filter is right, show it to the person with `wire_filter {filter: "..."}`; clear it with `wire_filter {filter: ""}`.
9. If what gets captured must be limited, use the capture syntax in `wire_capture_start` (see below): it is a different language.

## Filters and fields
- `ip.addr == 10.0.0.1` — source or destination. `ip.src == 10.0.0.1 && ip.dst == 10.0.0.2` — one precise direction.
- `ip.addr == 10.0.0.0/8` — a whole network.
- `tcp.port == 443`, `tcp.dstport == 443`, `udp.port == 53 || tcp.port == 53` — ports.
- `tcp.flags.syn == 1 && tcp.flags.ack == 0` — only the initial SYNs. Writing `tcp.flags.syn` alone lets every TCP packet through: a yes/no field «exists» even when it is 0.
- `http.host contains "example"` — text inside a field. `lower(http.host) contains "example"` to ignore case.
- `http.request.uri matches "\\.php$"` — regular expression. Inside quotes the backslash is doubled; with `http.request.uri matches r"\.php$"` it is not. `http.user_agent matches "(?-i)Mozilla"` makes the comparison case-sensitive.
- `frame contains "password"`, `tcp contains "GET"` — text anywhere in the packet or in the segment.
- `eth.src[0:3] == 00:06:5b` — the first 3 bytes (the card's maker). `tcp.payload[0:4] == 47:45:54:20` — the first 4 bytes of the data. The form is `[start:length]`.
- `tcp.port in {80, 443, 8000..8100}`, `!(tcp.port in {22, 3389})`, `tcp.stream in {0, 3, 7}` — sets and ranges.
- `frame.number in {1..100}`, `frame.time_relative >= 10 && frame.time_relative <= 20`, `frame.time >= "2026-01-01 10:00:00"` — by position and by time (local time).
- `len(http.request.uri) > 100`, `count(ip.addr) > 2`, `string(tcp.port) matches "^80"` — functions.
- `ip.src#2 == 10.0.0.1` — the second IP layer (a packet inside a tunnel).
- `not arp and not icmp` — the words `and`, `or`, `not` work like `&&`, `||`, `!`.
- `frame.marked == 1` — the marked packets.

## Reading the results
- Fields with several values in the same packet (`ip.addr`, `tcp.port`, `eth.addr`): `==` passes if at least one matches. Since Wireshark 3.6 `ip.addr != 10.0.0.1` passes only if all of them differ, that is, it really excludes that address; in older versions almost everything passed. Both installed series (4.6 and 5.0) use the new meaning.
- `ip.addr !== 10.0.0.1` is the old meaning («at least one differs»): it is almost never what you want. `ip.addr === 10.0.0.1` means «all equal».
- `tcp.port in {80, 443}` asks that one same port be in the set. `tcp.port >= 80 && tcp.port <= 443` can pass with the source port satisfying the first half and the destination port the second.
- A protocol filter (`http`, `dns`) shows only the packets where Wireshark recognised that protocol. The intermediate TCP segments of a long response do not pass `http`: to see everything use `tcp.stream == N`.
- Zero results with a correct filter: the traffic may be on an unusual port or encrypted. Check with `wire_protocol_hierarchy`.

## False positives and limits
- Capture filter and display filter are two languages. Capture (in `wire_capture_start`): `host 10.0.0.1`, `net 10.0.0.0/8`, `tcp port 443`, `portrange 8000-8100`, `not port 22`, `tcp[tcpflags] & (tcp-syn|tcp-fin) != 0`. Display: `ip.addr == 10.0.0.1`, `tcp.port == 443`. Swapping them gives an error.
- The capture filter discards for good: what does not pass cannot be recovered. When in doubt capture wide and filter afterwards. With VLAN traffic the capture filter must be preceded by `vlan`.
- `contains` on encrypted or compressed text finds nothing: that does not mean the text was not transmitted.
- The values of secrets arrive redacted: a filter can say where a password is, not what it is. Never write a secret inside a filter shown in the window.
- Field names change between versions. If a filter taken from a guide gives «is not a valid field», look for the current name with step 1.
- `frame.time_delta_displayed` depends on the active filter: do not use it inside a filter, use `tcp.time_delta`.

## Sources
- https://www.wireshark.org/docs/man-pages/wireshark-filter.html — operators, `contains`, `matches`, slices, sets, functions, layers.
- https://www.wireshark.org/docs/wsug_html_chunked/ChWorkBuildDisplayFilterSection.html — meaning of `!=` since 3.6, yes/no fields, difference between a set and comparisons.
- https://wiki.wireshark.org/DisplayFilters — the `!=` trap with `ip.addr`, examples of slices and of `contains`.
- https://www.wireshark.org/docs/man-pages/pcap-filter.html — syntax of capture filters.
- https://www.wireshark.org/docs/dfref/ — the official list of field names.
