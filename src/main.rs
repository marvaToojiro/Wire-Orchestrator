// SPDX-License-Identifier: GPL-2.0-or-later
//! The helper program of Wire Orchestrator Agent: the agent's MCP tool server for installed
//! agents (`mcp`), the agent check from the terminal (`prova-agente`), and a stand-alone
//! preview window of the panel (also `--screenshot`). The agent's real home is the Wireshark
//! plugin (wireshark-plugin/), whose panel lives inside Wireshark's window.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    wire_orchestrator_core::window::main()
}
