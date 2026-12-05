#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""Writes tests/scenario.pcap: a small invented capture (documentation addresses only) with the
situations the skills look for: DNS answers and failures, long random names under one domain, a
web exchange with a slow answer, a retransmission, a zero window, a port scan and a contact at
regular intervals. Only the standard library; run it again to rebuild the file:

    python3 tests/make_scenario.py
"""
import os
import struct

PKTS = []  # (time, bytes)


def csum(data):
    if len(data) % 2:
        data += b"\0"
    s = sum(struct.unpack("!%dH" % (len(data) // 2), data))
    while s >> 16:
        s = (s & 0xFFFF) + (s >> 16)
    return ~s & 0xFFFF


def ip4(a):
    return bytes(int(x) for x in a.split("."))


def mac(a):
    return bytes(int(a.split(".")[3]) if i == 5 else (2 if i == 0 else 0) for i in range(6))


IDS = {}


def frame(t, src, dst, proto, payload, ttl=64):
    IDS[src] = IDS.get(src, 0) + 1
    head = struct.pack("!BBHHHBBH4s4s", 0x45, 0, 20 + len(payload), IDS[src], 0x4000, ttl, proto, 0, ip4(src), ip4(dst))
    head = head[:10] + struct.pack("!H", csum(head)) + head[12:]
    PKTS.append((t, mac(dst) + mac(src) + b"\x08\x00" + head + payload))


def udp(t, src, sport, dst, dport, data):
    seg = struct.pack("!HHHH", sport, dport, 8 + len(data), 0) + data
    pseudo = ip4(src) + ip4(dst) + struct.pack("!BBH", 0, 17, len(seg))
    seg = seg[:6] + struct.pack("!H", csum(pseudo + seg) or 0xFFFF) + seg[8:]
    frame(t, src, dst, 17, seg)


def tcp(t, src, sport, dst, dport, seq, ack, flags, data=b"", win=64240, mss=False):
    opts = struct.pack("!BBH", 2, 4, 1460) if mss else b""
    f = {"S": 0x02, "SA": 0x12, "A": 0x10, "PA": 0x18, "FA": 0x11, "R": 0x04, "RA": 0x14}[flags]
    seg = struct.pack("!HHIIBBHHH", sport, dport, seq, ack, (5 + len(opts) // 4) << 4, f, win, 0, 0) + opts + data
    pseudo = ip4(src) + ip4(dst) + struct.pack("!BBH", 0, 6, len(seg))
    seg = seg[:16] + struct.pack("!H", csum(pseudo + seg)) + seg[18:]
    frame(t, src, dst, 6, seg)


def qname(name):
    return b"".join(bytes([len(p)]) + p.encode() for p in name.split(".")) + b"\0"


def dns(t, client, server, ident, name, qtype=1, answer=None, rcode=0, delay=0.02):
    q = qname(name) + struct.pack("!HH", qtype, 1)
    udp(t, client, 50000 + ident % 1000, server, 53, struct.pack("!HHHHHH", ident, 0x0100, 1, 0, 0, 0) + q)
    if answer is None and rcode == 0:
        return  # no answer at all
    an = b""
    if answer:
        rdata = ip4(answer) if qtype == 1 else bytes([len(answer)]) + answer.encode()
        an = b"\xc0\x0c" + struct.pack("!HHIH", qtype, 1, 300, len(rdata)) + rdata
    udp(t + delay, server, 53, client, 50000 + ident % 1000, struct.pack("!HHHHHH", ident, 0x8180 | rcode, 1, 1 if an else 0, 0, 0) + q + an)


def session(t, c, cport, s, sport, request, response, rtt=0.03, think=0.05, lose=False, zero=False):
    """A whole TCP exchange: handshake, request, answer, close."""
    tcp(t, c, cport, s, sport, 1000, 0, "S", mss=True)
    tcp(t + rtt, s, sport, c, cport, 5000, 1001, "SA", mss=True)
    tcp(t + rtt + 0.001, c, cport, s, sport, 1001, 5001, "A")
    t += rtt + 0.002
    tcp(t, c, cport, s, sport, 1001, 5001, "PA", request)
    if lose:  # the request is sent again after no acknowledgement
        tcp(t + 0.3, c, cport, s, sport, 1001, 5001, "PA", request)
        t += 0.3
    cseq = 1001 + len(request)
    tcp(t + rtt, s, sport, c, cport, 5001, cseq, "A", win=0 if zero else 64240)
    if zero:  # the receiver's window closes, then opens again
        tcp(t + rtt + 0.5, s, sport, c, cport, 5001, cseq, "A", win=64240)
        t += 0.5
    tcp(t + rtt + think, s, sport, c, cport, 5001, cseq, "PA", response)
    sseq = 5001 + len(response)
    t += rtt + think + 0.001
    tcp(t, c, cport, s, sport, cseq, sseq, "A")
    tcp(t + 0.001, c, cport, s, sport, cseq, sseq, "FA")
    tcp(t + 0.001 + rtt, s, sport, c, cport, sseq, cseq + 1, "FA")
    tcp(t + 0.002 + rtt, c, cport, s, sport, cseq + 1, sseq + 1, "A")


def http(host, path, agent="Mozilla/5.0 (esempio)"):
    return ("GET %s HTTP/1.1\r\nHost: %s\r\nUser-Agent: %s\r\nAccept: */*\r\n\r\n" % (path, host, agent)).encode()


def reply(code, text, body):
    return ("HTTP/1.1 %d %s\r\nContent-Type: text/html\r\nContent-Length: %d\r\n\r\n" % (code, text, len(body))).encode() + body


PC, PC2, RESOLVER = "192.0.2.10", "192.0.2.20", "192.0.2.53"
WEB, SLOW, C2, SCANNER = "198.51.100.80", "198.51.100.90", "203.0.113.66", "192.0.2.99"

# A normal visit: name, then the page.
dns(0.0, PC, RESOLVER, 1, "www.esempio.test", answer=WEB)
session(0.1, PC, 40001, WEB, 80, http("www.esempio.test", "/"), reply(200, "OK", b"<html>ciao</html>"))
# A missing page and a server that thinks for a long time.
session(1.0, PC, 40002, WEB, 80, http("www.esempio.test", "/manca.html"), reply(404, "Not Found", b"no"))
dns(2.0, PC, RESOLVER, 2, "lento.esempio.test", answer=SLOW)
session(2.1, PC, 40003, SLOW, 80, http("lento.esempio.test", "/rapporto"), reply(200, "OK", b"x" * 400), think=2.5)
# DNS that fails: a name that doesn't exist, a server failure, a question nobody answers.
dns(5.0, PC, RESOLVER, 3, "nonesiste.esempio.test", rcode=3)
dns(5.2, PC, RESOLVER, 4, "guasto.esempio.test", rcode=2)
dns(5.4, PC, RESOLVER, 5, "muto.esempio.test")
dns(6.4, PC, RESOLVER, 5, "muto.esempio.test")
# A lost segment and a closed window.
session(7.0, PC, 40004, WEB, 80, http("www.esempio.test", "/perso"), reply(200, "OK", b"ok"), lose=True)
session(8.0, PC, 40005, WEB, 80, http("www.esempio.test", "/pieno"), reply(200, "OK", b"ok"), zero=True)
# Long random names under one domain, asked as TXT: the shape of a DNS tunnel.
for i in range(30):
    label = "".join("abcdefghijklmnopqrstuvwxyz234567"[(i * 7 + k * 11) % 32] for k in range(52))
    dns(10.0 + i * 0.2, PC2, RESOLVER, 100 + i, label + ".t.tunnel.test", qtype=16, answer="ok%d" % i)
# A scan: one address tries many ports, most of them closed.
for i, port in enumerate([21, 22, 23, 25, 53, 80, 110, 135, 139, 143, 443, 445, 993, 995, 1433, 3306, 3389, 5432, 5900, 8080, 8443, 9200, 11211, 27017]):
    t = 20.0 + i * 0.01
    tcp(t, SCANNER, 51000 + i, PC, port, 7000, 0, "S", mss=True)
    if port in (80, 445):
        tcp(t + 0.001, PC, port, SCANNER, 51000 + i, 9000, 7001, "SA", mss=True)
        tcp(t + 0.002, SCANNER, 51000 + i, PC, port, 7001, 0, "R")
    else:
        tcp(t + 0.001, PC, port, SCANNER, 51000 + i, 0, 7001, "RA")
# A contact every 30 seconds to the same place, always the same size.
dns(29.0, PC2, RESOLVER, 200, "aggiorna.richiamo.test", answer=C2)
for i in range(12):
    session(30.0 + i * 30, PC2, 42000 + i, C2, 8080, http("aggiorna.richiamo.test", "/stato?id=7", agent="agente/1.0"), reply(200, "OK", b"attendi"))

PKTS.sort(key=lambda p: p[0])
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "scenario.pcap")
with open(out, "wb") as f:
    f.write(struct.pack("<IHHiIII", 0xA1B2C3D4, 2, 4, 0, 0, 65535, 1))
    base = 1_750_000_000
    for t, data in PKTS:
        f.write(struct.pack("<IIII", base + int(t), int((t % 1) * 1_000_000), len(data), len(data)) + data)
print("%s: %d pacchetti" % (out, len(PKTS)))
