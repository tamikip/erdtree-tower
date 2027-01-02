param(
    [ValidateSet('Solo', 'Seamless')][string]$Mode = 'Seamless',
    [ValidateSet('ME3', 'YAFSML')][string]$Loader = 'ME3',
    [ValidateSet('Auto', 'Steam', 'OnlineFix')][string]$Network = 'Auto',
    [string]$GameDir,
    [switch]$CheckOnly,
    [string]$PartyConfig,
    [string]$Expansion,
    [string]$ExpansionVersion,
    [switch]$LegacyProfile,
    [ValidateSet('base','erte','convergence','shs','erte-shs','convergence-shs','none','auto')][string]$PreviousProfile='auto',
    # Launcher use: write the failure message here so it can be shown without a console window
    [string]$ErrorFile
)
$ErrorActionPreference = 'Stop'
trap {
    $failure=$_
    $source=[IO.Path]::GetFileName($failure.InvocationInfo.ScriptName)
    $message=$failure.Exception.Message
    if ($source) { $message+=" [$source line $($failure.InvocationInfo.ScriptLineNumber)]" }
    [Console]::Error.WriteLine($message)
    if ($ErrorFile) { [IO.File]::WriteAllText($ErrorFile, $message, (New-Object Text.UTF8Encoding($false))) }
    exit 1
}
foreach ($module in @('Microsoft.PowerShell.Management','Microsoft.PowerShell.Utility')) {
    Import-Module ([IO.Path]::Combine($PSHOME,'Modules',$module,($module + '.psd1'))) -ErrorAction Stop
}
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$pathFile = Join-Path $PSScriptRoot 'GamePath.txt'
if (-not $GameDir -and (Test-Path -LiteralPath $pathFile)) {
    $GameDir = [IO.File]::ReadAllText($pathFile).Trim()
}
if (-not $GameDir) {
    if ($CheckOnly) { throw 'Specify -GameDir or create GamePath.txt first.' }
    $GameDir = Read-Host 'Paste the Game folder path containing eldenring.exe'
}
$GameDir = $GameDir.Trim().Trim('"')
if (-not (Test-Path -LiteralPath (Join-Path $GameDir 'eldenring.exe') -PathType Leaf)) {
    throw 'Invalid GameDir: select the Game folder containing eldenring.exe.'
}
$GameDir = (Resolve-Path -LiteralPath $GameDir).Path
if ($Network -eq 'Auto') {
    . (Join-Path $PSScriptRoot 'Tower-Network.ps1')
    $Network = Get-TowerNetwork $GameDir
}
$useMain = !$LegacyProfile -and !$PartyConfig
if ($useMain) {
    if (!$PSBoundParameters.ContainsKey('PreviousProfile')) {
        if ($Expansion -in @('shs','erte-shs','convergence-shs','erte','convergence')) { $PreviousProfile = $Expansion }
    }
    $Expansion = if ($Expansion -in @('shs','erte-shs','convergence-shs','erte-convergence-shs')) {'erte-convergence-shs'} else {'erte-convergence'}
    $Loader = 'ME3'
    $profileDir = Join-Path $PSScriptRoot "expansions\$Expansion"
    if ($CheckOnly -and !(Test-Path -LiteralPath "$profileDir\pack.id" -PathType Leaf)) {
        throw 'Main content missing. Open ErdtreeTowerLauncher.exe to prepare it.'
    }
}
$launcher = 'Launch-Seamless-Tower.ps1'
$entry = Join-Path $PSScriptRoot $launcher
$options = @{GameDir=$GameDir;Loader=$Loader;Network=$Network}
if($Expansion){$options.Expansion=$Expansion;$options.ExpansionVersion=$ExpansionVersion}
if ($PartyConfig) {
    $options.PartyConfig=$PartyConfig
}
if ($CheckOnly) { & $entry @options -CheckOnly; return }
$launchGuard=$null
try {
    try {
        $launchGuard=[IO.File]::Open((Join-Path $PSScriptRoot '.tower-launch.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    } catch [IO.IOException] {
        if (($_.Exception.HResult -band 0xffff) -in @(32,33)) { throw '已有启动任务正在运行，请等待资源准备或游戏启动完成，勿重复启动。' }
        throw
    }
    if ($useMain -and !(Test-Path -LiteralPath "$profileDir\pack.id" -PathType Leaf)) {
        $combine = Join-Path $PSScriptRoot 'extensions\Combine-User.ps1'
        if (!(Test-Path -LiteralPath $combine -PathType Leaf)) {
            throw '主包内容和合并脚本缺失，请打开启动器校验并修复文件。'
        }
        & $combine -Pack $Expansion -Tower $PSScriptRoot -Game $GameDir
        if (!(Test-Path -LiteralPath "$profileDir\pack.id" -PathType Leaf)) {
            throw '主包合并未完成，请在启动器校验并修复文件。'
        }
    }
    if ($Expansion -in @('erte','erte-shs','erte-convergence','erte-convergence-shs')) {
        $profileDir = Join-Path $PSScriptRoot "expansions\$Expansion"
        $assets = Join-Path $profileDir 'scene-assets'
        . "$PSScriptRoot\Tower-Loader.ps1"
        $motionHash = Repair-TowerTitleAnimation $PSScriptRoot $profileDir $GameDir
        if ($Expansion -in @('erte','erte-convergence') -and $motionHash -in @(
            '5A02FAA2802DA16D06021CF1C8AA387B4EB9CC78530C20AEB1737379F59213A3',
            '1DA5FA559035D56873445C02B5FD6E882087439C9CC31A5993F8FDD8CBC228D2')) {
            $runtime = Join-Path $PSScriptRoot 'extensions\runtime'
            $oldPath = $env:PATH
            try {
                $env:PATH = "$GameDir;$runtime;$oldPath"
                & "$runtime\TowerConverter.exe" run Combine.dll repair-erte-roll $assets
                if ($LASTEXITCODE) { throw '重负重翻滚动作修复失败，请在启动器校验并修复文件。' }
            } finally { $env:PATH = $oldPath }
        }
        $chr = Join-Path $assets 'chr'
        # Skip the converter on current packs. Roster checks the embedded FLVER hashes before writing.
        $oldSizes = @{ 9385 = @(591904,763746); 9386 = @(764256,898658); 9387 = @(785152,971689) }
        foreach ($id in $oldSizes.Keys) {
            $model = [IO.FileInfo]::new((Join-Path $chr "c$id.chrbnd.dcx"))
            if (!$model.Exists -or $model.Length -notin $oldSizes[$id]) { continue }
            foreach ($dir in @($profileDir,$assets,$chr)) {
                if ([IO.File]::GetAttributes($dir) -band [IO.FileAttributes]::ReparsePoint) { throw 'Linked deacon asset directory' }
            }
            $runtime = Join-Path $PSScriptRoot 'extensions\runtime'
            $oldPath = $env:PATH
            try {
                $env:PATH = "$GameDir;$runtime;$oldPath"
                & "$runtime\TowerConverter.exe" run Roster.dll deacon-materials $assets $assets
                if ($LASTEXITCODE) { throw '主教模型修复失败，请在启动器校验并修复文件。' }
            } finally { $env:PATH = $oldPath }
            break
        }
    }
    if ($useMain -and $PreviousProfile -ne 'none') {
        & $entry @options -CheckOnly | Out-Null
        try {
            & "$PSScriptRoot\extensions\Import-MainSave.ps1" -Tower $PSScriptRoot -Pack $Expansion -Previous $PreviousProfile -Network $Network
        } catch [IO.InvalidDataException] {
            if ($PreviousProfile -ne 'auto' -or !$ErrorFile) { throw }
            [IO.File]::WriteAllText($ErrorFile, $_.Exception.Message, [Text.UTF8Encoding]::new($false))
            exit 42
        }
    }
    [IO.File]::WriteAllText($pathFile, $GameDir, (New-Object Text.UTF8Encoding($true)))
    & $entry @options
} finally {
    if($launchGuard){$launchGuard.Dispose()}
}
