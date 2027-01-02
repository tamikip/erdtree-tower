param($stage,$Main,$Game,$Pack,$final,$Defs,$Source,$InputsRoot=(Split-Path $stage))
$ErrorActionPreference='Stop'
$target=Join-Path (Split-Path $stage) '.cargo-target'
if($stage -notlike '*.partial-*'){throw 'Expected an unpublished stage'}
if($Pack -ne 'shs'){
 Write-Output 'PACK_STEP pools'
 $out="$stage/.pools"
 & "$PSScriptRoot/pools/Build.ps1" $stage $Main $Pack $Defs $Source $out
 robocopy $out "$stage/scene-assets" /E /IS /IT /MOV /XJ /MT:16 /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
 if($LASTEXITCODE -ge 8){throw 'Copying pools failed'}
 if($Pack.Split('-') -contains 'erte'){
  $donor=if($Pack -eq 'erte'){$Source}else{Join-Path $InputsRoot 'erte/scene-assets'}
  $supplies="$stage/.supplies"
  dotnet "$PSScriptRoot/pools/bin/Release/net10.0/Pools.dll" $Pack $stage "$Main/scene-assets" $donor $Defs $supplies supplies
  if($LASTEXITCODE){throw "Supply generation failed: $Pack"}
  robocopy $supplies "$stage/scene-assets" /E /IS /IT /MOV /XJ /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
  if($LASTEXITCODE -ge 8){throw 'Copying supplies failed'}
 }
}else{
 $env:TowerMain=$Main
 dotnet build "$PSScriptRoot/pools/Pools.csproj" -c Release --nologo
 if($LASTEXITCODE){throw 'Challenge switch tool build failed'}
}
$switchOut="$stage/.challenge-switch"
dotnet "$PSScriptRoot/pools/bin/Release/net10.0/Pools.dll" $Pack $stage "$Main/scene-assets" - $Defs $switchOut switch
if($LASTEXITCODE){throw 'Challenge switch generation failed'}
robocopy $switchOut "$stage/scene-assets" /E /IS /IT /MOV /XJ /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
if($LASTEXITCODE -ge 8){throw 'Copying challenge switch failed'}
$motions="$stage/.motions"
dotnet "$PSScriptRoot/pools/bin/Release/net10.0/Pools.dll" $Pack $stage "$Main/scene-assets" - $Defs $motions motions
if($LASTEXITCODE){throw 'Cast motion check failed'}
robocopy $motions "$stage/scene-assets" /E /IS /IT /MOV /XJ /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
if($LASTEXITCODE -ge 8){throw 'Copying the reward catalog failed'}
& "$PSScriptRoot/InstallGoals.ps1" -Stage $stage -Pack $Pack -InputsRoot $InputsRoot
if($Pack -like 'erte-convergence*' -and (Test-Path -LiteralPath "$stage/scene-assets/roster.tsv")){
 dotnet "$PSScriptRoot/combine/bin/Release/net10.0/Combine.dll" erte-enemies "$stage/scene-assets"
 if($LASTEXITCODE){throw 'ERTE enemy conversion failed'}
}
if($Pack -ne 'shs'){
 dotnet "$PSScriptRoot/combine/bin/Release/net10.0/Combine.dll" profile-repair "$stage/scene-assets" $Pack $Defs "$InputsRoot/erte-convergence/scene-assets" "$InputsRoot/convergence/scene-assets" "$InputsRoot/erte/scene-assets" $Source
 if($LASTEXITCODE){throw 'Profile material and armor verification failed'}
}
& "$PSScriptRoot/BuildNative.ps1" $stage $Main $Pack
Copy-Item -LiteralPath "$target/release/erdtree_tower_preview.dll" -Destination "$stage/erdtree_tower_preview_v146.dll"
if(Test-Path "$PSScriptRoot/local-v146/$Pack/sha256.json"){
 python -B -X utf8 "$PSScriptRoot/LocalV146.py" $Pack $stage
 if($LASTEXITCODE){throw "v146 patch verification failed: $Pack"}
}
$transmog=Join-Path (Split-Path $PSScriptRoot) 'tower_transmog.dll'
if((Get-FileHash -LiteralPath $transmog).Hash -ne '20877807518274BD8A3CDAE6748BC7E4C9405849591E46FD8AF30E401CE90DCB'){throw 'Unexpected v146 transmog engine'}
Copy-Item -LiteralPath $transmog -Destination "$stage/tower_transmog.dll"
if($Pack -ne 'shs'){
 python -X utf8 "$PSScriptRoot/pools/Check.py" $Pack $stage
 if($LASTEXITCODE){throw "Pool runtime verification failed: $Pack"}
}
& "$stage/Launch-Preview.ps1" -GameDir $Game -CheckOnly
if($Pack.Contains('-')){
 Write-Output 'PACK_STEP verify'
 python -X utf8 "$PSScriptRoot/VerifyCombination.py" (Split-Path $stage) $Pack $stage
 if($LASTEXITCODE){throw 'Combination verification failed'}
}
if(!(Select-String -LiteralPath "$stage/changes.tsv" -Pattern '^weapon\|')){throw 'Weapon conversion incomplete'}
if($Pack -ne 'shs' -and !(Select-String -LiteralPath "$stage/changes.tsv" -Pattern '^(sorcery|incantation)\|')){throw 'Spell conversion incomplete'}
[IO.File]::WriteAllText("$stage/pack.id",$Pack)
[IO.Directory]::Move($stage,$final)
Write-Host "Ready: $final"
