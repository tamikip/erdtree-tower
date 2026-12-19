param([Parameter(Mandatory)][string]$Stage,[Parameter(Mandatory)][string]$Pack)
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
$present=@(Get-ChildItem -LiteralPath $dir.FullName -File -Filter '*_battle.luabnd.dcx')
if($present.Count -ne $ids.Count){throw "Unexpected battle script count for $Pack"}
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
if(Test-Path -LiteralPath $dest){
    if(((Get-Item -LiteralPath $dest).Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        (Get-FileHash -LiteralPath $dest).Hash -notin $hashes.Values){throw 'Unknown AI override; refusing to overwrite'}
}
Copy-Item -LiteralPath $source -Destination $dest -Force
if((Get-FileHash -LiteralPath $dest).Hash -ne $hashes[$kind]){throw 'Battle goal readback failed'}
Write-Output "Registered $($ids.Count) battle scripts: $Pack"
