// SPDX-License-Identifier: GPL-2.0-or-later
//! Wire Orchestrator Agent's core: the orchestrator's engines (the in-app loop over HTTP, or an
//! installed agent over ACP), its tools on Wireshark's tshark, its kit (team, skills, commands),
//! the panel's state machine, and the C interface the Wireshark plugin uses (`ffi`).
//!
//! With the `window` feature the crate also holds the stand-alone preview window (egui), used
//! by the helper program (`main.rs`) for `--screenshot` and when Wireshark isn't there.

#![recursion_limit = "512"]

pub mod acp;
pub mod api;
pub mod bridge;
pub mod capture;
pub mod check;
pub mod connect;
pub mod commands;
pub mod dock;
pub mod engine;
pub mod ffi;
pub mod keys;
pub mod kit;
pub mod lang;
pub mod redact;
pub mod state;
pub mod tools;
pub mod tshark;

#[cfg(feature = "window")]
pub mod chat;
#[cfg(feature = "window")]
pub mod line;
#[cfg(feature = "window")]
pub mod prefs;
#[cfg(feature = "window")]
pub mod style;
#[cfg(feature = "window")]
pub mod widgets;
#[cfg(feature = "window")]
pub mod window;
#[cfg(feature = "window")]
pub mod work;

#[cfg(feature = "window")]
pub use window::{App, pick_file, pick_save, reveal};

/// Show a folder in the system's file manager (used by the core's log reveal too).
#[cfg(not(feature = "window"))]
pub fn reveal(path: &std::path::Path) {
    let _ = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(path).spawn()
    } else if cfg!(windows) {
        std::process::Command::new("explorer").arg(path).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(path).spawn()
    };
}
