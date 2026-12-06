---
name: dhcp
description: "Analyses address assignment over DHCP (Discover-Offer-Request-Ack exchange, NAKs, addresses not assigned, rogue servers, options, renewals, relays, a note on DHCPv6). Use it when someone says «it does not get an address», «it has a 169.254 address», «is there another DHCP server on the network?», «it got the wrong gateway or DNS»."
---

## When to use it
A device does not get its address, gets it late, receives a wrong gateway or DNS, or a second DHCP server is suspected.
It is not for static addresses. It needs a capture taken on the same segment as the client and covering the moment it asks for the address.

## Procedure
1. `wire_stats {kind: "dhcp"}`: count the messages by type. In a healthy exchange Discover, Offer, Request and Ack are similar in number. Many Discovers and no Offer: no server answers. NAKs or Declines present: there is a problem to understand.
2. `wire_packets {filter: "dhcp"}`: look at the order. The full exchange is Discover → Offer → Request → Ack (DORA). A client coming back to the network can start directly from Request.
3. Follow one client: `wire_fields {fields: ["dhcp.option.dhcp", "dhcp.id", "ip.src", "dhcp.ip.your", "dhcp.option.dhcp_server_id"], filter: "dhcp.hw.mac_addr == <mac>"}`. The transaction identifier `dhcp.id` ties together the messages of the same exchange.
4. Servers present: `wire_fields {fields: ["dhcp.option.dhcp_server_id", "eth.src", "ip.src"], filter: "dhcp.option.dhcp in {2, 5}", group: true}`. More than one server identifier, or more source MACs, means more servers answering. Two responses from different addresses to the same transaction within about 30 seconds are the typical sign of a rogue server racing the real one.
5. Compare the servers' options: `wire_fields {fields: ["dhcp.option.dhcp_server_id", "dhcp.option.router", "dhcp.option.domain_name_server", "dhcp.option.subnet_mask", "dhcp.option.ip_address_lease_time"], filter: "dhcp.option.dhcp in {2, 5}", group: true}`. A server proposing a gateway or a DNS different from the expected ones is the suspect. Ask the person which server is the legitimate one: the capture does not know.
6. NAKs and refusals: `wire_packets {filter: "dhcp.option.dhcp == 6"}` and `wire_packets {filter: "dhcp.option.dhcp == 4"}`. Open the NAK with `wire_packet {number}`: look at who sends it and at the text, if any, in `dhcp.option.message`. Look at the Request just before: which address it asked for (`dhcp.option.requested_ip_address`).
7. No response: `wire_fields {fields: ["dhcp.hw.mac_addr", "dhcp.secs"], filter: "dhcp.option.dhcp == 1", group: true}`. Repeated Discovers with a growing `dhcp.secs` and no Offer. Then `wire_packets {filter: "ip.src == 169.254.0.0/16"}`: the client gave itself a fallback address.
8. Renewals: `wire_packets {filter: "dhcp.option.dhcp == 3 && dhcp.ip.client != 0.0.0.0"}`. The renewal is a Request sent directly to the server at about half the lease (`dhcp.option.renewal_time_value`). If the Ack does not arrive, at about 87% of the lease (`dhcp.option.rebinding_time_value`) the client asks any server in broadcast.
9. Relay: `wire_packets {filter: "dhcp.ip.relay != 0.0.0.0"}`. The address in `dhcp.ip.relay` tells which network the request comes from. If the requests pass the relay but the responses do not come back, the fault is between relay and server.
10. DHCPv6, if present: `wire_packets {filter: "dhcpv6"}`. The exchange is Solicit → Advertise → Request → Reply (`dhcpv6.msgtype` 1, 2, 3, 7). Then `wire_mark` on the packets that prove the conclusion (the suspect server's Offer, the NAK, the Discover without a response).

## Filters and fields
- `dhcp` — all DHCP over IPv4 (in old versions of Wireshark it was called `bootp`).
- `dhcp.option.dhcp == 1` — message type: 1 Discover, 2 Offer, 3 Request, 4 Decline, 5 Ack, 6 NAK, 7 Release, 8 Inform.
- `dhcp.id == 0x12345678` — one transaction; `dhcp.hw.mac_addr == 00:11:22:33:44:55` — one client.
- `dhcp.option.dhcp_server_id` — the server signing the response; `dhcp.ip.your` — address proposed or assigned; `dhcp.ip.client` — address the client already has.
- `dhcp.option.router`, `dhcp.option.domain_name_server`, `dhcp.option.subnet_mask`, `dhcp.option.domain_name` — gateway, DNS, mask, domain.
- `dhcp.option.ip_address_lease_time`, `dhcp.option.renewal_time_value`, `dhcp.option.rebinding_time_value` — lease and renewal times, in seconds.
- `dhcp.option.requested_ip_address`, `dhcp.option.hostname`, `dhcp.option.vendor_class_id` — what the client asks for and how it presents itself.
- `dhcp.option.classless_static_route`, `dhcp.option.private_proxy_autodiscovery` — routes and proxy imposed by the server: to check when a hostile server is suspected.
- `dhcp.ip.relay != 0.0.0.0`, `dhcp.option.agent_information_option.agent_circuit_id` — passage through a relay and port of origin.
- `dhcp.flags.bc == 1`, `dhcp.secs > 10` — response asked in broadcast; client waiting for more than 10 seconds.
- `dhcpv6`, `dhcpv6.msgtype in {12, 13}` (relay messages), `dhcpv6.status_code`, `dhcpv6.iaaddr.ip`, `dhcpv6.dns_server` — DHCPv6.

## Reading the results
- Discover without Offer: server off, out of the network, without free addresses, or relay missing. The client ends up on 169.254.x.x.
- Offers present but no Request: the client does not see the offers (filter, wrong VLAN) or discards them.
- NAK: the server refuses the requested address. Typical after a change of network or when the lease has expired. The client must start again from Discover. A NAK sent by a server other than the one that made the offer points to two servers in conflict.
- Decline: the client found out (with ARP) that the offered address is already in use. It points to a duplicate address: see the skill `arp`.
- Two servers: the rogue one often answers first and the client accepts its offer. Note the source MAC, the identifier, the gateway and the DNS it proposes.

## False positives and limits
- Two servers can be intended (redundant pair, two relays forwarding the same request). In a well configured pair, though, only one answers per transaction and the options match.
- A home router or a tethering phone connected by mistake is the most common cause of a «rogue server»: it is not necessarily an attack.
- Direct (unicast) responses to another client are not visible from any switch port: the absence of Offer or Ack in the capture does not prove they were not sent.
- To find where the suspect server is connected you need the switch's address table: the capture gives only its MAC.
- The `dhcp.secs` field of some Windows clients has its bytes swapped: huge values are a known defect, not a real wait.

## Sources
- https://www.rfc-editor.org/rfc/rfc2131 — message exchange, NAK, Decline, Inform, direct renewal and broadcast rebinding, role of the relay.
- https://wiki.wireshark.org/DHCP — ports 67/68, filter, fallback address, defect of the secs field.
- https://documentation.meraki.com/SASE_and_SD-WAN/MX/Troubleshooting_and_Support/Troubleshooting/Tracking_Down_Rogue_DHCP_Servers — procedure to recognise a rogue server from the MAC of whoever answers.
- https://www.elastic.co/guide/en/security/8.19/multiple-dhcp-servers-responding-to-the-same-transaction.html — several servers on the same transaction within 30 seconds; hostile options to check; false positives.
- https://www.rfc-editor.org/rfc/rfc8415 — DHCPv6 exchange, ports, relay messages.
