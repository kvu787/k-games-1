#Requires -Version 7

# Waits for Enter, after a failed build too, so that the console window stays
# open when HumanRun.cmd is double-clicked.

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

cargo run --quiet --release --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml')
$exitCode = $LASTEXITCODE
Write-Host ''
Read-Host 'Press Enter to close' | Out-Null
exit $exitCode
