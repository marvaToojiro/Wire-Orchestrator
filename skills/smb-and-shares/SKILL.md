---
name: smb-and-shares
description: "Analyses how Windows file shares (SMB2/SMB3) work in the capture. Use it when the person says «I cannot open the network folder», «access denied to the share», «the file is reported in use», «copying to the server is slow», «which SMB version do they use?»."
---

## When to use it
When the traffic goes to port 445 and the question is why a share does not open, gives an error or is slow.
It is not for looking for attacks or lateral movement (there is a security skill for that), nor for reading the content of the files.

## Procedure
1. `wire_protocol_hierarchy` and `wire_conversations {layer: "tcp"}`: find the connections towards port 445. If there are SYNs without a response or immediate RSTs, the problem is before SMB (network or firewall): stop there.
2. Negotiation: `wire_fields {fields: ["ip.src", "ip.dst", "smb2.dialect", "smb2.sec_mode.sign_required", "smb2.capabilities.encryption"], filter: "smb2.cmd == 0"}`. In the response `smb2.dialect` is the version chosen: 0x0202, 0x0210, 0x0300, 0x0302, 0x0311. In the request there is the list offered by the client.
3. Logon: `wire_packets {filter: "smb2.cmd == 1"}`. With NTLM it is normal to see first a STATUS_MORE_PROCESSING_REQUIRED response and then the final one. With `wire_fields {fields: ["smb2.acct", "smb2.domain", "smb2.host", "smb2.nt_status"], filter: "smb2.cmd == 1"}` you read who logs on and with which outcome.
4. Share: `wire_fields {fields: ["smb2.tree", "smb2.share_type", "smb2.nt_status", "smb2.share_flags.encrypt_data"], filter: "smb2.cmd == 3"}`. `smb2.tree` is the `\\server\share` path requested.
5. Real errors: `wire_fields {fields: ["smb2.cmd", "smb2.nt_status", "smb2.filename"], filter: "smb2.flags.response == 1 && smb2.nt_status != 0 && smb2.nt_status != 0x00000103 && smb2.nt_status != 0xc0000016 && smb2.nt_status != 0x80000006", group: true}`. For each important error open the response with `wire_packet` and go back to the request (field `smb2.response_to`) to see the file and the kind of access asked.
6. Times per command: `wire_stats {kind: "smb2"}`. For each command look at the number of calls and the minimum, maximum and mean time. Ignore Notify and, in part, Ioctl: they wait for events.
7. Slow responses: `wire_fields {fields: ["smb2.cmd", "smb2.time", "smb2.filename", "smb2.read_length", "smb2.write_length"], filter: "smb2.time > 0.5 && smb2.cmd != 15"}`. Adapt the threshold: on a local network a few milliseconds is normal.
8. Block size: `wire_fields {fields: ["smb2.read_length"], filter: "smb2.cmd == 8 && smb2.flags.response == 0", group: true}` (and `smb2.write_length` with `smb2.cmd == 9`). Small blocks (a few KB) = a great many exchanges = slow copy if the network has latency.
9. Network under SMB: `wire_expert_info` and `wire_packets {filter: "tcp.port == 445 && (tcp.analysis.retransmission || tcp.analysis.zero_window)"}`. Retransmissions = packet loss; zero window = the receiver cannot keep up (slow disk or application).
10. Encryption: `wire_packets {filter: "smb2.header.transform.flags.encrypted == 1", limit: 5}`. If there are any, from there on commands, names and errors are not visible. Mark with `wire_mark` the decisive error or the first slow response.

## Filters and fields
- `smb2`, `tcp.port == 445` — all SMB2/3. `smb` — SMB1 (old; at the start a single SMB1 Negotiate may appear, it is normal).
- `smb2.cmd == 0` negotiate, `smb2.cmd == 1` session setup, `smb2.cmd == 3` tree connect, `smb2.cmd == 5` create (open), `smb2.cmd == 6` close.
- `smb2.cmd == 8` read, `smb2.cmd == 9` write, `smb2.cmd == 14` find (folder listing), `smb2.cmd == 15` notify, `smb2.cmd == 16` getinfo.
- `smb2.flags.response == 1` — responses only. `smb2.nt_status != 0` — unsuccessful responses.
- `smb2.nt_status == 0xc0000022` access denied; `smb2.nt_status == 0xc0000034` name not found; `smb2.nt_status == 0xc000003a` path not found.
- `smb2.nt_status == 0xc0000043` sharing violation; `smb2.nt_status == 0xc000006d` logon failure; `smb2.nt_status == 0xc00000cc` share does not exist.
- `smb2.time`, `smb2.response_to`, `smb2.response_in` — time between request and response, and the link between the two.
- `smb2.filename`, `smb2.tree`, `smb2.fid`, `smb2.sesid`, `smb2.tid`, `smb2.msg_id` — what, on which session and share.
- `smb2.create.disposition`, `smb2.create.action`, `smb2.create.oplock` — how the file is opened and what happened.
- `smb2.read_length`, `smb2.write_length`, `smb2.file_offset`, `smb2.max_read_size`, `smb2.max_write_size` — block size and negotiated limits.
- `smb2.flags.signature == 1`, `smb2.sec_mode.sign_required`, `smb2.sec_mode.sign_enabled` — message signing.
- `smb2.ses_flags.encrypt`, `smb2.share_flags.encrypt_data`, `smb2.negotiate_context.cipher_id`, `smb2.header.transform.flags.encrypted == 1` — encryption asked for and in use.
- `smb2.ses_flags.guest == 1` — session logged on as guest.

## Reading the results
- Access denied on the tree connect: the permissions on the share are missing. On the create: the permissions on the file or folder are missing (or a wider access than needed is asked).
- Share does not exist (0xc00000cc): wrong name or share removed. Check `smb2.tree`.
- Sharing violation: the file is already open by someone else in an incompatible way. Look for the other creates on the same `smb2.filename`.
- Logon failure in the session setup: wrong credentials or locked account. If Kerberos is used, look at the errors on port 88 just before.
- Slow with a high `smb2.time` on read/write and clean TCP: it is the server (disk). Low `smb2.time` but long pauses between a response and the next request: it is the client or the application. Retransmissions or high latency: it is the network.
- Many small files are always slower than one large file: each file costs a create, a getinfo, a close.
- Signing leaves everything readable. SMB3 encryption hides everything after the session setup: addresses, session ids, sizes and timing of the messages remain.

## False positives and limits
- Non-error statuses: STATUS_PENDING (0x103, interim response), STATUS_MORE_PROCESSING_REQUIRED (logon in several steps), STATUS_NO_MORE_FILES (end of listing), STATUS_BUFFER_OVERFLOW (0x80000005, partial data).
- «Name not found» is very frequent and harmless: Windows looks for `desktop.ini`, thumbnails, files that do not exist.
- The sum of the times can exceed the duration of the capture: SMB2 sends several requests in parallel.
- Without the start of the connection dialect, user and share name are not visible.
- Decryption needs the session key, which the person enters in Preferences › Protocols › SMB2; the agent cannot do it and must not ask for it in chat.
- Capturing on the client the times include the network; on the server only the processing. The comparison between the two points tells how much the network weighs.

## Sources
- https://learn.microsoft.com/en-us/troubleshoot/windows-server/networking/negotiate-session-setup-tree-connect-fails — what to look at when negotiation, session, tree connect fail
- https://techcommunity.microsoft.com/blog/coreinfrastructureandsecurityblog/introduction-to-network-trace-analysis-5-smb-sounds-good-to-me/4180024 — order of the analysis, harmless statuses, weight of small files
- https://wiki.wireshark.org/SMB2 — command codes, dialects, signing
- https://www.wireshark.org/docs/wsug_html_chunked/ChStatSRT.html — response-time statistics per command
- https://ask.wireshark.org/questions/56304/how-can-smb2-srt-sum-be-higher-than-the-whole-capture — parallel requests and the sum of the times
- https://sharkfest.wireshark.org/retrospective/sfeu/presentations16eu/19.pdf — threshold on the times, Notify to be ignored
- https://www.snia.org/sites/default/files/SDCEMEA/2019/SMB3seminar/Aptel-New_SMB3_features_in_Wireshark.pdf — SMB3 decryption with the session key
