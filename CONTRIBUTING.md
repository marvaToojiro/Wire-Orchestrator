# Contributing

Thanks for your interest. A few rules, short and simple.

## Before you start

- For a defect or a proposal open an issue and describe what happens, what you expected and
  on which system (Wireshark, operating system, engine).
- For a security problem follow `SECURITY.md`, not a public issue.
- Do not attach captures with other people's data: use `tests/sample.pcapng` or a capture
  built on purpose (`text2pcap`).

## Building and testing

```sh
cargo test                                       # the core: it must pass in full
cargo build --release --no-default-features      # the core inside the panel
cargo build --release                            # the helper program
cmake -S wireshark-plugin -B build …             # the plugin: see docs/INSTALL.md
```

To try the plugin do not install it in your own profile: use a throw-away HOME, as
`checks/wireshark/run-isolated.sh` does.

## Code rules

- The plugin (`wireshark-plugin/plugin.c`) uses only Wireshark's public API. Where the panel
  uses internal names of the window (`woa_host.cpp`), the name must also be added to the
  `caps()` check, so that its absence is declared.
- Languages. Code comments are in English. Everything the model reads (skills, commands, sub
  agents, tool descriptions and results, the system prompt) is in English. Everything the
  person reads (panel, messages, errors) exists in Italian and English, plain and direct:
  `crate::t!("it", "en")` and `crate::tf!("it {}", "en {}", …)` in Rust, `WT("it", "en")` in
  the Qt panel. The language follows the «Language» setting, else the language Wireshark or
  the system runs in.
- Every behaviour or security fix has a test that fails without the fix.
- A tool that changes the window or writes a file goes through the permissions
  (`tools::needs_permission`). Everything that reads packet content goes through the hiding
  of secrets (`src/redact.rs`).
- Every new file starts with the line `SPDX-License-Identifier: GPL-2.0-or-later`.
- A new dependency must have a GPL-compatible licence and must be added to `THIRD-PARTY.md`.
  The core inside the panel keeps few dependencies.

## Adding or changing a skill

A skill is a folder `skills/<name>/SKILL.md` (lowercase name with hyphens, equal to the `name`
field), written in English. The format is that of the others: a quoted `description` saying
what it does and when to use it, then «When to use it», «Procedure» (steps naming the
`wire_*` tools), «Filters and fields», «Reading the results», «False positives and limits»,
«Sources».

- Write in your own words and cite the sources as addresses: no copied text.
- `cargo test` checks that the skill names only tools and arguments that exist and that every
  filter and field between backticks is accepted by the installed Wireshark.
- A skill never asks to read or report the value of a password or a token.
- Defensive angle: analysis of your own network or of a network you are authorised on.

The commands are the files `commands/<name>.md`. The team of sub agents lives in `src/kit.rs`:
after a change rewrite `agents/*.md` with `WOA_WRITE=1 cargo test`. The test capture
`tests/scenario.pcap` is regenerated with `python3 tests/make_scenario.py`.

## Licence of contributions

The project is distributed under the GNU General Public License, version 2 or later. By
sending a contribution you state that you have the right to do so and accept that it is
distributed under the same licence. Sign your commits with `git commit -s` (Developer
Certificate of Origin, <https://developercertificate.org>). Do not copy code from Wireshark
or other projects without stating its origin and licence.
