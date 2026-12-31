param(
    [Parameter(Mandatory)][string]$Tower,
    [ValidateSet('erte-convergence','erte-convergence-shs')][string]$Pack,
    [ValidateSet('base','erte','convergence','shs','erte-shs','convergence-shs','auto')][string]$Previous='auto',
    [ValidateSet('Steam','OnlineFix')][string]$Network
)
$ErrorActionPreference = 'Stop'
Import-Module "$PSHOME\Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1"
if (Get-Process eldenring -ErrorAction SilentlyContinue) { throw '请退出游戏后迁移存档。' }
$shura = $Pack -match 'shs$'
if ($Previous -ne 'auto' -and ($Previous -match 'shs$') -ne $shura) { throw '剑心修罗与主包的角色档独立，无法跨版本导入。' }
$codes = @{erte='e';convergence='c';shs='s';'erte-convergence'='ec';'erte-shs'='es';'convergence-shs'='cs';'erte-convergence-shs'='ecs'}
$fix = $Network -eq 'OnlineFix'
$prefix = if ($fix) {'ertfx'} else {'ertmp'}
$to = $prefix + $codes[$Pack]
$root = Join-Path $env:APPDATA 'EldenRing'
if (!(Test-Path -LiteralPath $root)) { return }
$profiles = if ($Previous -ne 'auto') { $Previous } elseif ($shura) { 'shs','erte-shs','convergence-shs' } else { 'base','erte','convergence' }
$files = @()
$backup = $false
foreach ($dir in Get-ChildItem -LiteralPath $root -Directory) {
    $target = Join-Path $dir.FullName "ER0000.$to"
    if ([IO.File]::Exists($target)) { return }
    if ([IO.File]::Exists("$target.bak")) { $backup = $true }
    foreach ($profileId in $profiles) {
        $from = if ($profileId -ne 'base') { $prefix + $codes[$profileId] } elseif ($fix) { 'ertowerfix' } else { 'ertowercoop' }
        $source = Join-Path $dir.FullName "ER0000.$from"
        if ([IO.File]::Exists($source)) { $files += [pscustomobject]@{Src=$source;Dst=$target;Profile=$profileId} }
    }
}
if ($backup) { throw '主包已有备份档，请先恢复，未覆盖任何文件。' }
if (!$files.Count) { return }
$new = Join-Path $Tower "expansions\$Pack"
$runtime = if ($fix) {'seamless-entry\onlinefix-runtime'} else {'seamless-entry\runtime'}
$dst = Join-Path $new $runtime
foreach ($slot in 1..10) {
    $outDir = if ($slot -eq 1) {$dst} else {Join-Path $dst "journey-slots\$slot"}
    if ((Test-Path -LiteralPath $outDir) -and (Get-ChildItem -LiteralPath $outDir -Filter 'tower-*' -File | Where-Object Name -Match '^tower--?\d+-')) { throw '主包已有旅程进度，未覆盖任何文件。' }
}
if ($Previous -eq 'auto') {
    if ($files.Count -gt 1) { throw [IO.InvalidDataException]::new('检测到多个旧存档，无法自动确定要继承的进度。') }
    $Previous = $files[0].Profile
}
$old = if ($Previous -eq 'base') {$Tower} else {Join-Path $Tower "expansions\$Previous"}
if ($Previous -in 'erte','convergence') {
    # Reinstallation moves the retained catalogs and progress together.
    function Test-JourneyFiles($dir) {
        $base = Join-Path $dir $runtime
        foreach ($slot in 1..10) {
            $path = if ($slot -eq 1) { $base } else { Join-Path $base "journey-slots\$slot" }
            if ([IO.Directory]::Exists($path) -and (Get-ChildItem -LiteralPath $path -File -Filter 'tower-*' | Where-Object Name -Match '^tower--?\d+-\d+\.')) { return $true }
        }
        return $false
    }
    if (!(Test-JourneyFiles $old)) {
        $retained = @(Get-ChildItem -LiteralPath "$Tower\expansions" -Directory -Filter "$Previous.backup-*" | Where-Object {
            $_.Name -match "^$Previous\.backup-\d{8}-\d{6}$" -and !($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -and
                [IO.File]::Exists("$($_.FullName)\.tower-pruned") -and (Test-JourneyFiles $_.FullName)
        })
        if ($retained.Count -gt 1) { throw [IO.InvalidDataException]::new("发现多份 $Previous 旧进度，无法自动选择。") }
        if ($retained.Count -eq 1) { $old = $retained[0].FullName }
    }
}
$src = Join-Path $old $runtime
if ($Previous -ne 'base' -and (![IO.File]::Exists("$old\pack.id") -or [IO.File]::ReadAllText("$old\pack.id").Trim() -ne $Previous)) {
    throw [IO.InvalidDataException]::new("缺少旧版 $Previous 的编号表，无法核对存档。")
}
foreach ($line in [IO.File]::ReadLines("$new\remaps.tsv")) {
    $v = $line.Split([char]9)
    if ($v.Length -lt 4) { throw '无法核对重排表，原档已保留。' }
    if ($v[0] -in $Previous.Split('-') -and $v[1] -match '^(EquipParam.*|Magic)$' -and $v[2] -ne $v[3]) { throw [IO.InvalidDataException]::new("旧档 $Previous 的 $($v[1]) 编号 $($v[2]) 已重排。") }
}
foreach ($name in 'reward-catalog.txt','affix-catalog.txt','affix-v2-catalog.txt','spell-affix-catalog.txt','talisman-catalog.txt','shop-catalog.txt','armor-prefix-rows.tsv') {
    $table = [Collections.Generic.HashSet[string]]::new([IO.File]::ReadAllLines("$new\scene-assets\$name"),[StringComparer]::Ordinal)
    if (![IO.File]::Exists("$old\scene-assets\$name")) { throw [IO.InvalidDataException]::new("旧版 $Previous 缺少 $name，无法核对存档。") }
    $rows = [IO.File]::ReadAllLines("$old\scene-assets\$name")
    if (!$rows.Length -or !$table.IsSupersetOf($rows)) { throw [IO.InvalidDataException]::new("旧档 $Previous 与主包的 $name 不兼容。") }
}
foreach ($slot in 1..10) {
    $inDir = if ($slot -eq 1) {$src} else {Join-Path $src "journey-slots\$slot"}
    $outDir = if ($slot -eq 1) {$dst} else {Join-Path $dst "journey-slots\$slot"}
    if (!(Test-Path -LiteralPath $inDir)) { continue }
    foreach ($item in Get-ChildItem -LiteralPath $inDir -File -Filter 'tower-*') {
        if ($item.Name -notmatch '^tower--?\d+-\d+\.' -or $item.Extension -in '.lock','.tmp','.reconnect-tmp') { continue }
        if ($item.Extension -in '.reconnect','.party-award') { throw [IO.InvalidDataException]::new('旧存档有待领取的联机奖励或未完成的重连，无法自动导入。') }
        $files += [pscustomobject]@{Src=$item.FullName;Dst=(Join-Path $outDir $item.Name)}
    }
}
[IO.Directory]::CreateDirectory($dst) | Out-Null
$pending = @()
$done = @()
try {
    foreach ($file in $files) {
        [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file.Dst)) | Out-Null
        $tmp = $file.Dst + '.import-' + [guid]::NewGuid().ToString('N')
        $pending += [pscustomobject]@{Tmp=$tmp;Dst=$file.Dst}
        [IO.File]::Copy($file.Src,$tmp,$false)
        if ((Get-FileHash -LiteralPath $tmp).Hash -ne (Get-FileHash -LiteralPath $file.Src).Hash) { throw '存档副本校验失败' }
    }
    [array]::Reverse($pending)
    foreach ($file in $pending) {
        [IO.File]::Move($file.Tmp,$file.Dst)
        $done += $file.Dst
    }
    Write-Output "Main save copied: $Previous -> $Pack ($Network), $($done.Count) files"
} catch {
    foreach ($path in $done) { [IO.File]::Delete($path) }
    throw
} finally {
    foreach ($file in $pending) { [IO.File]::Delete($file.Tmp) }
}
