param([Parameter(Mandatory)][string]$Stage,[Parameter(Mandatory)][string]$Pack,[string]$InputsRoot)
$ErrorActionPreference='Stop'
if($Stage -notlike '*.partial-*'){throw 'Only unpublished expansion stages can receive battle goals'}
$dir=Get-Item -LiteralPath "$Stage/scene-assets/script"
foreach($folder in $dir,$dir.Parent,$dir.Parent.Parent){
    if($folder.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Linked expansion stage'}
}
$ids=@(490000,750000,751000,752000,753000,756000,758000,760000,761000,762000,765000,766000)
$kind='erte'
if($Pack.Split('-') -contains 'convergence'){
    $kind='combined'
    $ids+=@(210500,250100,315500,340100,348000,365500,390020,391100,392000,516500,565100,710100,710200)
}
$registries=@()
if($InputsRoot -and $Pack.Contains('-')){
    foreach($part in $Pack.Split('-')){
        $src=Join-Path $InputsRoot "$part/scene-assets"
        $registries+=Join-Path $src 'script/aicommon.luabnd.dcx'
        if(Test-Path -LiteralPath "$src/roster-files.txt"){
            foreach($line in [IO.File]::ReadLines("$src/roster-files.txt")){
                if($line -match '^script/\d+_(battle|logic)\.luabnd\.dcx$' -and !(Test-Path -LiteralPath "$src/$line" -PathType Leaf)){throw "Missing roster AI: $line"}
            }
        }
        foreach($file in Get-ChildItem -LiteralPath "$src/script" -File){
            if($file.Name -notmatch '^\d+_(battle|logic)\.luabnd\.dcx$'){continue}
            $target=Join-Path $dir.FullName $file.Name
            if(!$file.Length -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Invalid AI: $file"}
            if(!(Test-Path -LiteralPath $target)){[IO.File]::Copy($file.FullName,$target)}
            elseif((Get-FileHash -LiteralPath $target).Hash -ne (Get-FileHash -LiteralPath $file.FullName).Hash){throw "Conflicting AI: $file"}
        }
    }
}
$present=@(Get-ChildItem -LiteralPath $dir.FullName -File -Filter '*_battle.luabnd.dcx')
foreach($id in $ids){
    $f=Get-Item -LiteralPath (Join-Path $dir.FullName "${id}_battle.luabnd.dcx")
    if(!$f.Length){throw "Missing battle script $id"}
}
$hashes=@{
    erte='38A2D626C0E6DC991ECBDE143C6BA55FEDD1022461DA37A41E3026C2D9C07F8F'
    combined='D1BB31B1FAD41B40355343D97F54D3552A5CFBC3FDFE7A3F7B5D44B967382A05'
}
$source=Join-Path $PSScriptRoot "goals-$kind.dcx"
$dest=Join-Path $dir.FullName 'aicommon.luabnd.dcx'
if((Get-FileHash -LiteralPath $source).Hash -ne $hashes[$kind]){throw "Invalid battle goals for $Pack"}
$battleCounts=@{
    '9C964B897E0097C032A12E2DB56E6334288DF9D23879162BF4E9111EE8529927'=35
    'FEBC5CB3A067961CCF9B39B41DF7749A63308E7C92E11E772169FD38B61D7515'=137
    '2FF2A670BF371480EA67338CA21F72DD4EF4ED34AE90E39FEDF9874A2725ED33'=137
}
if(Test-Path -LiteralPath $dest){$registries+=$dest}
$extra=@(foreach($path in $registries){
    $hash=(Get-FileHash -LiteralPath $path).Hash
    if(((Get-Item -LiteralPath $path).Attributes -band [IO.FileAttributes]::ReparsePoint) -or ($hash -notin $hashes.Values -and !$battleCounts.ContainsKey($hash))){throw "Unknown AI override: $path ($hash)"}
    if($battleCounts.ContainsKey($hash)){
        if(($path -ne $dest -or !$Pack.Contains('-')) -and @(Get-ChildItem -LiteralPath (Split-Path $path) -File -Filter '*_battle.luabnd.dcx').Count -ne $battleCounts[$hash]){throw "Incomplete battle scripts: $path"}
        $path
    }
})
if($present.Count -gt $ids.Count -and !$extra.Count){throw "Missing expanded AI registry for $Pack"}
$tmp="$dest.$([guid]::NewGuid().ToString('N'))"
if($extra.Count -and $registries.Count -gt 1){
    if(Test-Path -LiteralPath "$PSScriptRoot/runtime/TowerConverter.exe"){
        & "$PSScriptRoot/runtime/TowerConverter.exe" run Combine.dll goals $tmp $source @extra
    }else{
        dotnet "$PSScriptRoot/combine/bin/Release/net10.0/Combine.dll" goals $tmp $source @extra
    }
    if($LASTEXITCODE){throw "Battle goal merge failed: $Pack"}
}else{
    if($extra.Count){$source=$extra[0]}
    [IO.File]::Copy($source,$tmp)
}
if([IO.File]::Exists($dest)){[IO.File]::Replace($tmp,$dest,"$tmp.old");[IO.File]::Delete("$tmp.old")}else{[IO.File]::Move($tmp,$dest)}
Write-Output "Registered $($present.Count) battle scripts: $Pack"
