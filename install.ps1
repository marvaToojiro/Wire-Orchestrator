# SPDX-License-Identifier: GPL-2.0-or-later
# Wire Orchestrator Agent — install (or remove) the Wireshark plugin for the current user (Windows).
#
#   .\install.ps1              installs into %APPDATA%\Wireshark\plugins\<major.minor>\ui (Wireshark 5) or \epan (4.6)
#   .\install.ps1 -Lua         installs the Lua bridge instead (no native plugin: a window beside Wireshark)
#   .\install.ps1 -Remove      removes everything this script installs (also: -Rimuovi)
#
# The plugin is two files built by `cmake --build build --config Release` (see docs/INSTALL.md):
#   wire_orchestrator.dll                                  the plugin Wireshark loads
#   wire_orchestrator_ui\wire_orchestrator_ui.dll          the panel (Qt) with the Rust core
# and, when it was built (`cargo build --release`), the helper program an installed agent starts:
#   wire_orchestrator_ui\wire-orchestrator-agent.exe
# This script has not been run on a real Windows machine yet (see docs/VERIFICATION.md).
param(
  [Alias("Remove")][switch]$Rimuovi,
  [switch]$Lua,
  [string]$Dest = "",
  [string]$BuildDir = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
if (-not $BuildDir) { $BuildDir = Join-Path $here "build\Release" }
if (-not (Test-Path (Join-Path $BuildDir "wire_orchestrator.dll"))) { $BuildDir = Join-Path $here "build" }

$tshark = Get-Command tshark -ErrorAction SilentlyContinue
if (-not $tshark) {
  foreach ($c in @("$env:ProgramFiles\Wireshark\tshark.exe", "${env:ProgramFiles(x86)}\Wireshark\tshark.exe")) {
    if (Test-Path $c) { $tshark = Get-Item $c; break }
  }
}
if (-not $tshark) { Write-Error "Wireshark not found: install Wireshark 4.6 or 5.0 (https://www.wireshark.org) and try again."; exit 1 }
$ver = (& $tshark.Source --version 2>$null | Select-Object -First 1)
if ($ver -match '(\d+)\.(\d+)') { $version = "$($Matches[1]).$($Matches[2])" } else { Write-Error "Wireshark version not recognised."; exit 1 }

# Wireshark 5 loads this plugin as a "UI" plugin (folder ui, the GUI only); 4.6 as an "epan" plugin.
$kind = if ([int]$Matches[1] -ge 5) { "ui" } else { "epan" }
if (-not $Dest) { $Dest = Join-Path $env:APPDATA "Wireshark\plugins\$version\$kind" }
# Lua plugins live two folders up (…\plugins), whatever the Wireshark series.
$LuaDest = Split-Path -Parent (Split-Path -Parent $Dest)
$helper = ""
foreach ($c in @((Join-Path $BuildDir "wire_orchestrator_ui\wire-orchestrator-agent.exe"), (Join-Path $here "target\release\wire-orchestrator-agent.exe"), (Join-Path $here "wire-orchestrator-agent.exe"))) {
  if (Test-Path $c) { $helper = $c; break }
}

if ($Rimuovi) {
  Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $Dest "wire_orchestrator.dll")
  Remove-Item -Force -Recurse -ErrorAction SilentlyContinue (Join-Path $Dest "wire_orchestrator_ui")
  Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $LuaDest "wire_orchestrator.lua"), (Join-Path $LuaDest "agent_path.txt")
  Write-Host "Removed from $Dest. The agent's settings stay in $env:APPDATA\Wire Orchestrator Agent."
  exit 0
}

if ($Lua) {
  if (-not $helper) { Write-Error "The Lua bridge opens the helper program, which is not built yet: run «cargo build --release» first."; exit 1 }
  New-Item -ItemType Directory -Force $LuaDest | Out-Null
  Copy-Item (Join-Path $here "wireshark\wire_orchestrator.lua") $LuaDest -Force
  [IO.File]::WriteAllText((Join-Path $LuaDest "agent_path.txt"), $helper)  # UTF-8, no byte-order mark
  Write-Host "Lua bridge installed in $LuaDest (helper program: $helper)."
  Write-Host "Restart Wireshark: Tools › Wire Orchestrator Agent opens the agent in a window beside it."
  exit 0
}

$dll = Join-Path $BuildDir "wire_orchestrator.dll"
$ui = Join-Path $BuildDir "wire_orchestrator_ui\wire_orchestrator_ui.dll"
if (-not (Test-Path $dll) -or -not (Test-Path $ui)) {
  Write-Error "Plugin not built yet: follow docs/INSTALL.md (cargo build --release --no-default-features, then cmake)."; exit 1
}
New-Item -ItemType Directory -Force (Join-Path $Dest "wire_orchestrator_ui") | Out-Null
Copy-Item $dll $Dest -Force
Copy-Item $ui (Join-Path $Dest "wire_orchestrator_ui") -Force
Write-Host "Installed in $Dest"
if ($helper) {
  Copy-Item $helper (Join-Path $Dest "wire_orchestrator_ui\wire-orchestrator-agent.exe") -Force
  Write-Host "Helper program copied beside the panel (the installed agents need it: Claude Code, Codex, OpenCode, Gemini CLI)."
  Write-Host "To connect another agent's session to Wireshark run that program with the argument: connect"
} else {
  Write-Host "Note: the helper program is not built («cargo build --release»): agents with a key and models on this computer work, installed agents do not."
}
Write-Host "Restart Wireshark: the «Assistant» panel appears to the right of the packets (menu Wire Orchestrator Agent, Ctrl+J)."
if ($kind -eq "ui") { Write-Host "With Wireshark $version the plugin is loaded only by Wireshark's window (folder «ui»): tshark does not list it." }
elseif ((& $tshark.Source -G plugins 2>&1) -match "wire_orchestrator") { Write-Host "tshark recognises the plugin." }
else { Write-Warning "tshark does not list the plugin (check the Wireshark version: the plugin is for $version)." }
