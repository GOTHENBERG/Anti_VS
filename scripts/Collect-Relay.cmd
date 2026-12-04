@echo off
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0Run-NetworkTrial.ps1" -RelayOnly
pause
