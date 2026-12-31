param(
    [Parameter(Mandatory)][ValidateSet('convergence', 'shs')][string]$Pack,
    [Parameter(Mandatory)][string]$Source,
    [string]$Tower,
    [string]$Game,
    [switch]$Overwrite
)
$ErrorActionPreference = 'Stop'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}
$Pack = $Pack.ToLowerInvariant()
if (!$Tower) { $Tower = Split-Path -Parent $PSScriptRoot }
$Tower = (Get-Item -LiteralPath $Tower).FullName

# 自动读取启动器已保存的游戏目录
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

# 智能定位原 Mod 目录（支持玩家选中外层目录时自动识别 mod / SHS 子目录）
$Source = (Get-Item -LiteralPath $Source).FullName
if (!(Test-Path -LiteralPath (Join-Path $Source 'regulation.bin') -PathType Leaf)) {
    $candidates = if ($Pack -eq 'convergence') { @('mod', 'ConvergenceER\mod') } else { @('SHS', 'shs') }
    $found = $null
    foreach ($sub in $candidates) {
        $tryPath = Join-Path $Source $sub
        if (Test-Path -LiteralPath (Join-Path $tryPath 'regulation.bin') -PathType Leaf) {
            $found = (Get-Item -LiteralPath $tryPath).FullName
            break
        }
    }
    if ($found) {
        $Source = $found
    } else {
        $hint = if ($Pack -eq 'convergence') { '法魂原包的 mod 目录' } else { '剑心修罗原包的 SHS 目录' }
        throw "所选目录中找不到 regulation.bin。请选择 $hint。"
    }
}

$RuntimeDir = Join-Path $PSScriptRoot 'runtime'
$Converter = Join-Path $RuntimeDir 'TowerConverter.exe'
$Defs = Join-Path $PSScriptRoot 'defs'
if (!(Test-Path -LiteralPath $Converter -PathType Leaf)) { throw "缺少内置转换工具：$Converter" }
if (!(Test-Path -LiteralPath (Join-Path $Defs 'EquipParamWeapon.xml') -PathType Leaf)) { throw "缺少内置参数定义：$Defs" }
if (!(Test-Path -LiteralPath (Join-Path $Tower 'loader\bin\me3.exe') -PathType Leaf)) { throw '启动器缺少 loader/bin/me3.exe，请先校验并修复启动器文件。' }

if (Get-Process eldenring -ErrorAction SilentlyContinue) {
    throw '请先完全退出《艾尔登法环》后再进行拓展包转换。'
}

if (Test-Path -LiteralPath (Join-Path $Tower 'asset-patches\manifest.json')) {
    . "$Tower\Tower-Loader.ps1"
    Restore-TowerAssets $Tower $Game
}

# 校验基础资源是否已还原且通用 DLL 就绪
foreach ($mode in 'hi', 'low') {
    foreach ($ext in 'tpfbhd', 'tpfbdt') {
        if (!(Test-Path -LiteralPath (Join-Path $Tower "scene-assets\menu\$mode\00_solo.$ext") -PathType Leaf)) {
            throw '基础版资源尚未完整还原，请先启动一次基础版或运行资源还原后再导入拓展包。'
        }
    }
}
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

# 校验原 Mod 与游戏本体 regulation.bin 哈希
$ExpectedGameHash = 'B8CDAB84C0772F66811FDC5176A381877CA6657B37D420CC2C1562A90D63870E'
$ExpectedPackHashes = @{
    convergence = @('548BF324D608FB7B48F28B3657FCD2AD41B08B251858847D6CE89663676DD226')
    shs         = @(
        'FA61822BEE1BAAE902C6C404296566BD1DCBD64EEF944AE05F472E12CBEDA16B', # v0.4.6 公开版
        'C8A8EDAD8DA694F8D4211E1818DFB0A085B111CBE6A0E6E15E83E819B2E37CA1'  # v0.5 v4 测试版
    )
}
$actualGameHash = (Get-FileHash -LiteralPath (Join-Path $Game 'regulation.bin') -Algorithm SHA256).Hash
if ($actualGameHash -ne $ExpectedGameHash) {
    throw "游戏本体 regulation.bin 版本不匹配（需要 1.17.2 原版）。"
}
$actualSrcHash = (Get-FileHash -LiteralPath (Join-Path $Source 'regulation.bin') -Algorithm SHA256).Hash
if ($actualSrcHash -notin $ExpectedPackHashes[$Pack]) {
    $verHint = if ($Pack -eq 'convergence') {
        '法魂 v3.0.4.1 原版或汉化版（mod 目录，转换器已内置简中汉化；下载 https://www.nexusmods.com/eldenring/mods/3419 ）'
    } else {
        '剑心修罗 v0.4.6（SHS 目录，旁留 dll；发布页 https://www.bilibili.com/video/BV1CxqBBzEGF/ ）'
    }
    throw "原 Mod 的 regulation.bin 哈希不匹配。当前转换工具仅支持：$verHint。"
}
$isShs046 = ($Pack -eq 'shs' -and $actualSrcHash -eq 'FA61822BEE1BAAE902C6C404296566BD1DCBD64EEF944AE05F472E12CBEDA16B')

$ExpRoot = Join-Path $Tower 'expansions'
$final = Join-Path $ExpRoot $Pack
$normFinal = [IO.Path]::GetFullPath($final).TrimEnd('\') + '\'
$comparison = [StringComparison]::OrdinalIgnoreCase
# Game 只读取指定文件，允许启动器安装在 Game 内。
if (($Game.TrimEnd('\') + '\').StartsWith($normFinal, $comparison)) {
    throw "输出目录 $final 不能覆盖游戏目录 $Game。请调整启动器安装位置。"
}
foreach ($inputRoot in $Source, (Join-Path $Tower 'scene-assets'), (Join-Path $Tower 'loader')) {
    $normInput = [IO.Path]::GetFullPath($inputRoot).TrimEnd('\') + '\'
    if ($normFinal.StartsWith($normInput, $comparison) -or $normInput.StartsWith($normFinal, $comparison)) {
        throw "输出目录 $final 与输入目录 $inputRoot 重叠。请将原 Mod 单独解压到拓展包目录之外，再选择原 Mod 目录。"
    }
}
if (!$Overwrite -and (Test-Path -LiteralPath $final)) {
    throw "拓展包目录已存在：$final。如需重新转换，请先备份存档并移走该目录。"
}
New-Item -ItemType Directory -Path $ExpRoot -Force | Out-Null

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
public static class ArenaManifestSyncConvert {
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

$baseHash = (Get-FileHash -LiteralPath (Join-Path $Tower 'scene-assets\regulation.bin') -Algorithm SHA256).Hash
$utf = New-Object System.Text.UTF8Encoding($false)
$stage = "$final.partial-" + [guid]::NewGuid().ToString('N')

$env:PATH = "$Game;$RuntimeDir;" + $env:PATH

try {
    Write-Output 'PACK_STEP copy'
    New-Item -ItemType Directory -Path $stage -Force | Out-Null
    Copy-Tree (Join-Path $Tower 'scene-assets') (Join-Path $stage 'scene-assets')
    Copy-Tree (Join-Path $Tower 'loader') (Join-Path $stage 'loader')

    # 移除基础版自研角色行为图与动作，改用原 Mod 的玩家动作与行为图
    $chrDir = Join-Path $stage 'scene-assets\chr'
    if (Test-Path -LiteralPath $chrDir) {
        Get-ChildItem -LiteralPath $chrDir -File | Where-Object { $_.Name -match '^c0000(\.behbnd|_a[0-9]x\.anibnd)\.dcx$' } | Remove-Item -Force
    }

    foreach ($f in 'Tower.IconCodec.dll', 'preview.me3', 'Launch-Preview.ps1', 'Tower-Loader.ps1', $BaseDllName, 'tower_transmog.dll') {
        $srcFile = Join-Path $Tower $f
        if (Test-Path -LiteralPath $srcFile -PathType Leaf) {
            Copy-Item -LiteralPath $srcFile -Destination $stage -Force
        }
    }

    $profilePath = Join-Path $stage 'preview.me3'
    $profile = [IO.File]::ReadAllText($profilePath)
    if (!$profile.Contains('ER_TOWER_PREVIEW.sl2') -or !$profile.Contains($BaseDllName) -or !$profile.Contains('start_online = false')) {
        throw '基础版 preview.me3 配置异常，请先校验修复基础版文件。'
    }
    $profile = $profile.Replace('ER_TOWER_PREVIEW.sl2', "ER_TOWER_$($Pack.ToUpperInvariant()).sl2")
    [IO.File]::WriteAllText($profilePath, $profile, $utf)
    [IO.File]::WriteAllText((Join-Path $stage 'asset-mode.txt'), 'full', $utf)
    [IO.File]::WriteAllText((Join-Path $stage 'main.sha256'), $baseHash, $utf)

    $stageAssets = Join-Path $stage 'scene-assets'
    $baseAssets = Join-Path $Tower 'scene-assets'

    if ($Pack -eq 'convergence') {
        Write-Output 'PACK_STEP params'
        Invoke-Converter @('run', 'Import.dll', 'convergence', $Source, $Game, $stageAssets, $Defs) '法魂参数导入失败'

        Write-Output 'PACK_STEP icons'
        Invoke-Converter @('run', 'Import.dll', 'atlas', $Source, $Game, $stageAssets, $Defs) '法魂图集构建失败'
        Invoke-Converter @('crop-import-icons', $stageAssets) '法魂奖励图标裁剪失败'

        # 计算本次新增奖励变化表 changes.tsv
        $old = New-Object 'System.Collections.Generic.HashSet[string]'
        foreach ($line in [IO.File]::ReadAllLines((Join-Path $baseAssets 'reward-catalog.txt'))) { [void]$old.Add($line) }
        $delta = @([IO.File]::ReadAllLines((Join-Path $stageAssets 'reward-catalog.txt')) | Where-Object { !$old.Contains($_) })
        if (!$delta.Count) { throw '未检测到新增奖励条目，导入异常。' }
        [IO.File]::WriteAllLines((Join-Path $stage 'changes.tsv'), [string[]]$delta, $utf)

        Write-Output 'PACK_STEP pools'
        $poolsOut = Join-Path $stage '.pools'
        Invoke-Converter @('run', 'Pools.dll', 'convergence', $stage, $baseAssets, $Source, $Defs, $poolsOut, 'build') '法魂敌人与商店池生成失败'
        Copy-Tree $poolsOut $stageAssets -Move
        Remove-Item -LiteralPath $poolsOut -Recurse -Force -ErrorAction SilentlyContinue

        $switchOut = Join-Path $stage '.challenge-switch'
        Invoke-Converter @('run', 'Pools.dll', 'convergence', $stage, $baseAssets, '-', $Defs, $switchOut, 'switch') '挑战开关参数生成失败'
        Copy-Tree $switchOut $stageAssets -Move
        Remove-Item -LiteralPath $switchOut -Recurse -Force -ErrorAction SilentlyContinue

        $motionsOut = Join-Path $stage '.motions'
        Invoke-Converter @('run', 'Pools.dll', 'convergence', $stage, $baseAssets, '-', $Defs, $motionsOut, 'motions') '施法动作兼容性校验失败'
        Copy-Tree $motionsOut $stageAssets -Move
        Remove-Item -LiteralPath $motionsOut -Recurse -Force -ErrorAction SilentlyContinue

        & (Join-Path $PSScriptRoot 'InstallGoals.ps1') -Stage $stage -Pack 'convergence'
        $bossOut = Join-Path $stage '.convergence-bosses'
        Invoke-Converter @('run', 'Roster.dll', 'convergence', $stage, $bossOut, $Defs, '-', $Source, 'convergence-bosses', 'install') '法魂首领及阶段生成失败'
        Copy-Tree $bossOut $stageAssets -Move

        if (Test-Path -LiteralPath (Join-Path $RuntimeDir 'Quality.dll') -PathType Leaf) {
            $qualOut = Join-Path $stage '.quality'
            Invoke-Converter @('run', 'Quality.dll', $stage, $Defs, $qualOut) '法魂武器品质词条生成失败'
            if (Test-Path -LiteralPath $qualOut -PathType Container) {
                Copy-Tree $qualOut $stageAssets -Move
                Remove-Item -LiteralPath $qualOut -Recurse -Force -ErrorAction SilentlyContinue
            }
        }

        Write-Output 'PACK_STEP verify'
        $legacyDllAlias = Join-Path $stage 'erdtree_tower_preview_v146.dll'
        $addedLegacyAlias = $false
        if ($BaseDllName -ne 'erdtree_tower_preview_v146.dll' -and !(Test-Path -LiteralPath $legacyDllAlias -PathType Leaf)) {
            Copy-Item -LiteralPath (Join-Path $stage $BaseDllName) -Destination $legacyDllAlias -Force
            $addedLegacyAlias = $true
        }
        try {
            Invoke-Converter @('verify-pools', 'convergence', $stage, (Join-Path $PSScriptRoot 'pools')) '法魂池子校验失败'
        }
        finally {
            if ($addedLegacyAlias -and (Test-Path -LiteralPath $legacyDllAlias -PathType Leaf)) {
                Remove-Item -LiteralPath $legacyDllAlias -Force -ErrorAction SilentlyContinue
            }
        }
        $global:LASTEXITCODE = 0
        $checkResult = & (Join-Path $stage 'Launch-Preview.ps1') -GameDir $Game -CheckOnly
        if (!$checkResult -or !$checkResult.PackageDirectory) { throw '启动前自检未通过' }
        [IO.File]::WriteAllText((Join-Path $ExpRoot 'convergence-source.txt'), $Source, $utf)
    }
    elseif ($Pack -eq 'shs') {
        # 校验剑心核心文件与 4 个原生 DLL
        function Assert-Digest([string]$file, [string]$expected) {
            if (!(Test-Path -LiteralPath $file -PathType Leaf) -or (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $expected) {
                throw "剑心原包文件校验不匹配：$file"
            }
        }
        $expectedHks = if ($isShs046) { '385811537D45077259BE4877E663A771E03E9D2983E79DFA8EC850B8432BD1D5' } else { '18F3A0F5D7B44EBC98011D83280910A3F7FC110446C52EF6FBAEC3ED63297929' }
        Assert-Digest (Join-Path $Source 'action\script\c0000.hks') $expectedHks
        Assert-Digest (Join-Path $Source 'menu\01_000_fe.gfx') 'DEE09E5FC79C020F6C76AAB55276F2501C75F088D8A771AC3049E6EF843314E0'
        Assert-Digest (Join-Path $Source 'menu\01_001_fe_soul.gfx') 'E2B9DDCD0479AFD92720060EEB3FF034CEB7F25F81D889CDFEE38F2B4115D3AF'

        Write-Output 'PACK_STEP params'
        Invoke-Converter @('run', 'Convert.dll', $Source, $Game, $stageAssets, $Defs) '剑心参数转换失败'

        Write-Output 'PACK_STEP icons'
        Invoke-Converter @('run', 'Convert.dll', $Source, $Game, $stageAssets, $Defs, 'ui') '剑心 HUD 与图集转换失败'
        Invoke-Converter @('shs-hud-scale', (Join-Path $Source 'menu\01_000_fe.gfx'), (Join-Path $stageAssets 'menu\01_000_fe.gfx')) '剑心 HUD 缩放失败'

        $plugins = if ($isShs046) {
            @{
                SHSTime    = '57FCA0A129B1A1F83DE92D8D038F8F8A3F0A4BE5F6F35937304DA76E073F78CE'
                SHSHurtbox = '55D8DFB9AE4534BDE913562066C361E486A535A3DC7278F3304B8B359B6DADF2'
            }
        } else {
            @{
                SHSWeaponSwap     = '96B481A4B10DD748EFEF762455C4734DC04B2DFC51EB5E3DFF0A3DCC11EACAAD'
                SHSTime           = '57FCA0A129B1A1F83DE92D8D038F8F8A3F0A4BE5F6F35937304DA76E073F78CE'
                SHSProximityProbe = 'B0B9AF14ED47B9012742DEAD67464AAE123A55D4C4EB340ED6872B7F4E25664D'
                SHSHurtbox        = '55D8DFB9AE4534BDE913562066C361E486A535A3DC7278F3304B8B359B6DADF2'
            }
        }
        $shsDllSrc = Join-Path (Split-Path -Parent $Source) 'dll'
        if (!(Test-Path -LiteralPath $shsDllSrc -PathType Container)) {
            throw "缺少剑心 dll 目录：$shsDllSrc（SHS 文件夹旁边需要保留原包的 dll 文件夹）。"
        }
        $stageDll = Join-Path $stage 'dll'
        New-Item -ItemType Directory -Path $stageDll -Force | Out-Null
        foreach ($name in ($plugins.Keys | Sort-Object)) {
            Assert-Digest (Join-Path $shsDllSrc "$name.dll") $plugins[$name]
            foreach ($ext in 'ini', 'dll') {
                $p = Join-Path $shsDllSrc "$name.$ext"
                if (Test-Path -LiteralPath $p -PathType Leaf) {
                    Copy-Item -LiteralPath $p -Destination $stageDll -Force
                }
            }
            $profile += "`r`n[[natives]]`r`npath = 'dll/$name.dll'`r`n"
        }
        [IO.File]::WriteAllText($profilePath, $profile, $utf)

        # 计算 changes.tsv
        $old = New-Object 'System.Collections.Generic.HashSet[string]'
        foreach ($line in [IO.File]::ReadAllLines((Join-Path $baseAssets 'reward-catalog.txt'))) { [void]$old.Add($line) }
        $delta = @([IO.File]::ReadAllLines((Join-Path $stageAssets 'reward-catalog.txt')) | Where-Object { !$old.Contains($_) })
        if (!$delta.Count) { throw '未检测到剑心新增奖励条目，导入异常。' }
        [IO.File]::WriteAllLines((Join-Path $stage 'changes.tsv'), [string[]]$delta, $utf)

        Write-Output 'PACK_STEP pools'
        $switchOut = Join-Path $stage '.challenge-switch'
        Invoke-Converter @('run', 'Pools.dll', 'shs', $stage, $baseAssets, '-', $Defs, $switchOut, 'switch') '挑战开关参数生成失败'
        Copy-Tree $switchOut $stageAssets -Move
        Remove-Item -LiteralPath $switchOut -Recurse -Force -ErrorAction SilentlyContinue

        $motionsOut = Join-Path $stage '.motions'
        Invoke-Converter @('run', 'Pools.dll', 'shs', $stage, $baseAssets, '-', $Defs, $motionsOut, 'motions') '施法动作兼容性校验失败'
        Copy-Tree $motionsOut $stageAssets -Move
        Remove-Item -LiteralPath $motionsOut -Recurse -Force -ErrorAction SilentlyContinue

        if (Test-Path -LiteralPath (Join-Path $RuntimeDir 'Quality.dll') -PathType Leaf) {
            $qualOut = Join-Path $stage '.quality'
            Invoke-Converter @('run', 'Quality.dll', $stage, $Defs, $qualOut) '剑心武器品质词条生成失败'
            if (Test-Path -LiteralPath $qualOut -PathType Container) {
                Copy-Tree $qualOut $stageAssets -Move
                Remove-Item -LiteralPath $qualOut -Recurse -Force -ErrorAction SilentlyContinue
            }
        }

        & (Join-Path $PSScriptRoot 'InstallGoals.ps1') -Stage $stage -Pack 'shs'

        Write-Output 'PACK_STEP verify'
        Invoke-Converter @('shs-hud-scale', (Join-Path $Source 'menu\01_000_fe.gfx'), (Join-Path $stageAssets 'menu\01_000_fe.gfx'), '--verify') '剑心 HUD 校验失败'
        $rewardText = Get-Content -LiteralPath (Join-Path $stageAssets 'reward-details.tsv') -Encoding UTF8
        $seenIcons = @{}
        $iconRange = if ($isShs046) { 45001..45003 } else { 45001..45009 }
        foreach ($id in $iconRange) {
            $iconFile = Get-Item -LiteralPath (Join-Path $stageAssets "reward-icons\$id.rgba")
            $ih = (Get-FileHash -LiteralPath $iconFile.FullName -Algorithm SHA256).Hash
            if ($iconFile.Length -ne 102400 -or $seenIcons.ContainsKey($ih) -or !($rewardText -match "^\d+\s+$id\s+")) {
                throw "剑心奖励图标校验失败：$id"
            }
            $seenIcons[$ih] = $true
        }
        $global:LASTEXITCODE = 0
        $checkResult = & (Join-Path $stage 'Launch-Preview.ps1') -GameDir $Game -CheckOnly
        if (!$checkResult -or !$checkResult.PackageDirectory) { throw '启动前自检未通过' }
    }

    if (!(Select-String -LiteralPath (Join-Path $stage 'changes.tsv') -Pattern '^weapon\|')) { throw '武器转换结果为空' }
    if ($Pack -ne 'shs' -and !(Select-String -LiteralPath (Join-Path $stage 'changes.tsv') -Pattern '^(sorcery|incantation)\|')) { throw '法术转换结果为空' }

    $deathOut = Join-Path $stage '.deathblight'
    Invoke-Converter @('run', 'Quality.dll', $stage, $Defs, $deathOut, 'deathblight', $baseAssets) '咒死参数适配失败'
    $patched = Join-Path $deathOut 'regulation.bin'
    $target = Join-Path $stageAssets 'regulation.bin'
    if (![IO.File]::Exists($patched) -or !(Get-Item -LiteralPath $patched).Length) { throw 'Missing deathblight output. Repair extensions/runtime/Quality.dll.' }
    if ([IO.File]::Exists($target)) { [IO.File]::Replace($patched, $target, [NullString]::Value) }
    else { [IO.File]::Move($patched, $target) }
    [IO.Directory]::Delete($deathOut)

    [ArenaManifestSyncConvert]::Refresh($baseAssets, $stageAssets)
    $dedupeScript = Join-Path $PSScriptRoot 'Dedupe-ExpansionAssets.ps1'
    if (Test-Path -LiteralPath $dedupeScript -PathType Leaf) {
        try { & $dedupeScript -BaseAssets $baseAssets -ExpRoot $ExpRoot -TargetAssets $stageAssets } catch {}
    }
    [IO.File]::WriteAllText((Join-Path $stage 'pack.id'), $Pack, $utf)
    $backup = $null
    if ($Overwrite -and (Test-Path -LiteralPath $final)) {
        $backup = "$final.backup-" + (Get-Date -Format 'yyyyMMdd-HHmmss')
        [IO.Directory]::Move($final, $backup)
    }
    try {
        [IO.Directory]::Move($stage, $final)
    } catch {
        if ($backup -and !(Test-Path -LiteralPath $final)) { [IO.Directory]::Move($backup, $final) }
        throw
    }
    if ($backup) { Write-Host "已备份旧目录至：$backup" }
    Write-Output "Ready: $final"
}
catch {
    if (Test-Path -LiteralPath $stage) {
        try { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue } catch {}
    }
    throw
}
