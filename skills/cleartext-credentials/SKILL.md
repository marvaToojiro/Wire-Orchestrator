---
name: cleartext-credentials
description: "Finds in the capture the protocols that carry user name and password without encryption (FTP, Telnet, HTTP Basic and web forms, POP, IMAP, SMTP, SNMP v1/v2c, LDAP simple bind) and says where they are and what to change, without ever showing the values. Use it when they ask «are there clear-text passwords?», «which services are not encrypted?», «check whether credentials are exposed»."
---

## When to use it
For a security check of your own network, or when you want to know which services and which accounts are exposed to whoever can listen to the traffic. It is not for recovering a password: secrets arrive redacted («[hidden]») and must stay that way. MITRE ATT&CK entries: T1040 (network sniffing), T1552 (unsecured credentials).

## Procedure
1. `wire_protocol_hierarchy`: note which of these protocols appear: FTP, Telnet, HTTP, POP, IMAP, SMTP, SNMP, LDAP. If none is present, the answer is already «nothing in clear in this capture».
2. FTP: `wire_fields {fields: ["ip.src","ip.dst","ftp.request.command"], filter: "ftp.request.command in {\"USER\", \"PASS\"}", group: true}`. Outcome with `ftp.response.code == 230` (succeeded) or `ftp.response.code == 530` (failed). If `ftp.request.command == "AUTH"` comes first the session moves to TLS.
3. HTTP: `wire_fields {fields: ["ip.src","http.host","http.request.uri"], filter: "http.authbasic || http.authorization contains \"Basic\"", group: true}` for Basic authentication. For login forms: `wire_fields {fields: ["ip.src","http.host","http.request.uri","urlencoded-form.key"], filter: "http.request.method == \"POST\" && urlencoded-form.key matches \"(?i)pass|pwd|user|login\""}`. Report the names of the form fields, not the values.
4. Mail: `wire_packets {filter: "pop.request.command in {\"USER\", \"PASS\"}"}`, `wire_packets {filter: "imap.request.command == \"LOGIN\" || imap.request.command == \"AUTHENTICATE\""}`, `wire_packets {filter: "smtp.req.command == \"AUTH\""}`. Check whether `STARTTLS` (or `STLS` for POP) appears earlier in the same flow: in that case the rest is encrypted.
5. Telnet: `wire_conversations {layer: "tcp"}` after `wire_filter` on `telnet || tcp.port == 23`. The presence of a session is enough: everything typed, the login included, is readable. There is no need to open the flow.
6. SNMP: `wire_fields {fields: ["ip.src","ip.dst","snmp.version"], filter: "snmp.community && snmp.version in {0, 1}", group: true}`. Version 0 = SNMPv1, 1 = v2c: the community is a clear-text password in every packet.
7. LDAP: `wire_fields {fields: ["ip.src","ip.dst","ldap.name"], filter: "ldap.protocolOp == 0 && ldap.authentication == 0 && tcp.port == 389", group: true}`. It is a simple bind without TLS. If `ldap.name` is empty it is an anonymous bind, without a password. The outcome is in `ldap.resultCode` (49 = wrong credentials).
8. For each case found open one packet with `wire_packet {number: <n>, bytes: false}` only to confirm protocol, direction and account. If a value does not come out redacted, do not report it and do not copy it into comments.
9. `wire_mark` on the packets with a comment such as «FTP password in clear, client → server» (never the value). For an overview the person can open in Wireshark **Tools → Credentials**, which lists packet, protocol and user name for FTP, HTTP, IMAP, POP and SMTP.
10. Report a table: protocol, client, server and port, account (user name), kind of secret, packet number, outcome of the login, recommendation.

## Filters and fields
- `ftp.request.command == "USER"`, `ftp.request.command == "PASS"`, `ftp.response.code` — FTP login and outcome. The argument is in `ftp.request.arg`: use it only for the user name.
- `http.authbasic`, `http.authorization`, `http.proxy_authorization`, `http.www_authenticate` — HTTP authentication; `http.www_authenticate` tells the scheme the server asks for.
- `urlencoded-form.key` — names of the fields of a submitted form; `http.cookie` — session cookies in clear.
- `pop.request.command`, `imap.request.command`, `smtp.req.command`, `smtp.response.code == 235` — mail login commands; 235 = SMTP login succeeded.
- `snmp.community`, `snmp.version` — SNMP v1 and v2c.
- `ldap.authentication == 0`, `ldap.name`, `ldap.resultCode` — simple bind, identity used, outcome.
- `telnet`, `tcp.port == 23` — Telnet sessions.
- `tcp.port in {21, 23, 25, 110, 143, 389}` — typical ports of clear-text services, for a first count.
- To be used only inside an existence filter, never as a field to extract: `http.authbasic`, `snmp.community`, `ldap.simple`, `smtp.auth.password`, `imap.request.password`, `pop.request.parameter`, `urlencoded-form.value`.

## Reading the results
- Basic and the `AUTH PLAIN`/`AUTH LOGIN` exchanges use Base64: it is an encoding, not encryption. It counts as clear text.
- Digest, NTLM, CRAM-MD5, Kerberos do not send the password but a derived response: a lower risk, but still attackable offline. Report them as «weak», not as «in clear».
- A session cookie over HTTP is worth as much as the password as long as the session is open.
- What weighs more: administrative accounts, domain credentials (LDAP), SNMP communities with write access, traffic crossing the Internet or guest networks.
- Recommendations: FTP → SFTP or FTPS; Telnet → SSH; HTTP → HTTPS with redirect and HSTS; mail → ports with TLS (993, 995, 465) or mandatory STARTTLS; SNMP → v3 with authentication and encryption; LDAP → LDAPS (636) or StartTLS and refusal of unencrypted simple binds. Change the exposed passwords.

## False positives and limits
- An `anonymous` FTP login, an anonymous LDAP bind and requests without a body do not expose a real secret.
- If the traffic already travels inside a VPN or a tunnel, and the capture is taken after decryption, the real exposure is lower: ask where the capture point was placed.
- A POST with a field called «user» is not necessarily a login: look at the address of the page.
- Protocols on unusual ports may not be recognised: the person can use **Analyze → Decode As** and then the step is repeated.
- The capture shows only what passed in that period: absence does not guarantee that the service does not accept clear-text logins.

## Sources
- https://www.wireshark.org/docs/wsug_html_chunked/ChUseToolsMenuSection.html — the Credentials tool and the protocols covered.
- https://attack.mitre.org/techniques/T1040/ — sniffing traffic to obtain credentials of unencrypted protocols.
- https://datatracker.ietf.org/doc/html/rfc7617 — HTTP Basic: Base64 without protection.
- https://datatracker.ietf.org/doc/html/rfc4513 — LDAP: simple bind, anonymous bind, need for TLS.
- https://datatracker.ietf.org/doc/html/rfc3207 — STARTTLS for SMTP.
- https://unit42.paloaltonetworks.com/using-wireshark-display-filter-expressions/ — filters for unencrypted FTP and SMTP.
- https://www.wireshark.org/docs/dfref/ — names of the fields (ftp, pop, imap, smtp, snmp, ldap).
