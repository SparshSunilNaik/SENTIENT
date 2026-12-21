# Wait for the local server, then open SENTIENT in its own window.
# Uses Microsoft Edge in app mode with GPU acceleration disabled (the laptop's discrete
# GPU is unreliable); falls back to the default browser. Set SENTIENT_BROWSER=default to
# always use the default browser instead.
param([int]$Port = 7878)
$root = Split-Path $PSScriptRoot -Parent
if (Test-Path (Join-Path $PSScriptRoot 'app')) { $root = $PSScriptRoot }
$url = "http://127.0.0.1:$Port/"
for ($i = 0; $i -lt 60; $i++) {
  try { Invoke-RestMethod -TimeoutSec 1 ($url + 'api/health') | Out-Null; break } catch { Start-Sleep -Milliseconds 500 }
}
$edge = @("${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe", "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if ($edge -and $env:SENTIENT_BROWSER -ne 'default') {
  $profile = Join-Path $root 'browser-profile'
  Start-Process $edge -ArgumentList "--app=$url", "--user-data-dir=`"$profile`"", '--disable-gpu', '--window-size=1600,950', '--no-first-run', '--no-default-browser-check'
} else {
  Start-Process $url
}
