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
Write-Host '  法魂与黑暗之魂3已并入主包。这里只需导入剑心修罗 v0.4.6 / v0.5。'
Write-Host '  https://www.bilibili.com/video/BV1CxqBBzEGF/' -ForegroundColor DarkGray
$tower = Split-Path -Parent $PSScriptRoot
$src = Pick-Folder '请选择「剑心修罗」原 Mod 的 SHS 目录（含 regulation.bin，旁有 dll 目录）' ''
& (Join-Path $PSScriptRoot 'Convert-User.ps1') -Pack shs -Source $src -Tower $tower
Write-Host '导入完成，请在启动器「拓展包」页面启用剑心修罗。' -ForegroundColor Green
