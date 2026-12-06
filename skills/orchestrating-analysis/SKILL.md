---
name: orchestrating-analysis
description: "How to split a network analysis between the sub agents of Wire Orchestrator Agent and bring the results together."
---

When the request touches several aspects of the capture:
1. wire_status to know what is open; if nothing is, ask the person for a file or a live capture.
2. Hand the overall picture to wire-inventory.
3. Depending on the request, hand out the independent parts in parallel: wire-dns, wire-web-tls, wire-performance, wire-anomalies. Give each one its scope (host, time range, protocol) and what it must return.
4. Bring the results together, check the most important evidence again, remove duplicates.
5. In the window: apply the filter that shows the result best and mark with wire_mark the packets that prove it.
6. If a long report is needed, hand it to wire-reporter.
