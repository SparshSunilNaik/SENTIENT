# Benchmark the simulation at several population sizes and record peak process memory.
param([int[]]$Populations = @(50, 100, 250, 500), [int]$Days = 3, [string]$Out = "")
$ErrorActionPreference = 'Stop'
$root = Split-Path (Resolve-Path (Join-Path $PSScriptRoot '..\..')) -Parent
$exe = Join-Path $root 'app\sentient.exe'
if (-not $Out) { $Out = Join-Path $root 'artifacts\bench.json' }
New-Item -ItemType Directory -Force (Split-Path $Out) | Out-Null
$results = @()
foreach ($p in $Populations) {
  $psi = New-Object System.Diagnostics.ProcessStartInfo
  $psi.FileName = $exe
  $psi.Arguments = "bench --population $p --days $Days --seed 1"
  $psi.RedirectStandardOutput = $true
  $psi.UseShellExecute = $false
  $proc = [System.Diagnostics.Process]::Start($psi)
  $peak = 0; $cpu = 0
  while (-not $proc.HasExited) {
    try { $proc.Refresh(); $peak = [Math]::Max($peak, $proc.PeakWorkingSet64); $cpu = $proc.TotalProcessorTime.TotalSeconds } catch {}
    Start-Sleep -Milliseconds 100
  }
  $json = $proc.StandardOutput.ReadToEnd() | ConvertFrom-Json
  # Prefer the process's own measurement (exact peak); fall back to sampling.
  $json | Add-Member peakWorkingSetMB ($(if ($json.peakMemoryMB) { $json.peakMemoryMB } else { [Math]::Round($peak / 1MB, 1) }))
  $results += $json
  Write-Host ("{0,4} residents: {1,8:N0} ticks/s, {2,6:N1} virtual days/min, tick {3,6:N0} us (worst {4,7:N0}), save {5,5:N0} ms, load {6,5:N0} ms, snapshot {7,6:N1} MB, peak RAM {8,6:N1} MB" -f $p, $json.ticksPerSecond, $json.virtualDaysPerRealMinute, $json.meanTickMicros, $json.worstTickMicros, $json.saveMs, $json.loadMs, ($json.snapshotJsonBytes / 1MB), $json.peakWorkingSetMB)
}
$cpuInfo = (Get-CimInstance Win32_Processor).Name
@{ machine = $cpuInfo; days = $Days; date = (Get-Date -Format o); results = $results } | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 $Out
Write-Host "Saved $Out"
