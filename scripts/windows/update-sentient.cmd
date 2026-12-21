@echo off
rem Pull the latest source and rebuild SENTIENT (needs Git, Node.js and Rust).
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0src\scripts\windows\build.ps1" -Pull
pause
