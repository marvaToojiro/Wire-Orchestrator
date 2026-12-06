---
name: packet-evidence
description: "How to back a traffic analysis with evidence: filters, packet numbers, marks and uncertainties."
---

Every conclusion must be proven:
- give the display filter that shows the packets, and their numbers;
- cite the fields that matter (for example dns.qry.name, tls.handshake.extensions_server_name, tcp.analysis.flags);
- mark the key packets with wire_mark and a short comment;
- separate what is seen from what is inferred, and say when the capture is not enough to know.
