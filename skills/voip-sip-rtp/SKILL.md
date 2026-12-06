---
name: voip-sip-rtp
description: "Analyses a VoIP call in the capture (SIP signalling, SDP and RTP audio). Use it when the person says «the call does not start», «it drops after a few seconds», «only I can hear / they hear me but I do not», «choppy audio», «SIP 4xx/5xx error», «the phone does not register»."
---

## When to use it
When the capture holds SIP or RTP and the question is about a call: it is not established, it drops, it has audio in one direction only or poor audio.
It is not for other telephony systems (H.323, Skinny, WebRTC in the browser) nor for listening to the audio: the agent cannot play it.

## Procedure
1. `wire_protocol_hierarchy`: check that `sip`, `sdp`, `rtp`, `rtcp` are there. If there is SIP but no RTP, or a lot of UDP «data», go to step 9.
2. `wire_stats {kind: "sip"}`: count requests and responses per method and per code. Note the 4xx, 5xx, 6xx codes and how many retransmissions there are.
3. `wire_fields {fields: ["sip.Call-ID", "sip.from.user", "sip.to.user"], filter: "sip.Method == \"INVITE\"", group: true}`: list the calls. Pick the one to study and filter with `sip.Call-ID == "…"`.
4. `wire_packets {filter: "sip.Call-ID == \"…\""}`: read the dialogue in order. A healthy call is INVITE → 100 Trying → 180 or 183 → 200 OK → ACK → (audio) → BYE → 200 OK. See where it stops.
5. If there is an error: `wire_fields {fields: ["sip.Status-Code", "sip.CSeq.method", "sip.Reason", "sip.Warning"], filter: "sip.Status-Code >= 400", group: true}`. Then `wire_packet` on the response to read who sent it.
6. Retransmissions: `wire_packets {filter: "sip.resend == 1"}`. Over UDP a request without a response is repeated after 0.5 s, then 1 s, 2 s, 4 s. An INVITE repeated without even a 100 means the other side does not receive or does not answer.
7. SDP: `wire_fields {fields: ["sip.Method", "sip.Status-Code", "ip.src", "sdp.connection_info.address", "sdp.media.port", "sdp.media.format", "sdp.media_attr"], filter: "sdp && sip.Call-ID == \"…\""}`. For each side note address, port, codec and direction (`sendrecv`, `sendonly`, `recvonly`, `inactive`). Compare `sdp.connection_info.address` with the `ip.src` of the same packet.
8. `wire_stats {kind: "rtp"}`: one stream per direction. For each read packets, lost (%), maximum and mean jitter. Check that addresses and ports are those of the SDP. With `wire_conversations {layer: "udp"}` check packets and duration in both directions.
9. RTP not recognised: if the signalling is missing, Wireshark shows only UDP. Ask the person: right-click a packet › «Decode As…» › RTP for that port; or Analyze › Enabled Protocols › turn on `rtp_udp`. Then repeat step 8.
10. For per-packet detail ask the person to open Telephony › VoIP Calls (list and call diagram) or Telephony › RTP › RTP Streams › Analyze. Mark the evidence with `wire_mark` (SIP error, SDP with a private address, first RTP packet of each direction).

## Filters and fields
- `sip.Method == "INVITE"`, `sip.Method == "REGISTER"`, `sip.Method == "BYE" || sip.Method == "CANCEL"` — requests by type.
- `sip.Status-Code >= 400` — all the error responses. `sip.Status-Code == 401 || sip.Status-Code == 407` — request for credentials.
- `sip.Status-Code == 200 && sip.CSeq.method == "INVITE"` — answer to the call.
- `sip.Call-ID`, `sip.from.user`, `sip.to.user`, `sip.Contact`, `sip.Via`, `sip.User-Agent` — who calls whom, and through where.
- `sip.resend == 1` — repeated messages. `sip.response-time`, `sip.release-time` — times in ms computed by Wireshark.
- `sip.Reason`, `sip.Warning` — reason in clear, when the server gives it.
- `sdp.connection_info.address`, `sdp.media.port`, `sdp.media.media == "audio"`, `sdp.media.format`, `sdp.mime.type` — where and with which codec the audio will go.
- `sdp.media_attr contains "sendonly"`, `sdp.media_attr contains "inactive"` — hold or audio off. `sdp.media.port == 0` — stream refused.
- `rtp.ssrc`, `rtp.seq`, `rtp.p_type`, `rtp.marker == 1`, `rtp.setup-frame` — stream, sequence, codec, SIP packet that announced it.
- `rtcp.ssrc.fraction > 0`, `rtcp.ssrc.jitter`, `rtcp.ssrc.cum_nr` — loss and jitter reported by the receiver. `rtpevent` — DTMF tones.
- `stun`, `icmp.type == 3 && icmp.code == 3` — attempts to cross the NAT; destination port closed.

## Reading the results
- Codes: 401/407 followed by a new request are normal (authentication). 403 = refused; 404 = number or user does not exist; 408 = no response in time; 480 = not reachable now; 486 = busy; 487 = call cancelled by the caller (a CANCEL follows); 488 = no codec in common (compare the SDPs); 503 = service unavailable.
- Audio in one direction only: usually the SDP of one side announces a private address (10.x, 172.16–31.x, 192.168.x) different from the public `ip.src`. The other side sends the audio to an unreachable address. Other causes: a firewall blocking the RTP ports, SDP modified by a router (SIP ALG), direction `sendonly`/`inactive`.
- If the caller's audio is missing, look at the SDP in the INVITE; if the answerer's is missing, at the SDP in the 200 OK.
- Call dropping after about 30 s: often the ACK does not arrive and the 200 OK is repeated until the time runs out.
- Quality: loss above 1 % is audible; jitter above 30 ms is a problem; one-way delay should stay under 150 ms. Jumps of `rtp.seq` = packets lost or out of order.

## False positives and limits
- A single RTP stream can be normal: call on hold, recorded announcement, silence suppression.
- The measured loss holds for the capture point. If you capture near the transmitter you see little loss even if it is high at the destination: use the receiver's RTCP reports.
- With dynamic payload types (96–127) the jitter can be computed only if the SDP declares the codec.
- SIP over TLS (port 5061) and SRTP are not readable: of SRTP only counters and sequences remain, not the audio.
- `c=0.0.0.0` is the old way of putting on hold, not an error.
- Passwords and authentication headers arrive redacted: report only that they are there.

## Sources
- https://www.rfc-editor.org/rfc/rfc3261 — INVITE/ACK/BYE dialogue, response codes, retransmission timing
- https://www.rfc-editor.org/rfc/rfc3264 — SDP offer/answer, directions, port 0, 0.0.0.0
- https://www.wireshark.org/docs/wsug_html_chunked/ChTelRTP.html — the RTP Streams and Stream Analysis windows
- https://wiki.wireshark.org/RTP_statistics — how Wireshark computes jitter and delta; «Decode As» RTP
- https://ask.wireshark.org/questions/50795/wireshark-2-missing-option-to-try-to-decode-rtp-outside-of-conversation — the `rtp_udp` heuristic in Enabled Protocols
- https://blog.opensips.org/2023/07/06/troubleshooting-one-way-audio-calls/ — order of the checks for one-way audio
- https://cisco.com/en/US/docs/ios/solutions_docs/qos_solutions/QoSVoIP/QoSVoIP.html — loss and delay thresholds (ITU G.114)
