---
name: lateral-movement
description: "Looks in a capture for the signs of lateral movement in a Windows network: SMB towards administrative shares, remote service creation (PsExec and the like), DCE/RPC, Kerberos and NTLM anomalies, RDP and WinRM between workstations. Use it when they ask «did they move to other machines?», «did this PC attack the others?», «is there PsExec or Kerberoasting?»."
---

## When to use it
After a suspected compromise, to understand whether an internal host reached other hosts with administration tools. The simplest signal is a workstation talking SMB, RPC, RDP or WinRM to another workstation. It is not for traffic towards the Internet (see `beaconing` and `data-exfiltration`). MITRE ATT&CK entries: T1021.001 (RDP), T1021.002 (SMB shares), T1021.003 (DCOM), T1021.006 (WinRM), T1569.002 (service execution), T1053.005 (scheduled task), T1047 (WMI), T1570 (tool transfer), T1558.003 and .004 (Kerberoasting, AS-REP roasting), T1550.002 (pass the hash), T1003.006 (DCSync).

## Procedure
1. Ask or work out which addresses are servers (domain controllers, file servers) and which are workstations. `wire_stats {kind: "kerberos"}` and `wire_endpoints {layer: "ip"}` help: the domain controller is the one receiving Kerberos and LDAP from everybody.
2. Map who opens administration connections: `wire_fields {fields: ["ip.src","ip.dst","tcp.dstport"], filter: "tcp.flags.syn == 1 && tcp.flags.ack == 0 && tcp.dstport in {135, 139, 445, 3389, 5985, 5986}", group: true}`. Flag the workstation → workstation pairs and the sources touching many hosts.
3. Shares: `wire_fields {fields: ["ip.src","ip.dst","smb2.tree"], filter: "smb2.cmd == 3 && smb2.flags.response == 0", group: true}`. `ADMIN$` and `C$` towards a workstation are rare in normal use; `IPC$` alone is common.
4. Files and named pipes: `wire_fields {fields: ["ip.src","ip.dst","smb2.filename"], filter: "smb2.cmd == 5 && smb2.flags.response == 0", group: true}`. Look for executables written (`.exe`, `.dll`, `.bat`, `.ps1`) and the pipes `svcctl` (service control), `atsvc` (scheduled tasks), `winreg` (remote registry), `samr`, `lsarpc`. Names like `PSEXESVC` or pipes ending in `-stdin`, `-stdout`, `-stderr` point to PsExec.
5. RPC operations: `wire_fields {fields: ["ip.src","ip.dst","svcctl.opnum"], filter: "svcctl", group: true}`. 12 and 24 = create service, 19 and 31 = start service, 2 = delete. The sequence write to `ADMIN$` → create → start → delete is the signature of remote execution through a service. Look also at `atsvc`, `winreg`, `drsuapi.opnum == 3` (directory replication: legitimate only between domain controllers).
6. Kerberos: `wire_fields {fields: ["ip.src","kerberos.CNameString","kerberos.SNameString","kerberos.etype"], filter: "kerberos.msg_type == 13", group: true}`. A single host that in a short time obtains tickets for many different services, with encryption 23 (RC4) where the rest uses 17 or 18 (AES), suggests Kerberoasting. Then `wire_fields {fields: ["ip.dst","kerberos.error_code","kerberos.CNameString"], filter: "kerberos.msg_type == 30", group: true}` for the errors.
7. NTLM and failed logons: `wire_fields {fields: ["ip.src","ip.dst","ntlmssp.auth.domain","ntlmssp.auth.username","ntlmssp.auth.hostname"], filter: "ntlmssp.messagetype == 0x00000003", group: true}` and `wire_packets {filter: "smb2.nt_status == 0xc000006d"}`. Many users tried from the same host = password attempts; the same user towards many hosts = credential reuse.
8. RDP and WinRM: `wire_conversations {layer: "tcp"}` after `wire_filter` on `tcp.port == 3389 || tcp.port == 5985 || tcp.port == 5986`. Look at source, duration and bytes; `rdp.rt_cookie` shows the user name announced at the start; for WinRM `http.request.uri contains "/wsman"`.
9. Put the events in time order for each source (`wire_packets` with the filter of the pair) and build the chain: from where, to where, with which account, by which means.
10. `wire_mark` on the key packets (connection to the share, creation of the file, create/start service, anomalous ticket). Report accounts and host names, never hashes or authentication responses.

## Filters and fields
- `smb2.cmd == 3`, `smb2.tree` — connection to a share and its name.
- `smb2.cmd == 5`, `smb2.filename` — opening or creation of files and pipes; `smb2.cmd == 9` write.
- `smb2.cmd == 1`, `smb2.nt_status` — session setup and outcome (`0xc000006d` logon failed, `0xc0000022` access denied).
- `dcerpc.cn_bind_to_uuid` — RPC interface requested; `367abb81-9844-35f1-ad32-98f038001003` is service control.
- `svcctl.opnum`, `atsvc`, `winreg`, `samr`, `lsarpc`, `srvsvc`, `drsuapi` — RPC interfaces recognised by Wireshark.
- `kerberos.msg_type` — 10 AS-REQ, 11 AS-REP, 12 TGS-REQ, 13 TGS-REP, 30 error.
- `kerberos.CNameString`, `kerberos.SNameString`, `kerberos.etype`, `kerberos.error_code`, `kerberos.padata_type` — who asks, for which service, with which encryption, with which outcome.
- `ntlmssp.auth.username`, `ntlmssp.auth.domain`, `ntlmssp.auth.hostname` — identity in the NTLM authentication.
- `rdp.rt_cookie`, `rdp.neg_type`, `tcp.port == 3389` — start of an RDP session.
- `smb.cmd`, `smb.path`, `smb.file` — the equivalents for SMB1, which is already worth reporting by itself.

## Reading the results
- Kerberos errors: 25 (pre-authentication required) is normal at the first attempt. 24 repeated = wrong passwords; 6 on many names = search for existing users; 18 = account locked; 14 = encryption not supported.
- `kerberos.etype` appears in several places: in the request it is the list of what the client accepts, and 23 there is common. What counts is the encryption of the ticket in the response.
- An AS-REP obtained without the request carrying `kerberos.padata_type == 2` points to an account without pre-authentication: it is the target of AS-REP roasting.
- From the network a «pass the hash» is identical to a normal NTLM logon: you can only say who, from where and to where, not how the credential was obtained.
- Several means used by the same source within a few minutes, towards hosts in sequence, weigh more than a single event.

## False positives and limits
- Administrators, software distribution, inventory, backup, antivirus and vulnerability scanners use `ADMIN$`, `svcctl` and PsExec legitimately. Ask whether source and account are expected.
- Old systems and some devices still use RC4 or NTLM: compare with the rest of the capture.
- Encrypted SMB 3 hides the names of shares, files and pipes after the session setup; RDP and WinRM are encrypted: who, when and how much remain.
- Service and pipe names can be changed: the absence of `PSEXESVC` rules nothing out.
- The capture sees only the traffic passing the listening point: the traffic between two workstations on the same switch is often missing. Confirmation comes from the Windows event logs (7045, 4624, 4769, 5145).

## Sources
- https://attack.mitre.org/techniques/T1021/002/ — technique, administrative shares and related techniques.
- https://attack.mitre.org/techniques/T1558/003/ — Kerberoasting: RC4 encryption and anomalous volume of ticket requests.
- https://www.praetorian.com/blog/threat-hunting-how-to-detect-psexec/ — traces of PsExec (file in `ADMIN$`, service, pipes) and false positives.
- https://www.extrahop.com/blog/psexec-explanation-and-lateral-movement — SMB and RPC sequence towards the service manager.
- https://unit42.paloaltonetworks.com/wireshark-tutorial-examining-trickbot-infections/ — example of 445 traffic from a client to a domain controller after an infection.
- https://www.wireshark.org/docs/dfref/k/kerberos.html — names of the Kerberos fields (type, error and encryption values checked on the installed Wireshark).
