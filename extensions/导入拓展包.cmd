@echo off
chcp 65001 >nul
cd /d "%~dp0"
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Select-User.ps1"
if errorlevel 1 (
    echo.
    echo 转换未完成，请查看上方提示信息。
)
pause
