@echo off
rem SENTIENT launcher: starts the local simulation server and opens the town in its own window.
rem Everything stays on this computer (127.0.0.1). Press Ctrl+C here, or close this window, to save and quit.
title SENTIENT
cd /d "%~dp0"
set PORT=7878
powershell -NoProfile -Command "try { Invoke-RestMethod -TimeoutSec 2 http://127.0.0.1:%PORT%/api/health | Out-Null; exit 0 } catch { exit 1 }"
if %errorlevel%==0 (
  echo SENTIENT is already running. Opening it.
  powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0open-sentient.ps1" -Port %PORT%
  exit /b 0
)
if not exist "%~dp0app\sentient.exe" (
  echo SENTIENT has not been built yet. Run update-sentient.cmd first.
  pause
  exit /b 1
)
echo Starting SENTIENT. Your town will open in its own window in a moment.
echo Keep this window open while you watch. Press Ctrl+C here to save and quit.
start "" /b powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File "%~dp0open-sentient.ps1" -Port %PORT%
"%~dp0app\sentient.exe" serve --data "%~dp0data" --port %PORT% %*
if errorlevel 1 pause
