# Third-party components

Wire Orchestrator Agent is distributed under the GNU General Public License, version 2 or later
(`LICENSE`). This file lists what does not belong to the authors and under which licence it
enters the programs.

## Wireshark

The plugin (`wire_orchestrator.so` and `wire_orchestrator_ui`) is built with Wireshark's
headers and is loaded into its process. Wireshark is distributed under the
GPL-2.0-or-later licence; for this reason the plugin is too. No Wireshark file is copied into
this repository nor into the built packages.

## Qt

The panel uses Qt 6 (LGPL-3.0), linking dynamically to the Qt libraries already present inside
Wireshark. Qt is not redistributed.

## Fonts

| Font | Where | Licence |
|---|---|---|
| IBM Plex Sans, IBM Plex Mono | inside the panel and the helper program | SIL OFL 1.1 (`assets/fonts/OFL-IBMPlex.txt`) |
| Figtree | inside the helper program | SIL OFL 1.1 (`assets/fonts/OFL-Figtree.txt`) |
| JetBrains Mono | inside the helper program | SIL OFL 1.1 (`assets/fonts/OFL-JetBrainsMono.txt`) |

## Rust libraries

Inside the plugin (core built with `--no-default-features`): `serde`, `serde_core`,
`serde_json`, `itoa`, `memchr`, `zmij` and, at build time only, `serde_derive`, `syn`, `quote`,
`proc-macro2`, `unicode-ident`. All of them offer the MIT licence (or Unlicense), compatible
with the GPL version 2.

Inside the helper program (`wire-orchestrator-agent`, which does not link to Wireshark): egui,
eframe and their dependencies, about 300 packages. Almost all are «MIT OR Apache-2.0»; some
are Apache-2.0 only, which is compatible with the GPL version 3 but not with version 2 alone:
the built helper program is therefore redistributed under the GPL version 3 or later.
The full list with the versions is obtained with `cargo metadata` or `cargo license`.
The other licences found among those packages, all permissive: BSD-2-Clause and BSD-3-Clause
(`arrayref`, `tiny-skia`), ISC (`libloading`), Zlib (`foldhash`, `slotmap`, `zlib-rs`), BSL-1.0
(`clipboard-win`, `error-code`, on Windows only), Unicode-3.0 (`unicode-ident`). egui's default
fonts (`epaint_default_fonts`) have the SIL OFL 1.1 and Ubuntu Font Licence 1.0 licences. No
package has a licence that forbids redistribution or limits it to non-commercial use.

## Trademarks

Wireshark is a registered trademark of its owner; this project is independent, is not
affiliated with the Wireshark project nor with the Wireshark Foundation, is not endorsed by
them and does not use their logo. The screenshots in `.github/assets/` show Wireshark's window
only to document the plugin.
