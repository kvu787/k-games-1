#Requires -Version 7

# Runs a command so that it doesn't disturb someone who's using the computer. See
# README.md.

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($args.Count -eq 0) {
    Write-Error 'Name a command to run, like: Program\RunLightly\RunLightly.ps1 cargo test --workspace'
}

# pwsh's command line would read arguments like -name:value and -- as its own, so
# they go to RunLightlyInJob.ps1 serialized, with PowerShell's marks on the ones
# written as parameters.
$serialized = [System.Text.Encoding]::UTF8.GetBytes([System.Management.Automation.PSSerializer]::Serialize($args, 4))
$compressed = [System.IO.MemoryStream]::new()
$gzip = [System.IO.Compression.GZipStream]::new($compressed, [System.IO.Compression.CompressionLevel]::Optimal)
$gzip.Write($serialized, 0, $serialized.Length)
$gzip.Dispose()
& pwsh -NoProfile -File (Join-Path $PSScriptRoot 'RunLightlyInJob.ps1') ([Convert]::ToBase64String($compressed.ToArray()))
exit $LASTEXITCODE
