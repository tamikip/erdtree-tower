@echo off
cd /d "%~dp0"
pwsh.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Select.ps1"
if errorlevel 1 echo Conversion failed. Check PowerShell 7 and the messages above.
pause
