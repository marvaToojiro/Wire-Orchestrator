---
name: zero-window
description: "Analyses TCP flow control, that is zero window, window full, window update and a shrinking window, to understand whether it is the receiver that slows the transfer down. Use it when the person sees «TCP ZeroWindow» or «Window Full», or asks «why does the transfer stop», «the server cannot keep up», «who is holding it back»."
---

## When to use it
Transfers that freeze and restart, slow copies without evident loss, expert notices about the window.
It is not needed if the problem is the opening of the connection (`tcp-handshake`) or if there are only retransmissions (`tcp-retransmissions`).

## Procedure
1. `wire_expert_info {min_severity: "note"}`: count «Zero window», «Window full», «Zero window probe», «Window update».
2. Who holds back: `wire_fields {fields: ["tcp.stream", "ip.src", "tcp.srcport"], filter: "tcp.analysis.zero_window", group: true}`. Whoever sends the zero window is the receiver that cannot drain the data.
3. Who is held back: `wire_fields {fields: ["tcp.stream", "ip.src"], filter: "tcp.analysis.window_full", group: true}`. It is the sender that filled the other side's window.
4. Is the scale known? `wire_fields {fields: ["tcp.stream", "ip.src", "tcp.window_size_scalefactor"], filter: "tcp.stream == N", group: true}`. Value `-1`: the handshake is not in the capture and the computed windows are not reliable. Value `-2`: scaling not used, window at most 65535 bytes.
5. Rebuild one episode: `wire_fields {fields: ["frame.time_relative", "ip.src", "tcp.window_size", "tcp.len", "tcp.analysis.bytes_in_flight"], filter: "tcp.stream == N && (tcp.analysis.zero_window || tcp.analysis.window_update || tcp.analysis.zero_window_probe || tcp.analysis.window_full)"}`.
6. Measure the duration: time between the zero window and the first `tcp.analysis.window_update` from the same sender. Add up the episodes and compare with the duration of the transfer (`tcp.time_relative` of the last packet).
7. Trend of the receiver's window: `wire_fields {fields: ["frame.time_relative", "tcp.window_size"], filter: "tcp.stream == N && ip.src == 10.0.0.2", limit: 300}` with the receiver's address. It goes down in steps to zero and climbs back: the application reads in bursts.
8. Rule out the network: `wire_packets {filter: "tcp.stream == N && tcp.analysis.retransmission", limit: 5}`. Few or no retransmissions together with zero windows: the limit is the receiver.
9. `wire_mark` on the zero window, the probes and the update of one episode, with the duration in the comment.

## Filters and fields
- `tcp.analysis.zero_window` — the receiver declares it has no more room.
- `tcp.analysis.window_full` — the sender has sent as much as the other side's window allowed (computed by Wireshark).
- `tcp.analysis.zero_window_probe`, `tcp.analysis.zero_window_probe_ack` — the sender probes with 1 byte, the receiver answers that it is still at zero.
- `tcp.analysis.window_update` — the receiver announces new room.
- `tcp.window_size` — window computed with the scale. `tcp.window_size_value` — raw number in the header.
- `tcp.window_size_scalefactor` — multiplier; `-1` unknown, `-2` no scaling.
- `tcp.analysis.bytes_in_flight` — bytes sent and not yet acknowledged.
- `tcp.options.wscale.shift` — scale declared in the SYN.
- `tcp.window_size == 0 && tcp.flags.reset == 0` — true zero windows, without the resets.
- `tcp.window_size_value < 1000 && tcp.flags.syn == 0` — very small windows, to be read together with the scale.
- `tcp.analysis.window_full || tcp.analysis.zero_window` — all the moments of blockage.

## Reading the results
- Zero window: the program on the receiver does not read fast enough (busy processor, slow disk, stalled application) and the receive buffer is full. It is not a network problem.
- Count the duration, not the number. Zero windows of a few milliseconds are physiological in a fast transfer; episodes of seconds, or a large share of the total time, explain the slowness.
- During the blockage the sender sends probes at intervals that double. If it restarts at once after the update, the sender behaves well.
- Window Full without a zero window: the sender touches the limit but the receiver acknowledges and frees room in time. If it happens often, the window is small for that path: check that scaling is active in both directions. Without scaling the ceiling is 65535 bytes per network round trip, that is about 5 Mbit/s with 100 ms of latency.
- Slow receiver: window falling to zero, no retransmissions, `tcp.analysis.bytes_in_flight` close to the window.
- Slow network: wide and stable window, `tcp.analysis.bytes_in_flight` well below the window, retransmissions and duplicate ACKs.
- Slow sender: wide window, no loss, pauses before the sender's data. It is the application that does not produce.
- Window shrinking without data arriving: the receiver takes back room it had promised. It is discouraged behaviour and reveals memory under pressure.

## False positives and limits
- Capture started midway (`tcp.window_size_scalefactor` at `-1`): Wireshark reads the raw number as the whole window, sees tiny windows and reports Window Full conditions that do not exist. Conclude nothing without the SYN.
- A zero window inside an RST or a FIN is a normal close: Wireshark does not flag it, and the filter on the value must be written excluding resets.
- A window update on its own is not a problem: it is the good news.
- Some programs limit the speed on purpose by keeping the receive buffer small (streaming, copies with a bandwidth limit).
- Load balancers and proxies terminate connections: the zero window you see may belong to the device in the middle, not to the final server.
- The capture says that the receiver does not read, not why. The cause must be looked for on the machine (load, disk, program).

## Sources
- https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html — exact conditions of Zero Window, Window Full, Window Update and probes.
- https://wiki.wireshark.org/TCP_Analyze_Sequence_Numbers — practical reading: zero window as an application that does not read, Window Full without zero.
- https://www.rfc-editor.org/rfc/rfc7323.txt — window scaling, the 64 KiB limit without scaling, captures without the SYN.
- https://www.rfc-editor.org/rfc/rfc9293.txt — window management, zero-window probes, shrinking the window discouraged.
- https://sharkfestus.wireshark.org/sharkfest.08/T2-6_Chappell_DuBois_Trace%20file%20analysis%20-%20TCP%20window.pdf — count how long the zero window lasts before the update.
- https://access.redhat.com/node/6017811 — difference between Window Full and Zero Window.
- https://osqa-ask.wireshark.org/questions/34338/gap-between-last-ack-and-zero-window-full-message/ — Window Full as bytes in flight equal to the advertised window.
