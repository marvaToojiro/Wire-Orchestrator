// SPDX-License-Identifier: GPL-2.0-or-later
//! Embeds the kit's files in the core: every `skills/<name>/SKILL.md` and `commands/<name>.md`
//! of the repository becomes an entry of `SKILL_FILES` / `COMMAND_FILES` (see src/kit.rs), so
//! the same files serve the panel inside Wireshark, the MCP server and any agent that loads the
//! repository as a plugin.

use std::path::{Path, PathBuf};

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let mut out = String::new();
    for (name, dir, nested) in [("SKILL_FILES", "skills", true), ("COMMAND_FILES", "commands", false)] {
        println!("cargo:rerun-if-changed={dir}");
        let mut items: Vec<(String, PathBuf)> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(root.join(dir)) {
            for e in entries.flatten() {
                let p = e.path();
                let item = if nested {
                    p.file_name().and_then(|n| n.to_str()).map(|n| (n.to_owned(), p.join("SKILL.md")))
                } else if p.extension().and_then(|x| x.to_str()) == Some("md") {
                    p.file_stem().and_then(|n| n.to_str()).map(|n| (n.to_owned(), p.clone()))
                } else {
                    None
                };
                if let Some((n, file)) = item {
                    if file.is_file() {
                        println!("cargo:rerun-if-changed={}", file.display());
                        items.push((n, file));
                    }
                }
            }
        }
        items.sort();
        out.push_str(&format!("pub const {name}: &[(&str, &str)] = &[\n"));
        for (n, file) in items {
            out.push_str(&format!("    ({n:?}, include_str!({:?})),\n", file.display().to_string()));
        }
        out.push_str("];\n");
    }
    let dest = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("kit_files.rs");
    std::fs::write(dest, out).expect("kit_files.rs");
}
