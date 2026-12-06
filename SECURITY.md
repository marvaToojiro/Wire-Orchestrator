# Security

## Reporting a problem

If you find a security problem, do not open a public issue with the details. Use GitHub's
private reporting: on the repository page, **Security › Report a vulnerability**. Write what
you saw, how to repeat it and on which system (Wireshark version, operating system, engine
used). Do not attach captures with other people's data.

This is a project maintained by volunteers: there is no guaranteed response time. Only the
latest version is fixed.

## What leaves the computer

- **To the engine you chose** (a service with your own key, a model on the computer, an
  installed agent): the text of your messages, the context you attach and the results of the
  tools, that is, parts of the packets' content. Never the whole capture in one go. With a
  model on the computer (LM Studio, Ollama, a server of your own on `localhost`) nothing
  leaves. With a server of your own on another computer the data goes to that computer: if
  the address is `http://` and not `https://` it travels in the clear on the network, and the
  settings say so when you check the address.
- **Nothing else.** The plugin has no telemetry, does not check for updates and contacts no
  address other than that of the chosen engine.

## Protections in place and their limits

| Protection | What it does | What it does not do |
|---|---|---|
| Hiding of secrets (`src/redact.rs`) | hides Authorization, Cookie, Set-Cookie, PASS/AUTH/LOGIN lines and the values of keys with known names (password, token, secret, api_key…); the agent sees «[hidden]» | does not recognise a secret under another name; does not touch the rest of the content |
| Hiding in `wire_fields` and `wire_stats` | hides the fields that carry a secret by name (`http.authbasic`, `snmp.community`, `ldap.simple`, fields with password, token or secret in the name), the arguments of PASS and AUTH, the values of a form or a JSON when the key is a secret, and the raw bytes that contain one of these | does not recognise a secret inside raw bytes with a different encoding (for example Base64 after `AUTH LOGIN`) |
| Data fencing | the output of `wire_packet` and `wire_follow_stream` is marked as untrusted data and the instructions forbid carrying it out | does not absolutely prevent a model from being led by a packet built on purpose |
| Permissions Ask / Changes / All | every tool that changes the window or writes a file goes through here, even if the call comes from the local port (an outside session connected through MCP) | with «All» and an installed agent, the agent can run commands on the computer with its own tools; the MCP server working on its own, without Wireshark open, has no panel: the permissions of the agent using it apply |
| Local port (`src/bridge.rs`) | listens only on 127.0.0.1; every request must carry the session secret written in `window.port` (0600) | does not protect from a program that runs as your own user and can read that file |
| Files | `wire_open_file` and `wire_save_file` want absolute paths; saving does not overwrite without an explicit request | the agent can still open any capture your user can read |
| Service keys | in the keychain (macOS) or in `keys.json` with permissions 0600; passed to curl in a temporary 0600 file, never in the arguments nor in the log | on Windows and Linux the file is not encrypted |
| Maximum times | tshark, dumpcap and editcap are stopped after 180 s | – |

## What counts as a security problem

- A secret with a name covered by the hiding that reaches the agent anyway.
- A call from the local port accepted without the secret, or a change carried out without
  going through the permissions.
- A service key that ends up in the log, in a process's arguments or in a file readable by
  other users.
- Writing or overwriting files beyond what was asked.

It does not count, because it is a declared limit: a model that gets an analysis wrong, or a
secret with a name the hiding does not know (but a proposal to add it is welcome).
