@echo off
rem Ask a running SENTIENT server to save the town and shut down.
powershell -NoProfile -Command "try { Invoke-RestMethod -Method Post -TimeoutSec 10 http://127.0.0.1:7878/api/shutdown | Out-Null; 'SENTIENT saved the town and is shutting down.' } catch { 'SENTIENT is not running.' }"
