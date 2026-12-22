@echo off
setlocal
set "PSModulePath=%SystemRoot%\System32\WindowsPowerShell\v1.0\Modules;%PSModulePath%"
cd /d "%~dp0" || exit /b 1
set "check="
if /i "%~1"=="-CheckOnly" set "check=-CheckOnly"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File ".\Start-Trial.ps1" -Mode Coop %check%
set "rc=%errorlevel%"
if not "%rc%"=="0" if not defined check pause
exit /b %rc%
