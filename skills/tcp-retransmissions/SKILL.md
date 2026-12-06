---
name: tcp-retransmissions
description: "Tells apart retransmissions, fast retransmissions, spurious retransmissions, duplicate ACKs, out-of-order packets and lost segments, and says where the loss is relative to the capture point. Use it when the person sees «black and red rows», asks «is there packet loss», «why so many retransmissions» or «the network is losing packets»."
---

## When to use it
Slow or jerky transfers, expert notices full of retransmissions and duplicate ACKs, a line suspected of losing packets.
It is not for repeated SYNs (use `tcp-handshake`) nor for stalls from a full window (use `zero-window`).

## Procedure
1. `wire_expert_info {min_severity: "note"}`: note how many retransmissions, fast retransmissions, spurious ones, out-of-order, duplicate ACKs, «previous segment not captured» and «ACKed unseen segment».
2. First the quality of the capture: many `tcp.analysis.ack_lost_segment` mean the capturer lost packets. In that case the other counts are inflated: say so and lower the confidence.
3. Where they concentrate: `wire_fields {fields: ["tcp.stream", "ip.src", "ip.dst"], filter: "tcp.analysis.retransmission", group: true}`. All on one flow or one host: a problem of that path. Scattered over all: a shared hop or the capture point.
4. How much they weigh: for the top flows count the segments with data (`wire_packets {filter: "tcp.stream == N && tcp.len > 0", limit: 1}` gives the total) and work out the percentage retransmitted.
5. Of which kind: `wire_fields {fields: ["tcp.stream", "tcp.seq", "tcp.len", "tcp.analysis.rto", "tcp.time_delta"], filter: "tcp.stream == N && tcp.analysis.retransmission"}`. Look also at `tcp.analysis.fast_retransmission` and `tcp.analysis.spurious_retransmission` on the same flow.
6. Where the loss is: take the `tcp.seq` of a retransmission and look for `wire_packets {filter: "tcp.stream == N && tcp.seq == S"}`. Two rows (original and copy): the packet passed the capture point and was lost afterwards, or its ACK was lost on the way back. One row only, preceded by «previous segment not captured»: it was lost before the capture point.
7. Duplicate ACKs: `wire_fields {fields: ["tcp.stream", "ip.src", "tcp.analysis.duplicate_ack_num"], filter: "tcp.analysis.duplicate_ack_num >= 3", limit: 50}`. Whoever sends them is the receiver that noticed a gap. With SACK active (`tcp.options.sack_le` present) the packet says which stretches arrived.
8. When: `wire_filter {filter: "tcp.analysis.retransmission"}` and `wire_io {interval_s: 1, only_displayed: true}`. In bursts at certain moments: congestion. Constant and proportional to the traffic: a faulty line or cable. Then `wire_filter {filter: ""}`.
9. Check for duplicates: `wire_fields {fields: ["ip.id", "tcp.seq", "frame.time_delta"], filter: "tcp.stream == N && tcp.analysis.retransmission", limit: 20}`. The same `ip.id` as the original and a gap of microseconds: a copy from the port mirror, not a retransmission.
10. `wire_mark` on the original, the duplicate ACKs and the retransmission of one exemplary case.

## Filters and fields
- `tcp.analysis.retransmission` — a segment already seen and sent again. It includes the fast and the spurious ones.
- `tcp.analysis.fast_retransmission` — sent again after duplicate ACKs, without waiting for the timer.
- `tcp.analysis.spurious_retransmission` — sent again although the ACK had already passed the capture point.
- `tcp.analysis.out_of_order` — arrived late relative to the following ones, but within a few milliseconds.
- `tcp.analysis.duplicate_ack`, `tcp.analysis.duplicate_ack_num` — repeated ACK and its ordinal number.
- `tcp.analysis.lost_segment` — gap in the sequence seen by the capture. `tcp.analysis.ack_lost_segment` — ACK of data never captured.
- `tcp.analysis.rto` — how long the sender waited before sending again. `tcp.analysis.ack_rtt` — time between segment and ACK.
- `tcp.options.sack_le`, `tcp.options.sack.count` — SACK blocks. `tcp.options.sack.dsack` — the receiver reports having received a duplicate.
- `tcp.analysis.keep_alive` — connection keep-alive: it is not loss.
- `tcp.analysis.flags && !tcp.analysis.window_update` — all the anomalous TCP events, without the window updates.
- `tcp.seq`, `tcp.nxtseq`, `tcp.ack`, `ip.id` — to recognise the same segment.

## Reading the results
- Retransmission after a long wait (`tcp.analysis.rto` from 200 ms to over 1 second): the timer expired. It is the most costly: it blocks the flow and cuts the speed. It points to loss of the last stretch of data, heavy loss or lost ACKs.
- Fast retransmission: three duplicate ACKs and a retransmission within about 20 ms of the last one. Isolated loss, recovered quickly.
- Out of order: Wireshark decides so if the segment arrives within the iRTT (or 3 ms if the iRTT is missing) of the gap. Parallel paths or load balancing; a few cases do not slow things down, many cause duplicate ACKs and needless fast retransmissions.
- Spurious: the receiver had already acknowledged. You are near the receiver and the ACK was lost towards the sender, or the sender's timer is too short for that path. A `tcp.options.sack.dsack` confirms it.
- Original seen and then retransmitted: the loss is downstream of the capture point (towards the receiver) or on the way back. Only the copy: it is upstream (towards the sender). To be sure a second capture from the other side is needed.
- As an order of magnitude, not as a norm: below 1 ‰ of the segments with data it is rarely felt; above 1 % a transfer slows down visibly. The kind matters more: a few timer expiries weigh more than many fast retransmissions.

## False positives and limits
- Duplicate ACKs do not prove a loss: out-of-order packets and duplicates cause them too.
- Capture on the sending machine: you see the packets before they leave, so original and copy are always there and the loss always looks «downstream».
- Without the handshake the iRTT is missing and the distinction between out-of-order and retransmission is less reliable.
- Wireshark classifies with fixed rules on timing: a borderline case can carry the wrong label. Check by hand the cases you base the conclusion on.
- Wireless and mobile networks have higher physiological loss than a wired network.
- The capture says that a packet was lost and on which side, not which device dropped it.

## Sources
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — exact rules of each label (20 ms, iRTT or 3 ms, precedence).
- https://wiki.wireshark.org/TCP_Analyze_Sequence_Numbers — practical meaning of each notice.
- https://www.rfc-editor.org/rfc/rfc5681.txt — duplicate ACK, the threshold of three, loss versus reordering.
- https://www.rfc-editor.org/rfc/rfc6298.txt — retransmission timer and doubling.
- https://blog.packet-foo.com/2013/06/spurious-retransmissions/ — spurious retransmissions, duplicates and position of the capture.
- https://osqa-ask.wireshark.org/questions/43100/how-to-locate-wireshark-location-using-trace-file — original plus copy versus copy only to locate the loss.
