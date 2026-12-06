---
name: timing-and-deltas
description: "Measures times inside a capture, that is intervals between packets, pauses inside a flow and time since the start of the connection, and finds the long pauses. Use it when the person asks «where is the time lost», «how long between these two packets», «is there a pause», «at what time did it happen»."
---

## When to use it
Slowness, momentary freezes, timeouts, or when events must be lined up with precise times.
It is not for deciding who is to blame for a delay: for that go on with `network-or-application`.

## Procedure
1. `wire_status`: time of the first and of the last packet. If the person talks about a precise time of day, ask for the time zone: the absolute times of the file come from the clock of the machine that captured.
2. Pick the right reference. For a pause inside a connection always use `tcp.time_delta` (time since the previous packet of the same flow), not `frame.time_delta` (time since the previous packet of the whole capture, which among other traffic is always small).
3. Rank the flows with pauses: `wire_fields {fields: ["tcp.stream"], filter: "tcp.time_delta > 1", group: true}`. Lower the threshold to 0.2 if you are looking for slowdowns rather than freezes.
4. List the pauses: `wire_fields {fields: ["tcp.stream", "tcp.time_delta", "tcp.time_relative", "ip.src", "tcp.len", "tcp.flags.str"], filter: "tcp.time_delta > 1", limit: 100}`. The pause comes before the listed packet: whoever sends it (`ip.src`) is who made the other wait.
5. For each important pause look at the context: `wire_packets {filter: "tcp.stream == N"}` and find the row. What was there just before? A request, the end of a response, an ACK?
6. Remove the harmless pauses: `wire_fields` with the filter `tcp.time_delta > 1 && tcp.len > 0 && !tcp.analysis.keep_alive` leaves only pauses followed by real data.
7. Time elapsed since the opening: `tcp.time_relative` in the packet of interest. Time between any two packets: the difference of their `frame.time_relative`, read with `wire_fields {fields: ["frame.time_relative"], filter: "frame.number in {120, 180}"}`.
8. For UDP use `udp.time_delta` and `udp.time_relative` in the same way. For request-and-response protocols use the ready-made field in the response (`dns.time`, `http.time`, `smb2.time`).
9. When it happened overall: `wire_io {interval_s: 1}` shows the empty seconds of the whole capture; with `wire_filter {filter: "tcp.stream == N"}` and `wire_io {interval_s: 1, only_displayed: true}` those of one flow.
10. `wire_mark` on the packet after each pause, with a comment such as «3.2 s of waiting before this response».

## Filters and fields
- `frame.time_relative` — seconds since the first packet of the capture.
- `frame.time_delta` — seconds since the packet captured just before, whatever it is.
- `frame.time_delta_displayed` — seconds since the packet displayed just before: it changes with the active filter.
- `tcp.time_delta` — seconds since the previous packet of the same TCP flow. `tcp.time_delta > 1` finds the pauses.
- `tcp.time_relative` — seconds since the first packet of the flow. `tcp.time_relative < 1` isolates the start of each connection.
- `udp.time_delta`, `udp.time_relative` — the same for UDP.
- `frame.time`, `frame.time_utc`, `frame.time_epoch` — absolute time: local, UTC and in seconds since 1970.
- `frame.time >= "2026-01-01 10:00:00"` — from a precise time onwards (local time of whoever analyses).
- `tcp.analysis.keep_alive`, `tcp.analysis.keep_alive_ack` — keep-alive packets, to be excluded.
- `tcp.analysis.ack_rtt` — time between a segment and its ACK.
- `tcp.len > 0 && tcp.time_delta > 0.2` — data that arrived after a wait.

## Reading the results
- Pause before a request from the client: time of the user or of the client program. Usually harmless.
- Pause between a request and the first packet of the response: time of the server (plus one network round trip).
- Pause in the middle of a response, followed by a retransmission: packet loss and waiting for the timer. Retransmission timers generally start at about 1 second and double (1, 2, 4…).
- Pause before an ACK without data, under half a second: delayed ACK, normal behaviour.
- Pauses all equal (30, 60, 120 seconds) followed by a small packet: connection keep-alive or an application timer.
- Long pause followed by FIN or RST: closure for inactivity decided by one end or by a firewall in between.
- Pause in all flows at the same instant (an empty row in `wire_io`): a common problem, such as the network or the capture point, not a single application.

## False positives and limits
- `tcp.time_delta` counts every packet of the flow, in both directions. A pause «of the server» can end on an ACK from the client: always look at who sends.
- If `tcp.time_delta` does not appear, the preference is off. Ask the person: Edit › Preferences › Protocols › TCP › «Calculate conversation timestamps». It is on by default in the 4.6 and 5.0 series.
- The time reference (Edit › Set/Unset Time Reference) is set only by the person in the window and changes `frame.time_relative` from that packet onwards. If your sums do not add up, ask whether one is active.
- The precision is that of whoever captured: USB adapters, virtual machines and port mirrors under load distort times below the millisecond. Files merged from several capture points can have clocks that are not aligned.
- Times hold at the capture point. The same exchange seen from the client and from the server gives waits that differ by one network round trip.
- A pause inside a connection kept open for reuse (persistent HTTP, a database pool) is inactivity, not slowness.

## Sources
- https://www.wireshark.org/docs/wsug_html_chunked/ChWorkTimeFormatsSection.html — time formats and time reference.
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTimestamps.html — where times come from and how precise they are.
- https://osqa-ask.wireshark.org/questions/44128/delta-time-conversation-field-is-blank/ — `tcp.time_delta`, `tcp.time_relative` and the preference that enables them.
- https://osqa-ask.wireshark.org/questions/59682/find-delayed-fin-packets-in-a-large-capture/ — filtering on the delta inside the flow instead of the displayed delta.
- https://www.rfc-editor.org/rfc/rfc5681.txt — delayed ACK, never beyond 500 ms.
- https://www.rfc-editor.org/rfc/rfc6298.txt — retransmission timer: 1 second initially, doubling.
