@echo off
rem SENTIENT launcher: starts the local simulation server and opens the town in your browser.
rem Everything stays on this computer (127.0.0.1). Close this window or press Ctrl+C to save and quit.
title SENTIENT
cd /d "%~dp0"
set PORT=7878
powershell -NoProfile -Command "try { Invoke-RestMethod -TimeoutSec 2 http://127.0.0.1:%PORT%/api/health | Out-Null; exit 0 } catch { exit 1 }"
if %errorlevel%==0 (
  echo SENTIENT is already running. Opening it in your browser.
  start "" http://127.0.0.1:%PORT%/
  exit /b 0
)
if not exist "%~dp0app\sentient.exe" (
  echo SENTIENT has not been built yet. Run update-sentient.cmd first.
  pause
  exit /b 1
)
echo Starting SENTIENT. Your town will open in the browser in a moment.
echo Keep this window open while you watch. Press Ctrl+C here to save and quit.
"%~dp0app\sentient.exe" serve --data "%~dp0data" --port %PORT% --open %*
if errorlevel 1 pause
