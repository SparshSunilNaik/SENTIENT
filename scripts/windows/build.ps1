# Build SENTIENT on Windows and install the binary + launchers into the workspace root.
# Layout:  <root>\src (git checkout)  <root>\app\sentient.exe  <root>\data  <root>\run-sentient.cmd
param([switch]$Pull, [switch]$SkipWeb)
$ErrorActionPreference = 'Stop'
$src = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$root = Split-Path $src -Parent
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
Set-Location $src
if ($Pull) { git pull --ff-only }
if (-not $SkipWeb) {
  Push-Location web
  if (-not (Test-Path node_modules)) { npm ci --no-audit --no-fund } else { npm ci --no-audit --no-fund --prefer-offline }
  npm run build
  Pop-Location
}
cargo build --release
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
New-Item -ItemType Directory -Force (Join-Path $root 'app') | Out-Null
$running = $false
try { Invoke-RestMethod -TimeoutSec 2 http://127.0.0.1:7878/api/health | Out-Null; $running = $true } catch {}
if ($running) {
  Write-Host 'Stopping the running SENTIENT so it can be updated (the town is saved first)...'
  try { Invoke-RestMethod -Method Post http://127.0.0.1:7878/api/shutdown | Out-Null } catch {}
  Start-Sleep -Seconds 3
}
Copy-Item -Force target\release\sentient.exe (Join-Path $root 'app\sentient.exe')
foreach ($f in 'run-sentient.cmd', 'stop-sentient.cmd', 'update-sentient.cmd', 'open-sentient.ps1', 'create-shortcut.ps1') {
  Copy-Item -Force (Join-Path $src "scripts\windows\$f") (Join-Path $root $f)
}
Write-Host "SENTIENT built and installed to $root\app. Start it with $root\run-sentient.cmd"
