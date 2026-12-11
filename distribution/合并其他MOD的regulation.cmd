@echo off
chcp 65001 >nul
setlocal
echo ========================================================
echo   黄金树爬塔 - 合并其他 MOD 的 regulation.bin
echo ========================================================
echo 用法：把其他 MOD 的 regulation.bin 拖到本文件上。
echo 两边改了同一处时保留爬塔的数值；结果放在 regulation-merge 文件夹，不改游戏文件和爬塔文件。
echo.
if "%~1"=="" (
    echo 没有拖入文件。
) else (
    "%~dp0tools\regulation-merge\Tower.RegulationMerge.exe" "%~1"
)
echo.
pause
