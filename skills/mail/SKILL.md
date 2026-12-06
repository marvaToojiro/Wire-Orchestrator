---
name: mail
description: "Analyses mail traffic (SMTP, IMAP, POP3) — follows a delivery, reads the response codes, checks whether STARTTLS is there, finds clear-text logins (where and of which kind, never the value) and the signs of bulk sending. Use it when someone asks «why does the mail not go out?», «does the mail travel encrypted?», «is this PC sending spam?»."
---

## When to use it
Messages refused or delayed, a doubt that mail or passwords pass in clear, a host opening many connections towards mail servers.
It is not for webmail (it is HTTPS) nor for reading the content of encrypted sessions: after STARTTLS or on ports 465, 993, 995 you only see that the session exists.

## Procedure
1. `wire_conversations {layer: "tcp", limit: 50}` and `wire_packets {filter: "tcp.port in {25, 465, 587, 110, 995, 143, 993}", limit: 20}`: which mail ports are in use and between whom. 25 is the exchange between servers, 587 the clients' submission, 143 IMAP, 110 POP3; 465, 993 and 995 are encrypted from the start.
2. `wire_protocol_hierarchy`: if `smtp`, `imap` or `pop` appear there is at least a clear-text part to read.
3. SMTP commands: `wire_fields {fields: ["tcp.stream", "smtp.req.command", "smtp.req.parameter"], filter: "smtp.req.command"}`. A healthy delivery is EHLO → MAIL → RCPT (one per recipient) → DATA → QUIT.
4. Responses: `wire_fields {fields: ["smtp.response.code", "ip.src"], filter: "smtp.response.code", group: true}`. 2xx is fine, 354 «send the text», 4xx temporary error (the sender will retry), 5xx final refusal. For the errors: `wire_packets {filter: "smtp.response.code >= 400"}` and read the text with `wire_packet {number}`.
5. Follow a session from the start: `wire_follow_stream {protocol: "tcp", stream: <n>}`. Read the 220 greeting, the list of extensions after EHLO, the exact point where the server refuses.
6. Encryption: `wire_packets {filter: "smtp.rsp.parameter contains \"STARTTLS\""}` (the server offers it) and `wire_packets {filter: "smtp.req.command == \"STARTTLS\""}` (the client asks for it). After the 220 response to the command TLS must start: `wire_packets {filter: "tls.handshake.type == 1 && tcp.port in {25, 587, 110, 143}"}`.
7. Clear-text logins: `wire_packets {filter: "smtp.req.command == \"AUTH\" || imap.request.command == \"LOGIN\" || pop.request.command in {\"USER\", \"PASS\"}"}`. If they appear, the login happened without encryption. Report packet, protocol, server and kind of mechanism (PLAIN, LOGIN, USER/PASS). The values arrive already redacted: do not look for them and do not report them.
8. Outcome of the login: SMTP 235 succeeded, 535 credentials refused; IMAP `imap.response.status` OK or NO; POP `pop.response.indicator` +OK or -ERR.
9. Bulk sending: `wire_fields {fields: ["ip.src"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0 && tcp.dstport in {25, 465, 587}", group: true}`, then for the host at the top the same extraction with `ip.dst`. Count also `wire_fields {fields: ["dns.qry.name"], filter: "dns.qry.type == 15", group: true}` (lookups of the mail servers of many domains) and `wire_io {interval_s: 60, filter: "tcp.dstport in {25, 465, 587}"}` for the pace.
10. Clear-text messages: `wire_fields {fields: ["imf.from", "imf.to", "imf.subject"], filter: "imf"}`. Then `wire_mark` on the evidence (refused command, clear-text login, first connection of the wave) with a comment.

## Filters and fields
- `smtp`, `imap`, `pop` — the three protocols when they are in clear.
- `smtp.req.command`, `smtp.req.parameter` — command and argument; `smtp.req.command in {"MAIL", "RCPT"}` — envelope sender and recipients.
- `smtp.response.code`, `smtp.rsp.parameter` — code and text of the response; `smtp.response.code in {535, 550, 554}` — login denied, mailbox refused, transaction refused.
- `smtp.req.command == "STARTTLS"`, `imap.request.command == "STARTTLS"`, `pop.request.command == "STLS"` — request for encryption in the three protocols.
- `smtp.auth.username`, `smtp.auth.password`, `imap.request.username` — presence of the login fields (only to know where they are; the value is redacted).
- `imap.request.command`, `imap.response.status`; `pop.request.command`, `pop.response.indicator == "-ERR"` — IMAP and POP commands and outcomes.
- `smtp.data.fragment`, `imf`, `imf.from`, `imf.to`, `imf.subject`, `imf.message_id` — content and headers of the messages that passed in clear.
- `tls.handshake.type == 1 && tcp.port in {25, 465, 587, 993, 995}` — start of encrypted mail sessions.
- `tcp.flags.syn == 1 && tcp.flags.ack == 0 && tcp.dstport in {25, 465, 587}` — new connections towards mail servers.
- `dns.qry.type == 15`, `dns.mx.mail_exchange` — MX lookups and servers indicated.

## Reading the results
- 4xx: temporary problem (greylisting, mailbox full, server busy). 421 means the server closes. The sender retries later: a delay, not a loss.
- 550 on RCPT: recipient does not exist or is refused by rule. 554 at the greeting or after DATA: the server refuses the session or the message (reputation, antispam). 530: login needed before sending.
- STARTTLS offered and used: good. Offered and not used: the client does not ask for it. Not offered on a server that normally has it: someone on the path may have stripped it from the response to force clear text. It must be verified by capturing near the server.
- AUTH PLAIN or LOGIN without TLS: the credentials are only base64-encoded, not protected. It is a fact to report with priority, saying that the password must be changed.
- Bulk sending: a host that is not a mail server opens within a few minutes tens of connections towards servers of different domains on port 25, with many MX lookups and many 5xx refusals.

## False positives and limits
- A mail server, a mailing list or a notification system sends a lot of mail by trade: ask the person what role the host has.
- Normal clients use 587 or 465 towards a single server. Direct connections to port 25 of many servers from a PC are anomalous, but a test program or a device (printer, NAS) may do it towards a single server.
- On ports 465, 993, 995 and after STARTTLS you see no commands, codes or logins: the skill only tells who talks to whom, when and how much.
- To read an encrypted session the keys would be needed: the person can load them in Wireshark from Preferences → Protocols → TLS, if they have them and are entitled to.
- Envelope sender and recipients (MAIL, RCPT) can differ from those in the message headers: it is not in itself a forgery.
- If the capture starts with the session already open, greeting and extensions are missing and you cannot tell whether STARTTLS was offered.

## Sources
- https://www.rfc-editor.org/rfc/rfc5321 — sequence of the SMTP commands and meaning of the response classes.
- https://www.rfc-editor.org/rfc/rfc3207 — STARTTLS: announcement, codes, the attack that strips the extension.
- https://www.rfc-editor.org/rfc/rfc4954 — AUTH: codes 235, 334, 530, 535; base64 is not protection.
- https://www.rfc-editor.org/rfc/rfc8314 — recommended ports and the move away from clear-text login.
- https://www.rfc-editor.org/rfc/rfc9051 — IMAP: LOGIN, STARTTLS, LOGINDISABLED, OK/NO/BAD responses.
- https://www.rfc-editor.org/rfc/rfc1939 — POP3: USER/PASS, APOP, +OK/-ERR.
- https://wiki.wireshark.org/SMTP — basic filters and port.
- https://unit42.paloaltonetworks.com/using-wireshark-display-filter-expressions/ — the `smtp.req.command` and `smtp.data.fragment` filters for spam activity.
- https://unit42.paloaltonetworks.com/wireshark-tutorial-emotet-infection/ — what a host sending spam looks like (ports 25, 465, 587, volume).
