@echo off
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\syncthing.ps1" -Mode Open %*
exit /b %ERRORLEVEL%
