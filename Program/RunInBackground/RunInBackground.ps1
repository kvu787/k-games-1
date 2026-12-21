#Requires -Version 7

# Runs RunInBackground.cs with RunLightly. Pass --help for its options.

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# Windows doesn't let RunInBackground.cs put the build and the program in the job
# of a RunLightly that it runs in.
if ($env:KGAMES_LIGHT_JOB) {
    Write-Error 'RunInBackground runs itself lightly, and not in another RunLightly job: run Program\RunInBackground\RunInBackground.ps1 directly, not through RunLightly.'
}

# PowerShell would take a bare -- for itself.
& (Join-Path $PSScriptRoot '..\RunLightly\RunLightly.ps1') dotnet run --file (Join-Path $PSScriptRoot 'RunInBackground.cs') '--' @args
exit $LASTEXITCODE
