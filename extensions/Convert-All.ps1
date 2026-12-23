#Requires -Version 7.2
<#
.SYNOPSIS
    Parallel expansion converter: converts shs, erte, and convergence in parallel, then combines erte-convergence-shs.
#>
param(
    [string]$Tower = (Split-Path -Parent $PSScriptRoot),
    [string]$Main,
    [string]$Game = 'F:\SteamLibrary\steamapps\common\ELDEN RING\Game',
    [string]$Tools = 'F:\Codex\tmp-release-211\oath-scene-builder',
    [string]$Defs = 'F:\Codex\2026-10-04\new-chat-3\work\fromsoftware-rs\tools\param-generator\params\eldenring',
    [string]$ShsSource = 'E:\Downloads\剑心修罗v0.5（v4测试版）.rar\剑心修罗v0.5（v4测试版）\剑心修罗v0.5（v4测试版）\SHS',
    [string]$ErteSource = 'E:\Downloads\ERTE SOTE Edition 2747 36.2 2026-12-06T00-15Z sVKWducoM\profiles\eldenring-mods\ERTE SOTE',
    [string]$ConvergenceSource = 'F:\02_游戏Mod与工具\艾尔登法环_法魂Mod\mod',
    [switch]$CombineOnly
)
$ErrorActionPreference = 'Stop'
$Tower = (Get-Item -LiteralPath $Tower).FullName
if (!$Main) { $Main = Join-Path $Tower 'erdtree-tower' }
$Main = (Get-Item -LiteralPath $Main).FullName
if (Get-Process eldenring -ErrorAction SilentlyContinue) { throw 'Exit Elden Ring before converting' }

$sw = [Diagnostics.Stopwatch]::StartNew()
$env:SFROOT = $Tools
$env:TowerMain = $Main
Write-Host "=== Pre-building C# converter tools ==="
foreach ($proj in @('import/Import.csproj','pools/Pools.csproj','combine/Combine.csproj','shs/Convert.csproj')) {
    dotnet build (Join-Path $PSScriptRoot $proj) -c Release --nologo -v minimal
    if ($LASTEXITCODE) { throw "Pre-build failed: $proj" }
}
if (!$CombineOnly) {
    $jobs = @(
        @{ Pack = 'shs'; Source = $ShsSource; Delay = 0 },
        @{ Pack = 'erte'; Source = $ErteSource; Delay = 0 },
        @{ Pack = 'convergence'; Source = $ConvergenceSource; Delay = 4 }
    )
    Write-Host "=== Converting 3 standalone packs in parallel (shs / erte / convergence) ==="
    $convertScript = Join-Path $PSScriptRoot 'Convert.ps1'
    $results = $jobs | ForEach-Object -Parallel {
        $ErrorActionPreference = 'Stop'
        if ($_.Delay -gt 0) { Start-Sleep -Seconds $_.Delay }
        $p = $_.Pack
        $s = $_.Source
        $t = [Diagnostics.Stopwatch]::StartNew()
        Write-Host "START $p"
        & $using:convertScript -Pack $p -Source $s -Tower $using:Tower -Game $using:Game -Tools $using:Tools -Defs $using:Defs -Main $using:Main
        if ($LASTEXITCODE) { throw "Convert failed: $p ($LASTEXITCODE)" }
        Write-Host ("DONE  {0} in {1:N1}s" -f $p, $t.Elapsed.TotalSeconds)
        [pscustomobject]@{ Pack = $p; Seconds = [Math]::Round($t.Elapsed.TotalSeconds, 1) }
    } -ThrottleLimit 3
    $results | Format-Table -AutoSize
}

Write-Host "=== Combining erte-convergence-shs ==="
$tc = [Diagnostics.Stopwatch]::StartNew()
& (Join-Path $PSScriptRoot 'Combine.ps1') -Pack erte-convergence-shs -Tower $Tower -Main $Main -Game $Game -Tools $Tools -Defs $Defs
if ($LASTEXITCODE) { throw "Combine failed: $LASTEXITCODE" }
Write-Host ("DONE  erte-convergence-shs in {0:N1}s (total {1:N1}s)" -f $tc.Elapsed.TotalSeconds, $sw.Elapsed.TotalSeconds)
