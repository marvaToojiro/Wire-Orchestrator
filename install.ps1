# SPDX-License-Identifier: GPL-2.0-or-later
# Wire Orchestrator Agent — install (or remove) the Wireshark plugin for the current user (Windows).
#
#   .\install.ps1              installs into %APPDATA%\Wireshark\plugins\<major.minor>\ui (Wireshark 5) or \epan (4.6)
#   .\install.ps1 -Lua         installs the Lua bridge instead (no native plugin: a window beside Wireshark)
#   .\install.ps1 -Rimuovi     removes everything this script installs
#
# The plugin is two files built by `cmake --build build --config Release` (see docs/INSTALLAZIONE.md):
#   wire_orchestrator.dll                                  the plugin Wireshark loads
#   wire_orchestrator_ui\wire_orchestrator_ui.dll          the panel (Qt) with the Rust core
# and, when it was built (`cargo build --release`), the helper program an installed agent starts:
#   wire_orchestrator_ui\wire-orchestrator-agent.exe
# This script has not been run on a real Windows machine yet (see docs/VERIFICA.md).
param(
  [switch]$Rimuovi,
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
if (-not $tshark) { Write-Error "Wireshark non trovato: installa Wireshark 4.6 (https://www.wireshark.org) e riprova."; exit 1 }
$ver = (& $tshark.Source --version 2>$null | Select-Object -First 1)
if ($ver -match '(\d+)\.(\d+)') { $version = "$($Matches[1]).$($Matches[2])" } else { Write-Error "Versione di Wireshark non riconosciuta."; exit 1 }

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
  Write-Host "Rimosso da $Dest. Le impostazioni dell'agente restano in $env:APPDATA\Wire Orchestrator Agent."
  exit 0
}

if ($Lua) {
  if (-not $helper) { Write-Error "Il ponte Lua apre il programma di aiuto, che non è ancora compilato: esegui prima «cargo build --release»."; exit 1 }
  New-Item -ItemType Directory -Force $LuaDest | Out-Null
  Copy-Item (Join-Path $here "wireshark\wire_orchestrator.lua") $LuaDest -Force
  [IO.File]::WriteAllText((Join-Path $LuaDest "agent_path.txt"), $helper)  # UTF-8, no byte-order mark
  Write-Host "Ponte Lua installato in $LuaDest (programma di aiuto: $helper)."
  Write-Host "Riavvia Wireshark: Strumenti › Wire Orchestrator Agent apre l'agente in una finestra accanto."
  exit 0
}

$dll = Join-Path $BuildDir "wire_orchestrator.dll"
$ui = Join-Path $BuildDir "wire_orchestrator_ui\wire_orchestrator_ui.dll"
if (-not (Test-Path $dll) -or -not (Test-Path $ui)) {
  Write-Error "Plugin non ancora compilato: segui docs/INSTALLAZIONE.md (cargo build --release --no-default-features, poi cmake)."; exit 1
}
New-Item -ItemType Directory -Force (Join-Path $Dest "wire_orchestrator_ui") | Out-Null
Copy-Item $dll $Dest -Force
Copy-Item $ui (Join-Path $Dest "wire_orchestrator_ui") -Force
Write-Host "Installato in $Dest"
if ($helper) {
  Copy-Item $helper (Join-Path $Dest "wire_orchestrator_ui\wire-orchestrator-agent.exe") -Force
  Write-Host "Programma di aiuto copiato accanto al pannello (serve agli agenti installati: Claude Code, Codex, OpenCode, Gemini CLI)."
  Write-Host "Per collegare a Wireshark una sessione di un altro agente esegui quel programma con l'argomento: collega"
} else {
  Write-Host "Nota: il programma di aiuto non è compilato («cargo build --release»): gli agenti con chiave e i modelli sul computer funzionano, gli agenti installati no."
}
Write-Host "Riavvia Wireshark: il pannello «Assistente» compare a destra dei pacchetti (menu Wire Orchestrator Agent, Ctrl+J)."
if ($kind -eq "ui") { Write-Host "Con Wireshark $version il plugin è caricato solo dalla finestra di Wireshark (cartella «ui»): tshark non lo elenca." }
elseif ((& $tshark.Source -G plugins 2>&1) -match "wire_orchestrator") { Write-Host "tshark riconosce il plugin." }
else { Write-Warning "tshark non elenca il plugin (controlla la versione di Wireshark: il plugin è per la $version)." }
