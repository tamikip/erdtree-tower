param(
    [Parameter(Mandatory)][string]$Tower,
    [ValidateSet('erte-convergence','erte-convergence-shs')][string]$Pack,
    [ValidateSet('base','erte','convergence','shs','erte-shs','convergence-shs')][string]$Previous,
    [ValidateSet('Steam','OnlineFix')][string]$Network
)
$ErrorActionPreference = 'Stop'
Import-Module "$PSHOME\Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1"
if (Get-Process eldenring -ErrorAction SilentlyContinue) { throw '请退出游戏后迁移存档。' }
if (($Previous -match 'shs$') -ne ($Pack -match 'shs$')) { throw '剑心修罗与主包的角色档独立，请选择对应版本。' }
$codes = @{erte='e';convergence='c';shs='s';'erte-convergence'='ec';'erte-shs'='es';'convergence-shs'='cs';'erte-convergence-shs'='ecs'}
$fix = $Network -eq 'OnlineFix'
$prefix = if ($fix) {'ertfx'} else {'ertmp'}
$from = $prefix + $codes[$Previous]
if ($Previous -eq 'base') { $from = if ($fix) {'ertowerfix'} else {'ertowercoop'} }
$to = $prefix + $codes[$Pack]
$root = Join-Path $env:APPDATA 'EldenRing'
if (!(Test-Path -LiteralPath $root)) { return }
$files = @()
foreach ($dir in Get-ChildItem -LiteralPath $root -Directory) {
    $target = Join-Path $dir.FullName "ER0000.$to"
    if ([IO.File]::Exists($target)) { return }
    if ([IO.File]::Exists("$target.bak")) { throw '主包已有备份档，请先恢复，未覆盖任何文件。' }
    $source = Join-Path $dir.FullName "ER0000.$from"
    if ([IO.File]::Exists($source)) { $files += [pscustomobject]@{Src=$source;Dst=$target} }
}
if (!$files.Count) { return }
$old = if ($Previous -eq 'base') {$Tower} else {Join-Path $Tower "expansions\$Previous"}
$new = Join-Path $Tower "expansions\$Pack"
$runtime = if ($fix) {'seamless-entry\onlinefix-runtime'} else {'seamless-entry\runtime'}
$dst = Join-Path $new $runtime
$src = Join-Path $old $runtime
$hint = '请从拓展包页面启动旧版，或选择不导入旧档。原档已保留。'
if ($Previous -ne 'base' -and (![IO.File]::Exists("$old\pack.id") -or [IO.File]::ReadAllText("$old\pack.id").Trim() -ne $Previous)) { throw "缺少旧版编号表。$hint" }
foreach ($line in [IO.File]::ReadLines("$new\remaps.tsv")) {
    $v = $line.Split([char]9)
    if ($v.Length -lt 4) { throw "无法核对重排表。$hint" }
    if ($v[0] -in $Previous.Split('-') -and $v[1] -match '^(EquipParam.*|Magic)$' -and $v[2] -ne $v[3]) { throw "旧档 $Previous 的 $($v[1]) 编号 $($v[2]) 已重排。$hint" }
}
foreach ($name in 'reward-catalog.txt','affix-catalog.txt','affix-v2-catalog.txt','spell-affix-catalog.txt','talisman-catalog.txt','shop-catalog.txt','armor-prefix-rows.tsv') {
    $table = [Collections.Generic.HashSet[string]]::new([IO.File]::ReadAllLines("$new\scene-assets\$name"),[StringComparer]::Ordinal)
    $rows = [IO.File]::ReadAllLines("$old\scene-assets\$name")
    if (!$rows.Length -or !$table.IsSupersetOf($rows)) { throw "旧档 $Previous 与主包的 $name 不兼容。$hint" }
}
foreach ($slot in 1..10) {
    $inDir = if ($slot -eq 1) {$src} else {Join-Path $src "journey-slots\$slot"}
    $outDir = if ($slot -eq 1) {$dst} else {Join-Path $dst "journey-slots\$slot"}
    if ((Test-Path -LiteralPath $outDir) -and (Get-ChildItem -LiteralPath $outDir -Filter 'tower-*' -File | Where-Object Name -Match '^tower--?\d+-')) { throw "主包已有进度。$hint" }
    if (!(Test-Path -LiteralPath $inDir)) { continue }
    foreach ($item in Get-ChildItem -LiteralPath $inDir -File -Filter 'tower-*') {
        if ($item.Name -notmatch '^tower--?\d+-\d+\.' -or $item.Extension -in '.lock','.tmp','.reconnect-tmp') { continue }
        if ($item.Extension -in '.reconnect','.party-award') { throw "请先在旧版完成联机领奖或重连。$hint" }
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
