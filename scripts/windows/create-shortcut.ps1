# Optional: put a "SENTIENT" shortcut on your desktop (and, with -StartMenu, in the Start menu).
# Nothing runs at startup and nothing outside your user profile is changed.
# Usage: powershell -ExecutionPolicy Bypass -File C:\SENTIENT\create-shortcut.ps1 [-StartMenu]
param([switch]$StartMenu)
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$target = Join-Path $root 'run-sentient.cmd'
if (-not (Test-Path $target)) { Write-Error "run-sentient.cmd not found next to this script"; exit 1 }
$shell = New-Object -ComObject WScript.Shell
$places = @([Environment]::GetFolderPath('Desktop'))
if ($StartMenu) { $places += (Join-Path ([Environment]::GetFolderPath('Programs')) '') }
foreach ($dir in $places) {
  $lnk = $shell.CreateShortcut((Join-Path $dir 'SENTIENT.lnk'))
  $lnk.TargetPath = $target
  $lnk.WorkingDirectory = $root
  $lnk.WindowStyle = 7   # start the console minimised
  $lnk.Description = 'Watch the town of SENTIENT'
  $lnk.IconLocation = "$env:SystemRoot\System32\imageres.dll,186"
  $lnk.Save()
  Write-Host "Created $(Join-Path $dir 'SENTIENT.lnk')"
}
Write-Host "Remove the shortcut by deleting SENTIENT.lnk; nothing else was changed."
