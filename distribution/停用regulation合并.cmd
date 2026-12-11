@echo off
chcp 65001 >nul
"%~dp0tools\regulation-merge\Tower.RegulationMerge.exe" --disable
echo.
pause
