# Assemble the portable Windows release archive from a built sentient.exe.
# Usage: powershell -ExecutionPolicy Bypass -File scripts\windows\package-release.ps1 -Exe path\to\sentient.exe -Version 1.0.0 -Out path\to\dir
param([Parameter(Mandatory)] [string]$Exe, [Parameter(Mandatory)] [string]$Version, [Parameter(Mandatory)] [string]$Out)
$ErrorActionPreference = 'Stop'
$src = Split-Path -Parent $MyInvocation.MyCommand.Path
$name = "SENTIENT-$Version-windows-x64"
$stage = Join-Path $Out $name
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force (Join-Path $stage 'app') | Out-Null
Copy-Item $Exe (Join-Path $stage 'app\sentient.exe')
foreach ($f in 'run-sentient.cmd', 'stop-sentient.cmd', 'open-sentient.ps1', 'create-shortcut.ps1') { Copy-Item (Join-Path $src $f) $stage }
Copy-Item (Join-Path $src '..\..\THIRD_PARTY_NOTICES.md') $stage
@"
SENTIENT $Version for Windows (x64)
===================================

An offline artificial society: an isometric town whose residents live, work, love,
gossip, grow old and write their own history. No internet, GPU or language model needed.

Start:   double-click run-sentient.cmd
         The town opens in its own Microsoft Edge window at http://127.0.0.1:7878
         (any modern browser pointed at that address works too).
Stop:    press Ctrl+C in the console window, close it, or run stop-sentient.cmd.
         The town is saved first and continues where it left off next time.
Data:    your towns are stored in the data\ folder next to this file. Back it up by
         copying it while SENTIENT is stopped.
Shortcut (optional): powershell -ExecutionPolicy Bypass -File create-shortcut.ps1

Requirements: 64-bit Windows 10 or 11 and Microsoft Edge (or another modern browser).
Nothing is installed, nothing starts with Windows, and the server only listens on
this computer (127.0.0.1).

Third-party software and fonts: see THIRD_PARTY_NOTICES.md.
Documentation: https://github.com/SparshSunilNaik/SENTIENT
"@ | Set-Content -Encoding UTF8 (Join-Path $stage 'README.txt')
$zip = Join-Path $Out "$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
# tar.exe (bsdtar, built into Windows 10 1803 and later) writes standard ZIP paths with '/';
# Compress-Archive in Windows PowerShell 5.1 writes '\', which other systems mis-extract.
& tar.exe -a -c -f $zip -C $Out $name
if ($LASTEXITCODE -ne 0) { throw "tar.exe failed with exit code $LASTEXITCODE" }
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$zip.sha256", "$hash  $name.zip`n")
Write-Host "Created $zip"
Write-Host "SHA-256 $hash"
