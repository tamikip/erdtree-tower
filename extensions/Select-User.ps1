$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms

function Pick-Folder([string]$label, [string]$initial) {
    $dialog = New-Object System.Windows.Forms.FolderBrowserDialog
    $dialog.Description = $label
    $dialog.ShowNewFolderButton = $false
    if ($initial -and (Test-Path -LiteralPath $initial -PathType Container)) {
        $dialog.SelectedPath = $initial
    }
    try {
        if ($dialog.ShowDialog() -ne [System.Windows.Forms.DialogResult]::OK) { throw '已取消操作' }
        return $dialog.SelectedPath
    } finally {
        $dialog.Dispose()
    }
}

Write-Host '============================================' -ForegroundColor Yellow
Write-Host '  黄金树爬塔 · 拓展包一键导入工具（零依赖版）' -ForegroundColor Yellow
Write-Host '============================================' -ForegroundColor Yellow
Write-Host '  1. 导入 法魂 (The Convergence v3.0.4.1，原版即可，已内置简中汉化)'
Write-Host '     原版下载: https://www.nexusmods.com/eldenring/mods/3419' -ForegroundColor DarkGray
Write-Host '  2. 导入 剑心修罗 (SHS v0.4.6)'
Write-Host '     作者发布: https://www.bilibili.com/video/BV1CxqBBzEGF/' -ForegroundColor DarkGray
Write-Host '  3. 合并 法魂 + 剑心修罗 (需先完成 1 和 2)'
Write-Host ''
$choice = (Read-Host '请输入数字 [1 / 2 / 3]').Trim()

$tower = Split-Path -Parent $PSScriptRoot
switch ($choice) {
    '1' {
        $src = Pick-Folder '请选择「法魂 (The Convergence)」原 Mod 的 mod 目录（含 regulation.bin）' ''
        & (Join-Path $PSScriptRoot 'Convert-User.ps1') -Pack convergence -Source $src -Tower $tower
    }
    '2' {
        $src = Pick-Folder '请选择「剑心修罗」原 Mod 的 SHS 目录（含 regulation.bin，旁有 dll 目录）' ''
        & (Join-Path $PSScriptRoot 'Convert-User.ps1') -Pack shs -Source $src -Tower $tower
    }
    '3' {
        & (Join-Path $PSScriptRoot 'Combine-User.ps1') -Pack convergence-shs -Tower $tower
    }
    default {
        throw '请输入有效选项：1、2 或 3'
    }
}
Write-Host ''
Write-Host '全部完成！重新打开启动器「拓展包」页面即可勾选启用。' -ForegroundColor Green
