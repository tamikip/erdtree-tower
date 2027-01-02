param(
    [Parameter(Mandatory)][ValidateSet('convergence-shs', 'erte-convergence', 'erte-shs', 'erte-convergence-shs')][string]$Pack,
    [string]$Tower,
    [string]$Game,
    [string]$InputsRoot
)
$ErrorActionPreference = 'Stop'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}
$Pack = $Pack.ToLowerInvariant()
if (!$Tower) { $Tower = Split-Path -Parent $PSScriptRoot }
$Tower = (Get-Item -LiteralPath $Tower).FullName

if (!$Game) {
    $gp = Join-Path $Tower 'GamePath.txt'
    if (Test-Path -LiteralPath $gp -PathType Leaf) {
        $Game = (Get-Content -LiteralPath $gp -Raw -Encoding UTF8).Trim()
    }
}
if (!$Game -or !(Test-Path -LiteralPath (Join-Path $Game 'eldenring.exe') -PathType Leaf)) {
    throw '未找到艾尔登法环 Game 目录，请先在启动器中定位游戏路径。'
}
$Game = (Get-Item -LiteralPath $Game).FullName

$RuntimeDir = Join-Path $PSScriptRoot 'runtime'
$Converter = Join-Path $RuntimeDir 'TowerConverter.exe'
$Defs = Join-Path $PSScriptRoot 'defs'
if (!(Test-Path -LiteralPath $Converter -PathType Leaf)) { throw "缺少内置转换工具：$Converter" }
if (!(Test-Path -LiteralPath (Join-Path $Defs 'EquipParamWeapon.xml') -PathType Leaf)) { throw "缺少内置参数定义：$Defs" }

$env:PATH = "$Game;$RuntimeDir;" + $env:PATH
$ExpRoot = Join-Path $Tower 'expansions'
$final = Join-Path $ExpRoot $Pack
$codes = @{
    'erte-convergence'     = 'ERC'
    'erte-shs'             = 'ERS'
    'convergence-shs'      = 'CS'
    'erte-convergence-shs' = 'ECS'
}
if (Test-Path -LiteralPath $final) {
    $pidFile = Join-Path $final 'pack.id'
    if (!(Test-Path -LiteralPath $pidFile) -or ([IO.File]::ReadAllText($pidFile).Trim() -cne $Pack)) {
        throw "组合包目录损坏，请先移走后重试：$final"
    }
    if (Get-Process eldenring -ErrorAction SilentlyContinue) { throw '请先完全退出《艾尔登法环》后再检查组合包。' }
    $sources = if ($InputsRoot) { $InputsRoot } elseif (Test-Path -LiteralPath "$ExpRoot/.merge-inputs" -PathType Container) { "$ExpRoot/.merge-inputs" } else { $ExpRoot }
    & $Converter run 'Combine.dll' profile-repair "$final/scene-assets" $Pack $Defs "$ExpRoot/erte-convergence/scene-assets" "$sources/convergence/scene-assets" "$sources/erte/scene-assets"
    if ($LASTEXITCODE) { throw "组合包资源不完整，请修复主包或重新导入原包：$Pack" }
    Write-Host "Cached: $Pack"
    return
}
if (Get-Process eldenring -ErrorAction SilentlyContinue) {
    throw '请先完全退出《艾尔登法环》后再合并组合包。'
}

if ([IO.File]::Exists((Join-Path $Tower 'asset-patches\manifest.json')) -or
    [IO.File]::Exists((Join-Path $Tower 'asset-patches\main\index.json'))) {
    . "$Tower\Tower-Loader.ps1"
    Restore-TowerAssets $Tower $Game
}

$BaseAssets = Join-Path $Tower 'scene-assets'
$baseProfilePath = Join-Path $Tower 'preview.me3'
$baseProfileRaw = if (Test-Path -LiteralPath $baseProfilePath -PathType Leaf) { [IO.File]::ReadAllText($baseProfilePath) } else { '' }
$dllMatch = [regex]::Match($baseProfileRaw, 'erdtree_tower_preview_v\d+\.dll')
if (!$dllMatch.Success) { throw '基础版 preview.me3 缺少核心模块配置，请先校验修复基础版文件。' }
$BaseDllName = $dllMatch.Value
$BaseDll = Join-Path $Tower $BaseDllName
if (!(Test-Path -LiteralPath $BaseDll -PathType Leaf)) { throw "缺少基础版核心模块：$BaseDll" }
$dllText = [System.Text.Encoding]::ASCII.GetString([System.IO.File]::ReadAllBytes($BaseDll))
if (!$dllText.Contains('ASSETS_ROOT scene_assets=')) {
    throw '当前基础版核心模块不支持通用拓展包模式，请先更新启动器。'
}
$baseHash = (Get-FileHash -LiteralPath (Join-Path $BaseAssets 'regulation.bin') -Algorithm SHA256).Hash

$packs = @('shs', 'erte', 'convergence' | Where-Object { $_ -in $Pack.Split('-') })
$inputs = $ExpRoot
if ($InputsRoot) {
    $inputs = (Get-Item -LiteralPath $InputsRoot).FullName
} elseif (Test-Path -LiteralPath (Join-Path $ExpRoot '.merge-inputs') -PathType Container) {
    $inputs = Join-Path $ExpRoot '.merge-inputs'
}
foreach ($id in $packs) {
    if (!(Test-Path -LiteralPath (Join-Path $inputs "$id\scene-assets\regulation.bin") -PathType Leaf)) {
        throw "缺少 $id 单包资源，请从启动器重新下载或导入。"
    }
    $pidFile = Join-Path $inputs "$id\pack.id"
    if (!(Test-Path -LiteralPath $pidFile) -or ([IO.File]::ReadAllText($pidFile).Trim() -cne $id)) {
        throw "缺少前置单包：$id，请先导入转换该拓展包。"
    }
}

$convSource = '-'
if ('convergence' -in $packs) {
    $saved = Join-Path $ExpRoot 'convergence-source.txt'
    if (Test-Path -LiteralPath $saved -PathType Leaf) {
        $convSource = [IO.File]::ReadAllText($saved).Trim()
    }
    if (!$convSource -or !(Test-Path -LiteralPath (Join-Path $convSource 'regulation.bin') -PathType Leaf)) {
        $installedConvAssets = Join-Path $inputs 'convergence\scene-assets'
        if (Test-Path -LiteralPath (Join-Path $installedConvAssets 'regulation.bin') -PathType Leaf) {
            $convSource = $installedConvAssets
        } else {
            throw '合并含法魂的组合包需要保留法魂原包路径（请重新导入一次法魂或保持原 mod 目录未被移动）。'
        }
    }
}

function Copy-Tree([string]$from, [string]$to, [switch]$Move) {
    $argsList = @($from, $to, '/E', '/XJ', '/IS', '/IT', '/MT:16', '/R:1', '/W:1', '/NFL', '/NDL', '/NJH', '/NJS', '/NP')
    if ($Move) { $argsList += '/MOV' }
    & robocopy @argsList | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "复制目录失败：$from -> $to (robocopy=$LASTEXITCODE)" }
}

function Invoke-Converter([string[]]$CmdArgs, [string]$ErrLabel) {
    & $Converter @CmdArgs
    if ($LASTEXITCODE -ne 0) { throw "$ErrLabel（退出码 $LASTEXITCODE）" }
}

Add-Type -TypeDefinition @"
using System;
using System.IO;
using System.Text;
using System.Collections.Generic;
public static class ArenaManifestSyncCombine {
    public static void Refresh(string baseAssets, string stageAssets) {
        string baseM = Path.Combine(baseAssets, "arenas-resources.txt");
        string dstM  = Path.Combine(stageAssets, "arenas-resources.txt");
        string srcM  = File.Exists(baseM) ? baseM : dstM;
        if (!File.Exists(srcM)) return;
        var lines = File.ReadAllLines(srcM, Encoding.UTF8);
        var outLines = new List<string>(lines.Length);
        foreach (var raw in lines) {
            var t = raw.Trim();
            var p = t.Split('|');
            if (p.Length != 3) { outLines.Add(raw); continue; }
            var full = Path.Combine(stageAssets, p[0].Replace('/', Path.DirectorySeparatorChar));
            if (!File.Exists(full)) { outLines.Add(t); continue; }
            var bytes = File.ReadAllBytes(full);
            if (bytes.Length < 4) { outLines.Add(t); continue; }
            ulong h = 14695981039346656037UL;
            for (int i = 0; i < bytes.Length; i++) { h ^= bytes[i]; h *= 1099511628211UL; }
            outLines.Add(string.Format("{0}|{1}|{2:x16}", p[0], bytes.Length, h));
        }
        File.WriteAllText(dstM, string.Join("\n", outLines) + "\n", new UTF8Encoding(false));
    }
}
"@


$utf = New-Object System.Text.UTF8Encoding($false)
$lock = [IO.File]::Open((Join-Path $ExpRoot '.combine.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
$stage = "$final.partial-" + [guid]::NewGuid().ToString('N')

try {
    $primary = $packs[0]
    $donors = @($packs | Select-Object -Skip 1)
    $base = Join-Path $inputs $primary
    Write-Host "Primary: $primary; output: $stage"
    Write-Output 'PACK_STEP copy'
    New-Item -ItemType Directory -Path $stage -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $stage 'main.sha256'), $baseHash, $utf)

    foreach ($dir in 'scene-assets', 'loader', 'dll') {
        $srcDir = Join-Path $base $dir
        if (Test-Path -LiteralPath $srcDir -PathType Container) {
            Copy-Tree $srcDir (Join-Path $stage $dir)
        }
    }
    foreach ($file in 'asset-mode.txt', 'Tower.IconCodec.dll', 'Launch-Preview.ps1', 'Tower-Loader.ps1', 'changes.tsv', 'merge-report.txt', 'remaps.tsv') {
        $p = Join-Path $base $file
        if (Test-Path -LiteralPath $p -PathType Leaf) { Copy-Item -LiteralPath $p -Destination $stage -Force }
    }
    Copy-Item -LiteralPath $BaseDll -Destination (Join-Path $stage $BaseDllName) -Force
    $transmog = Join-Path $Tower 'tower_transmog.dll'
    if (Test-Path -LiteralPath $transmog -PathType Leaf) {
        Copy-Item -LiteralPath $transmog -Destination $stage -Force
    }

    $profile = [IO.File]::ReadAllText((Join-Path $base 'preview.me3'))
    if ($profile -notmatch '(?m)^savefile = "ER_TOWER_[A-Z]+\.sl2"\s*$' -or !$profile.Contains('start_online = false')) {
        throw '前置单包 preview.me3 配置异常。'
    }
    $profile = $profile -replace 'ER_TOWER_[A-Z]+\.sl2', "ER_TOWER_$($codes[$Pack]).sl2"
    $profile = $profile -replace 'erdtree_tower_preview_v\d+\.dll', $BaseDllName
    [IO.File]::WriteAllText((Join-Path $stage 'preview.me3'), $profile, $utf)

    $stageAssets = Join-Path $stage 'scene-assets'
    if ($primary -eq 'erte') {
        . "$Tower\Tower-Loader.ps1"
        $null = Repair-TowerTitleAnimation $Tower $stage $Game
        Invoke-Converter @('run', 'Combine.dll', 'repair-erte-roll', $stageAssets) '重负重翻滚动作修复失败。'
    }
    foreach ($donor in $donors) {
        Write-Output 'PACK_STEP params'
        $donorAssets = Join-Path $inputs "$donor\scene-assets"
        Invoke-Converter @('run', 'Combine.dll', $BaseAssets, $donorAssets, $stageAssets, $Defs) "参数合并失败：$donor"
        Write-Output 'PACK_STEP icons'
        Invoke-Converter @('run', 'Combine.dll', $BaseAssets, $donorAssets, $stageAssets, $Defs, 'assets') "资源与图集合并失败：$donor"
    }

    Write-Output 'PACK_STEP motions'
    & (Join-Path $PSScriptRoot 'WeaponArts.ps1') -Pack $Pack -Root $inputs -OutputFile (Join-Path $stageAssets 'action\script\c0000.hks')

    if ($Pack -like 'erte-convergence*') {
        Write-Output 'PACK_STEP routing'
        Invoke-Converter @('run', 'Routing.dll', $Tower, $inputs, $stage, $Defs) '武器攻击判定核对失败'
    }

    Write-Output 'PACK_STEP pools'
    $poolsOut = Join-Path $stage '.pools'
    Invoke-Converter @('run', 'Pools.dll', $Pack, $stage, $BaseAssets, $convSource, $Defs, $poolsOut, 'build') "敌人与商店池合并失败：$Pack"
    Copy-Tree $poolsOut $stageAssets -Move
    Remove-Item -LiteralPath $poolsOut -Recurse -Force -ErrorAction SilentlyContinue

    if ('erte' -in $packs) {
        $supOut = Join-Path $stage '.supplies'
        Invoke-Converter @('run', 'Pools.dll', $Pack, $stage, $BaseAssets, (Join-Path $inputs 'erte\scene-assets'), $Defs, $supOut, 'supplies') '补给表合并失败'
        Copy-Tree $supOut $stageAssets -Move
        Remove-Item -LiteralPath $supOut -Recurse -Force -ErrorAction SilentlyContinue
    }

    if ($Pack -like 'erte-convergence*') {
        # Supply icons must be resolved against the original sheets before coordinates change.
        $atlasOut = Join-Path $stage '.compact-icons'
        $menu = Join-Path $stageAssets 'menu'
        Invoke-Converter @('run', 'Combine.dll', 'compact-icons', $menu, $atlasOut, $Defs) '菜单图集优化失败'
        if (Test-Path -LiteralPath $atlasOut) {
            Copy-Tree $atlasOut $menu -Move
            Remove-Item -LiteralPath $atlasOut -Recurse -Force
        }
    }

    $switchOut = Join-Path $stage '.challenge-switch'
    Invoke-Converter @('run', 'Pools.dll', $Pack, $stage, $BaseAssets, '-', $Defs, $switchOut, 'switch') '挑战开关生成失败'
    Copy-Tree $switchOut $stageAssets -Move
    Remove-Item -LiteralPath $switchOut -Recurse -Force -ErrorAction SilentlyContinue

    $motionsOut = Join-Path $stage '.motions'
    Invoke-Converter @('run', 'Pools.dll', $Pack, $stage, $BaseAssets, '-', $Defs, $motionsOut, 'motions') '施法动作校验失败'
    Copy-Tree $motionsOut $stageAssets -Move
    Remove-Item -LiteralPath $motionsOut -Recurse -Force -ErrorAction SilentlyContinue

    & (Join-Path $PSScriptRoot 'InstallGoals.ps1') -Stage $stage -Pack $Pack -InputsRoot $inputs
    $erteSource = if ('erte' -in $packs) { Join-Path $inputs 'erte/scene-assets' } else { '-' }
    $bosses = 'convergence' -in $packs -and ((Test-Path -LiteralPath "$convSource/roster.tsv") -or !(Test-Path -LiteralPath "$convSource/expansion-encounters.tsv"))
    if ($bosses -or ('erte' -in $donors -and (Test-Path -LiteralPath "$erteSource/roster.tsv"))) {
        $mode = if ($bosses) { 'convergence-bosses' } else { 'erte-roster' }
        $bossOut = Join-Path $stage '.convergence-bosses'
        Invoke-Converter @('run', 'Roster.dll', 'convergence', $stage, $bossOut, $Defs, $erteSource, $convSource, $mode, 'install') '组合敌人及阶段生成失败'
        Copy-Tree $bossOut $stageAssets -Move
    }

    if (Test-Path -LiteralPath (Join-Path $RuntimeDir 'Quality.dll') -PathType Leaf) {
        $qualOut = Join-Path $stage '.quality'
        Invoke-Converter @('run', 'Quality.dll', $stage, $Defs, $qualOut) '组合包武器品质词条生成失败'
        if (Test-Path -LiteralPath $qualOut -PathType Container) {
            Copy-Tree $qualOut $stageAssets -Move
            Remove-Item -LiteralPath $qualOut -Recurse -Force -ErrorAction SilentlyContinue
        }
    }

    $deathOut = Join-Path $stage '.deathblight'
    Invoke-Converter @('run', 'Quality.dll', $stage, $Defs, $deathOut, 'deathblight', $baseAssets) '咒死参数适配失败'
    $patched = Join-Path $deathOut 'regulation.bin'
    $target = Join-Path $stageAssets 'regulation.bin'
    if (![IO.File]::Exists($patched) -or !(Get-Item -LiteralPath $patched).Length) { throw 'Missing deathblight output. Repair extensions/runtime/Quality.dll.' }
    if ([IO.File]::Exists($target)) { [IO.File]::Replace($patched, $target, [NullString]::Value) }
    else { [IO.File]::Move($patched, $target) }
    [IO.Directory]::Delete($deathOut)
    if ('erte' -in $packs) {
        $fxOut = Join-Path $stage '.boss-effects'
        Invoke-Converter @('run', 'Roster.dll', 'boss-effects', $Defs, $BaseAssets, $stageAssets, $fxOut) 'Boss 攻击特效适配失败'
        if (Test-Path -LiteralPath $fxOut -PathType Container) {
            foreach ($file in Get-ChildItem -LiteralPath $fxOut -File -Recurse) {
                $target = Join-Path $stageAssets $file.FullName.Substring($fxOut.Length + 1)
                [IO.File]::Replace($file.FullName, $target, [NullString]::Value)
            }
            Remove-Item -LiteralPath $fxOut -Recurse -Force
        }
    }

    if ($Pack -like 'erte-convergence*' -and (Test-Path -LiteralPath "$stageAssets/roster.tsv")) {
        $enemyArgs = @('run', 'Combine.dll', 'erte-enemies', $stageAssets)
        $mainAssets = Join-Path $ExpRoot 'erte-convergence/scene-assets'
        if (!$env:TOWER_ERTE_SOURCE -and (Test-Path -LiteralPath "$mainAssets/material/allmaterial.matbinbnd.dcx")) {
            $enemyArgs += $mainAssets
        }
        Invoke-Converter $enemyArgs 'ERTE 敌人材质与战斗脚本适配失败'
    }
    if ($Pack -eq 'erte-convergence') {
        Invoke-Converter @('run', 'Combine.dll', 'classic-combat', $BaseAssets, $stageAssets) '主包基础战斗动作还原失败'
    }
    Invoke-Converter @('run', 'Combine.dll', 'profile-repair', $stageAssets, $Pack, $Defs, "$ExpRoot/erte-convergence/scene-assets", "$inputs/convergence/scene-assets", "$inputs/erte/scene-assets", $convSource) '防具被动或材质校验失败'
    Write-Output 'PACK_STEP verify'
    Invoke-Converter @('verify-pools', $Pack, $stage, (Join-Path $PSScriptRoot 'pools')) '组合池子校验失败'
    Invoke-Converter @('verify-combo', $inputs, $Pack, $stage) '组合包完整性校验失败'
    $global:LASTEXITCODE = 0
    $checkResult = & (Join-Path $stage 'Launch-Preview.ps1') -GameDir $Game -CheckOnly
    if (!$checkResult -or !$checkResult.PackageDirectory) { throw '启动前自检未通过' }

    [ArenaManifestSyncCombine]::Refresh($BaseAssets, $stageAssets)
    $dedupeScript = Join-Path $PSScriptRoot 'Dedupe-ExpansionAssets.ps1'
    if (Test-Path -LiteralPath $dedupeScript -PathType Leaf) {
        try { & $dedupeScript -BaseAssets $BaseAssets -ExpRoot $ExpRoot -TargetAssets $stageAssets } catch {}
    }
    [IO.File]::WriteAllText((Join-Path $stage 'pack.id'), $Pack, $utf)
    [IO.Directory]::Move($stage, $final)
    Write-Output "Ready: $final"
}
catch {
    if (Test-Path -LiteralPath $stage) {
        try { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue } catch {}
    }
    throw
}
finally {
    $lock.Dispose()
}
