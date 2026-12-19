@echo off
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0training\erte-convergence-shs\Start-Training.ps1"
if errorlevel 1 pause
