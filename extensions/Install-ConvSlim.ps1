param(
    [Parameter(Mandatory = $true)][string]$Tower,
    [Parameter(Mandatory = $true)][string]$Game,
    [Parameter(Mandatory = $true)][string]$SourceDir,
    [switch]$Overwrite
)

$ErrorActionPreference = 'Stop'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}

function Find-TowerDll([string]$dir) {
    $me3 = Join-Path $dir 'preview.me3'
    if (Test-Path -LiteralPath $me3 -PathType Leaf) {
        $m = [regex]::Match((Get-Content -LiteralPath $me3 -Raw -Encoding UTF8), 'erdtree_tower_preview_v\d+\.dll')
        if ($m.Success -and (Test-Path -LiteralPath (Join-Path $dir $m.Value) -PathType Leaf)) {
            return $m.Value
        }
    }
    $found = Get-ChildItem -LiteralPath $dir -Filter 'erdtree_tower_preview_v*.dll' -File -ErrorAction SilentlyContinue |
        Sort-Object Name -Descending | Select-Object -First 1
    if ($found) { return $found.Name }
    return $null
}

$Tower = (Get-Item -LiteralPath $Tower).FullName
$Game = (Get-Item -LiteralPath $Game).FullName
$SourceDir = (Get-Item -LiteralPath $SourceDir).FullName

$BaseAssets = Join-Path $Tower 'scene-assets'
$DllName = Find-TowerDll $Tower
if (!$DllName) { throw "未在爬塔目录找到核心模块 erdtree_tower_preview_v*.dll：$Tower" }
if (!(Test-Path -LiteralPath (Join-Path $Tower 'loader\bin\me3.exe') -PathType Leaf)) {
    throw '启动器缺少 loader/bin/me3.exe，请先校验修复基础版文件。'
}
if (!(Test-Path -LiteralPath (Join-Path $Game 'eldenring.exe') -PathType Leaf)) {
    throw "未找到游戏目录中的 eldenring.exe：$Game"
}
if (Get-Process eldenring -ErrorAction SilentlyContinue) {
    throw '请先完全退出《艾尔登法环》后再安装拓展包。'
}

# 如果基础包是 local-v1 精简模式且尚未完成首次本地资源还原（或增量更新后缺少新增图标），自动执行还原
if ([IO.File]::Exists((Join-Path $Tower 'asset-patches\main\index.json'))) {
    . "$Tower\Tower-Loader.ps1"
    Restore-TowerAssets $Tower $Game
}
$needRestore = $false
foreach ($checkRel in @(
    'menu\hi\01_common.tpf.dcx',
    'menu\low\01_common.tpf.dcx',
    'menu\hi\00_solo.tpfbhd',
    'menu\low\00_solo.tpfbhd',
    'sfx\sfxbnd_commoneffects.ffxbnd.dcx'
)) {
    if (!(Test-Path -LiteralPath (Join-Path $BaseAssets $checkRel) -PathType Leaf)) {
        $needRestore = $true
        break
    }
}
if (!$needRestore) {
    $modeFile = Join-Path $Tower 'asset-mode.txt'
    $manifestFile = Join-Path $Tower 'asset-patches\manifest.json'
    if ((Test-Path -LiteralPath $modeFile -PathType Leaf) -and [IO.File]::ReadAllText($modeFile).Trim() -eq 'local-v1' -and (Test-Path -LiteralPath $manifestFile -PathType Leaf)) {
        $manifestText = [IO.File]::ReadAllText($manifestFile)
        $iconsMatch = [regex]::Match($manifestText, '"Icons"\s*:\s*\[(.*?)\]', [Text.RegularExpressions.RegexOptions]::Singleline)
        if ($iconsMatch.Success) {
            foreach ($m in [regex]::Matches($iconsMatch.Groups[1].Value, '"Id"\s*:\s*(\d+)')) {
                $iconPath = Join-Path $BaseAssets "reward-icons\$($m.Groups[1].Value).rgba"
                if (!(Test-Path -LiteralPath $iconPath -PathType Leaf)) {
                    $needRestore = $true
                    break
                }
            }
        }
    }
}
if ($needRestore) {
    $restoreExe = Join-Path $Tower 'Tower.AssetRestore.exe'
    if (Test-Path -LiteralPath $restoreExe -PathType Leaf) {
        Write-Host 'PACK_STEP restore_base'
        Write-Host '[0/5] 检测到基础包本地资源尚未还原，正在自动执行首次还原...' -ForegroundColor Cyan
        & $restoreExe $Tower $Game
        if ($LASTEXITCODE -ne 0) {
            throw "基础包本地资源自动还原失败（退出码 $LASTEXITCODE），请先启动一次基础版。"
        }
    } else {
        throw '基础版资源尚未完整还原，请先启动一次基础版（完成本地资源还原）后再安装法魂拓展包。'
    }
}

$Converter = Join-Path $Tower 'extensions\runtime\TowerConverter.exe'
if (!(Test-Path -LiteralPath $Converter -PathType Leaf)) {
    $Converter = Join-Path $SourceDir 'runtime\TowerConverter.exe'
}
if (!(Test-Path -LiteralPath $Converter -PathType Leaf)) {
    throw '缺少还原工具 TowerConverter.exe，请校验并修复文件。'
}
$RuntimeDir = Split-Path -Parent $Converter

$DiffDir = Join-Path $SourceDir 'conv-diff'
$DeltaDir = Join-Path $SourceDir 'conv-deltas'
$ManifestPath = Join-Path $DeltaDir 'manifest.tsv'
if (!(Test-Path -LiteralPath $DiffDir -PathType Container) -or !(Test-Path -LiteralPath $ManifestPath -PathType Leaf)) {
    throw "下载包内容不完整（缺少 conv-diff 或 conv-deltas/manifest.tsv）：$SourceDir"
}

$ExpRoot = Join-Path $Tower 'expansions'
New-Item -ItemType Directory -Path $ExpRoot -Force | Out-Null
$final = Join-Path $ExpRoot 'convergence'

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class WinLinkConv {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern bool CreateHardLink(string lpFileName, string lpExistingFileName, IntPtr lpSecurityAttributes);

    public static void RefreshArenaManifest(string baseAssets, string stageAssets) {
        string baseM = System.IO.Path.Combine(baseAssets, "arenas-resources.txt");
        string dstM  = System.IO.Path.Combine(stageAssets, "arenas-resources.txt");
        string srcM  = System.IO.File.Exists(baseM) ? baseM : dstM;
        if (!System.IO.File.Exists(srcM)) return;
        var lines = System.IO.File.ReadAllLines(srcM, System.Text.Encoding.UTF8);
        var outLines = new System.Collections.Generic.List<string>(lines.Length);
        foreach (var raw in lines) {
            var t = raw.Trim();
            var p = t.Split('|');
            if (p.Length != 3) { outLines.Add(raw); continue; }
            var full = System.IO.Path.Combine(stageAssets, p[0].Replace('/', System.IO.Path.DirectorySeparatorChar));
            if (!System.IO.File.Exists(full)) { outLines.Add(t); continue; }
            var bytes = System.IO.File.ReadAllBytes(full);
            if (bytes.Length < 4) { outLines.Add(t); continue; }
            ulong h = 14695981039346656037UL;
            for (int i = 0; i < bytes.Length; i++) { h ^= bytes[i]; h *= 1099511628211UL; }
            outLines.Add(string.Format("{0}|{1}|{2:x16}", p[0], bytes.Length, h));
        }
        System.IO.File.WriteAllText(dstM, string.Join("\n", outLines) + "\n", new System.Text.UTF8Encoding(false));
    }
}
"@

function Copy-OrLink([string]$src, [string]$dst, [bool]$tryLink) {
    $dir = Split-Path -Parent $dst
    if (!(Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    if (Test-Path -LiteralPath $dst) { Remove-Item -LiteralPath $dst -Force }
    if ($tryLink -and [WinLinkConv]::CreateHardLink($dst, $src, [IntPtr]::Zero)) { return }
    Copy-Item -LiteralPath $src -Destination $dst -Force
}

$deltaEntries = New-Object 'System.Collections.Generic.List[object]'
$deltaTargets = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
foreach ($raw in [IO.File]::ReadAllLines($ManifestPath, [Text.Encoding]::UTF8)) {
    $line = $raw.Trim()
    if (!$line) { continue }
    $cols = $line.Split('|')
    if ($cols.Length -lt 3) { continue }
    $deltaEntries.Add([PSCustomObject]@{ Kind = $cols[0]; Rel = $cols[1]; File = $cols[2] })
    [void]$deltaTargets.Add($cols[1])
}

$dupEntries = New-Object 'System.Collections.Generic.List[object]'
$dupTargets = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
$DupsPath = Join-Path $SourceDir 'conv-dups.tsv'
if (Test-Path -LiteralPath $DupsPath -PathType Leaf) {
    foreach ($raw in [IO.File]::ReadAllLines($DupsPath, [Text.Encoding]::UTF8)) {
        if ([string]::IsNullOrWhiteSpace($raw)) { continue }
        $cols = $raw.Split("`t")
        if ($cols.Length -lt 2) { continue }
        $dupEntries.Add([PSCustomObject]@{ Dst = $cols[0]; Src = $cols[1] })
        [void]$dupTargets.Add($cols[0])
    }
}

$env:PATH = "$Game;$RuntimeDir;" + $env:PATH
$stage = "$final.partial-" + [guid]::NewGuid().ToString('N')
$stageAssets = Join-Path $stage 'scene-assets'

try {
    Write-Host 'PACK_STEP copy'
    Write-Host "[1/5] 正在复用基础版资源（核心模块：$DllName）..." -ForegroundColor Cyan
    New-Item -ItemType Directory -Path $stageAssets -Force | Out-Null

    $diffSet = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
    $diffAssetsRoot = Join-Path $DiffDir 'scene-assets'
    if (Test-Path -LiteralPath $diffAssetsRoot -PathType Container) {
        $diffRootLen = $diffAssetsRoot.Length + 1
        foreach ($f in Get-ChildItem -LiteralPath $diffAssetsRoot -Recurse -File) {
            $rel = $f.FullName.Substring($diffRootLen).Replace('\', '/')
            [void]$diffSet.Add($rel)
        }
    }

    $baseRootLen = $BaseAssets.Length + 1
    $baseCount = 0
    foreach ($f in Get-ChildItem -LiteralPath $BaseAssets -Recurse -File) {
        $rel = $f.FullName.Substring($baseRootLen).Replace('\', '/')
        if ($diffSet.Contains($rel) -or $deltaTargets.Contains($rel) -or $dupTargets.Contains($rel)) { continue }
        $dst = Join-Path $stageAssets ($rel.Replace('/', '\'))
        $isMutable = ($f.Extension -in @('.bin','.tsv','.txt','.json','.hks','.me3','.ini','.log','.sl2')) -or $rel.StartsWith('msg/', [StringComparison]::OrdinalIgnoreCase)
        Copy-OrLink $f.FullName $dst (!$isMutable -and $f.Length -ge 262144)
        $baseCount++
    }
    Write-Host "  已复用 $baseCount 个基础资源文件。"

    Write-Host 'PACK_STEP params'
    Write-Host '[2/5] 正在写入法魂专属资源与参数...' -ForegroundColor Cyan
    & robocopy $DiffDir $stage /E /XJ /MT:16 /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "复制法魂拓展包内容失败 (robocopy=$LASTEXITCODE)" }

    & robocopy (Join-Path $Tower 'loader') (Join-Path $stage 'loader') /E /XJ /MT:16 /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "复制 loader 失败 (robocopy=$LASTEXITCODE)" }
    foreach ($f in 'Tower.IconCodec.dll', 'Launch-Preview.ps1', 'Tower-Loader.ps1', $DllName, 'tower_transmog.dll') {
        $srcFile = Join-Path $Tower $f
        if (Test-Path -LiteralPath $srcFile -PathType Leaf) {
            Copy-Item -LiteralPath $srcFile -Destination $stage -Force
        }
    }

    # 将 preview.me3 的原生模块名同步为当前爬塔基础包版本
    $stageMe3 = Join-Path $stage 'preview.me3'
    if (Test-Path -LiteralPath $stageMe3 -PathType Leaf) {
        $me3Text = [IO.File]::ReadAllText($stageMe3, [Text.Encoding]::UTF8)
        $me3New = [regex]::Replace($me3Text, 'erdtree_tower_preview_v\d+\.dll', $DllName)
        [IO.File]::WriteAllText($stageMe3, $me3New, (New-Object System.Text.UTF8Encoding($false)))
    }

    Write-Host '[3/5] 正在还原去重文件硬链接...' -ForegroundColor Cyan
    $dupCount = 0
    foreach ($d in $dupEntries) {
        $srcPath = Join-Path $stageAssets ($d.Src.Replace('/', '\'))
        $dstPath = Join-Path $stageAssets ($d.Dst.Replace('/', '\'))
        if (Test-Path -LiteralPath $srcPath -PathType Leaf) {
            Copy-OrLink $srcPath $dstPath $true
            $dupCount++
        }
    }
    Write-Host "  已链接 $dupCount 个去重资源文件。"

    Write-Host 'PACK_STEP icons'
    Write-Host '[4/5] 正在并行还原菜单图集、动作与公共特效差分...' -ForegroundColor Cyan
    $combineDll = Join-Path $RuntimeDir 'Combine.dll'
    $deltaJobs = New-Object 'System.Collections.Generic.List[string]'
    $deltaJobItems = New-Object 'System.Collections.Generic.List[object]'
    foreach ($entry in $deltaEntries) {
        $baseFile = Join-Path $BaseAssets ($entry.Rel.Replace('/', '\'))
        $deltaFile = Join-Path $DeltaDir $entry.File
        $outFile = Join-Path $stageAssets ($entry.Rel.Replace('/', '\'))
        if (!(Test-Path -LiteralPath $baseFile -PathType Leaf) -or !(Test-Path -LiteralPath $deltaFile -PathType Leaf)) {
            continue
        }
        $outDir = Split-Path -Parent $outFile
        if (!(Test-Path -LiteralPath $outDir)) { New-Item -ItemType Directory -Path $outDir -Force | Out-Null }
        $deltaJobs.Add("$($entry.Kind)|$baseFile|$deltaFile|$outFile")
        $deltaJobItems.Add([PSCustomObject]@{ Kind = $entry.Kind; Rel = $entry.Rel; BaseFile = $baseFile; DeltaFile = $deltaFile; OutFile = $outFile })
    }
    if ($deltaJobs.Count -gt 0) {
        if (Test-Path -LiteralPath $combineDll -PathType Leaf) {
            $jobsFile = Join-Path $stage '.delta-jobs.tsv'
            try {
                [IO.File]::WriteAllLines($jobsFile, [string[]]$deltaJobs.ToArray(), (New-Object System.Text.UTF8Encoding($false)))
                & $Converter run 'Combine.dll' delta-batch $jobsFile
                if ($LASTEXITCODE -ne 0) { throw "并行还原差分失败（退出码 $LASTEXITCODE）" }
            } finally {
                Remove-Item -LiteralPath $jobsFile -Force -ErrorAction SilentlyContinue
            }
        } else {
            foreach ($item in $deltaJobItems) {
                $cmd = if ($item.Kind -eq 'tpf') { 'apply-tpf-delta' } else { 'apply-bnd-delta' }
                & $Converter $cmd $item.BaseFile $item.DeltaFile $item.OutFile
                if ($LASTEXITCODE -ne 0) { throw "还原差分 $($item.Rel) 失败（退出码 $LASTEXITCODE）" }
            }
        }
    }

    Write-Host 'PACK_STEP verify'
    $qualityDll = Join-Path $RuntimeDir 'Quality.dll'
    $defsDir = Join-Path (Split-Path -Parent $RuntimeDir) 'defs'
    if ((Test-Path -LiteralPath $qualityDll -PathType Leaf) -and (Test-Path -LiteralPath (Join-Path $defsDir 'EquipParamWeapon.xml') -PathType Leaf) -and (Test-Path -LiteralPath (Join-Path $stage 'changes.tsv') -PathType Leaf)) {
        Write-Host '[4.5/5] 正在核对法魂拓展武器品质词条变体...' -ForegroundColor Cyan
        $qualOut = Join-Path $stage '.quality'
        & $Converter run 'Quality.dll' $stage $defsDir $qualOut
        if ($LASTEXITCODE -ne 0) { throw "拓展武器品质变体生成失败（退出码 $LASTEXITCODE）" }
        if (Test-Path -LiteralPath $qualOut -PathType Container) {
            & robocopy $qualOut $stageAssets /E /XJ /IS /IT /MOV /MT:16 /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
            if ($LASTEXITCODE -ge 8) { throw "写入品质变体失败 (robocopy=$LASTEXITCODE)" }
            Remove-Item -LiteralPath $qualOut -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
    $motionsOut = Join-Path $stage '.motions'
    & $Converter run 'Pools.dll' 'convergence' $stage $BaseAssets '-' $defsDir $motionsOut 'motions'
    if ($LASTEXITCODE -ne 0) { throw '施法动作兼容性校验失败' }
    foreach ($file in Get-ChildItem -LiteralPath $motionsOut -File -Recurse) {
        $target = Join-Path $stageAssets $file.FullName.Substring($motionsOut.Length + 1)
        if ([IO.File]::Exists($target)) {
            [IO.File]::Replace($file.FullName, $target, [NullString]::Value)
        } else {
            [IO.File]::Move($file.FullName, $target)
        }
    }
    $deathOut = Join-Path $stage '.deathblight'
    & $Converter run 'Quality.dll' $stage $defsDir $deathOut 'deathblight' $BaseAssets
    if ($LASTEXITCODE -ne 0) { throw '咒死参数适配失败' }
    $patched = Join-Path $deathOut 'regulation.bin'
    $target = Join-Path $stageAssets 'regulation.bin'
    if (![IO.File]::Exists($patched) -or !(Get-Item -LiteralPath $patched).Length) { throw 'Missing deathblight output. Repair extensions/runtime/Quality.dll.' }
    if ([IO.File]::Exists($target)) { [IO.File]::Replace($patched, $target, [NullString]::Value) }
    else { [IO.File]::Move($patched, $target) }
    [IO.Directory]::Delete($deathOut)

    & $Converter run 'Combine.dll' profile-repair $stageAssets 'convergence' $defsDir "$Tower/expansions/erte-convergence/scene-assets" $SourceDir
    if ($LASTEXITCODE) { throw 'Profile material and armor verification failed' }
    [WinLinkConv]::RefreshArenaManifest($BaseAssets, $stageAssets)
    Write-Host '[5/5] 正在执行启动前自检...' -ForegroundColor Cyan
    $global:LASTEXITCODE = 0
    $checkResult = & (Join-Path $stage 'Launch-Preview.ps1') -GameDir $Game -CheckOnly
    if (!$checkResult -or !$checkResult.PackageDirectory) { throw '启动前自检未通过' }

    if (Test-Path -LiteralPath $final) {
        if (!$Overwrite) { throw '目标目录已存在 expansions\convergence（未传入 -Overwrite）' }
        $backup = "$final.backup-" + (Get-Date -Format 'yyyyMMdd-HHmmss')
        Move-Item -LiteralPath $final -Destination $backup
        Write-Host "已备份旧目录至：$backup" -ForegroundColor Yellow
    }
    [IO.Directory]::Move($stage, $final)
    Write-Host "安装完成！法魂（Convergence）拓展包已就绪：$final" -ForegroundColor Green
}
catch {
    if (Test-Path -LiteralPath $stage) {
        try { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue } catch {}
    }
    throw
}
