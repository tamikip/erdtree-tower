param([Parameter(Mandatory)][string]$Tower,[Parameter(Mandatory)][string]$InputsRoot)
$ErrorActionPreference='Stop'
$installer=Join-Path $Tower 'extensions/InstallGoals.ps1'
$temp=[IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$name='tower-goals.partial-'+[guid]::NewGuid().ToString('N')
$stage=New-Item -ItemType Directory -Path (Join-Path $temp $name)
try {
    $scriptDir=Join-Path $stage.FullName 'scene-assets/script'
    $null=New-Item -ItemType Directory -Path $scriptDir -Force
    Copy-Item -LiteralPath "$InputsRoot/shs/scene-assets/script/aicommon.luabnd.dcx" -Destination $scriptDir
    & $installer -Stage $stage.FullName -Pack 'erte-convergence-shs' -InputsRoot $InputsRoot
    if(@(Get-ChildItem -LiteralPath $scriptDir -File -Filter '*_battle.luabnd.dcx').Count -ne 160){throw 'Incomplete combined AI'}
    $hash=(Get-FileHash -LiteralPath "$scriptDir/aicommon.luabnd.dcx").Hash
    if($hash -notin '4659177A01236A9A42BBA9EE36D7B76372BD7CB7309E11664209FFB237C83167','AA82FA3DCEEE2791175E3EC57096EB6DBF8666D987DE44E7DB54D8CEE0E91752'){throw "Unexpected goals $hash"}
    $partial=Join-Path $stage.FullName 'incomplete'
    $scriptDir=Join-Path $partial 'scene-assets/script'
    $null=New-Item -ItemType Directory -Path $scriptDir -Force
    foreach($file in Get-ChildItem -LiteralPath "$InputsRoot/erte/scene-assets/script" -File -Filter '*_battle.luabnd.dcx'){
        if($file.Name -ne '402100_battle.luabnd.dcx'){Copy-Item -LiteralPath $file.FullName -Destination $scriptDir}
    }
    function Assert-Rejected([string]$reason){
        try { & $installer -Stage $partial -Pack 'erte' }
        catch { if($_.Exception.Message -like "$reason*"){return}; throw }
        throw "Expected rejection: $reason"
    }
    Copy-Item -LiteralPath "$InputsRoot/erte/scene-assets/script/aicommon.luabnd.dcx" -Destination $scriptDir -Force
    Assert-Rejected 'Incomplete battle scripts'
    [IO.File]::AppendAllText("$scriptDir/aicommon.luabnd.dcx",'invalid')
    Assert-Rejected 'Unknown AI override'
} finally {
    $target=(Resolve-Path -LiteralPath $stage.FullName).Path
    if($target -eq (Join-Path $temp $name) -and !($stage.Attributes -band [IO.FileAttributes]::ReparsePoint)){
        Remove-Item -LiteralPath $target -Recurse -Force
    }
}
