# Wire Orchestrator Agent — install (or remove) the Wireshark plugin for the current user (Windows).
#
#   .\install.ps1              installs into %APPDATA%\Wireshark\plugins\<major.minor>\epan
#   .\install.ps1 -Rimuovi     removes it from there
#
# The plugin is two files built by `cmake --build build --config Release` (see docs/INSTALLAZIONE.md):
#   wire_orchestrator.dll                                  the plugin Wireshark loads
#   wire_orchestrator_ui\wire_orchestrator_ui.dll          the panel (Qt) with the Rust core
param(
  [switch]$Rimuovi,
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

if (-not $Dest) { $Dest = Join-Path $env:APPDATA "Wireshark\plugins\$version\epan" }

if ($Rimuovi) {
  Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $Dest "wire_orchestrator.dll")
  Remove-Item -Force -Recurse -ErrorAction SilentlyContinue (Join-Path $Dest "wire_orchestrator_ui")
  Write-Host "Rimosso da $Dest. Le impostazioni dell'agente restano in $env:APPDATA\Wire Orchestrator Agent."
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
Write-Host "Riavvia Wireshark: il pannello «Assistente» compare a destra dei pacchetti (menu Wire Orchestrator Agent, Ctrl+J)."
if ((& $tshark.Source -G plugins 2>&1) -match "wire_orchestrator") { Write-Host "tshark riconosce il plugin." }
else { Write-Warning "tshark non elenca il plugin (controlla la versione di Wireshark: il plugin è per la $version)." }
