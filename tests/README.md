# Tests

`cargo test` runs everything. An installed Wireshark is needed: the tests use `tshark` and
`dftest` to check the tools and every filter cited in the skills.

| File | What it is |
|---|---|
| `scenario.pcap` | made-up capture, 294 packets with documentation addresses only (192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24): DNS errors, tunnel-like names, a slow server, retransmissions, zero window, a scan of 24 ports, a regular contact every 30 s |
| `make_scenario.py` | the script that generates it: `python3 tests/make_scenario.py` |
| `creds.pcapng` | two HTTP requests with fake credentials, for the tests of the hiding of secrets |
| `sample.pcapng` | 125 random packets of five kinds, for the loading tests |

No capture contains real traffic. `WOA_WRITE=1 cargo test` rewrites the `agents/*.md` files
from `src/kit.rs`.
