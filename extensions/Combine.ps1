param(
 [Parameter(Mandatory)][ValidateSet('erte-convergence','erte-shs','convergence-shs','erte-convergence-shs')][string]$Pack,
 [string]$Tower,
 [string]$Main,[string]$Game,[string]$Tools,[string]$Defs
)
$ErrorActionPreference='Stop'
if(!$Tower){$Tower=Split-Path -Parent $PSScriptRoot}
$Pack=$Pack.ToLowerInvariant()
$Tower=(Get-Item -LiteralPath $Tower).FullName
$root="$Tower/expansions"
$final="$root/$Pack"
$codes=@{'erte-convergence'='ERC';'erte-shs'='ERS';'convergence-shs'='CS';'erte-convergence-shs'='ECS'}
if(Test-Path -LiteralPath $final){
 if((Get-Content -LiteralPath "$final/pack.id" -Raw) -cne $Pack){throw 'Invalid pack, move aside before rebuilding'}
 Write-Host "Cached: $Pack";return
}
if(Get-Process eldenring -ErrorAction SilentlyContinue){throw 'Exit Elden Ring before generating a new combination'}
if(!$Main){
 $cfg=Get-Content -LiteralPath "$root/build-paths.json" -Raw -Encoding utf8 | ConvertFrom-Json
 $Main=$cfg.Main;$Game=$cfg.Game;$Tools=$cfg.Tools;$Defs=$cfg.Defs
}
$known=@(Get-Content -LiteralPath "$PSScriptRoot/main-regulations.txt" | ForEach-Object {$_.Split(' ')[0]})
$mainHash=(Get-FileHash -LiteralPath "$Main/scene-assets/regulation.bin").Hash
if($mainHash -notin $known){throw "Unsupported main source: $Main"}
# Packs converted before main.sha256 existed all come from 6346d07.
function Get-PackMain($dir){
 if(Test-Path -LiteralPath "$dir/main.sha256" -PathType Leaf){[IO.File]::ReadAllText("$dir/main.sha256").Trim()}else{$known[0]}
}
$packs=@('shs','erte','convergence' | Where-Object {$_ -in $Pack.Split('-')})
$inputs=$root
if(Test-Path -LiteralPath "$root/.merge-inputs" -PathType Container){$inputs="$root/.merge-inputs"}
foreach($id in $packs){
 if((Get-Content -LiteralPath "$inputs/$id/pack.id" -Raw) -cne $id){throw "Incomplete pack $id"}
 if((Get-PackMain "$inputs/$id") -ne $mainHash){throw "Pack $id was converted from another main source. Convert it again with $Main first"}
}
$env:SFROOT=$Tools
$env:PATH="$Game;$Tools/x64;"+$env:PATH
$build=[IO.File]::Open("$root/.combine.lock",'OpenOrCreate','ReadWrite','None')
try {
$stage=$final+'.partial-'+[guid]::NewGuid().ToString('N')
$primary=$packs[0]
$donors=@($packs | Select-Object -Skip 1)
if($Pack -eq 'erte-convergence-shs' -and (Test-Path -LiteralPath "$inputs/erte-shs/pack.id") -and (Get-Content -LiteralPath "$inputs/erte-shs/pack.id" -Raw) -ceq 'erte-shs' -and (Get-PackMain "$inputs/erte-shs") -eq $mainHash){
 $primary='erte-shs';$donors=@('convergence')
}
$base="$inputs/$primary"
Write-Host "Primary: $primary; output: $stage"
Write-Output 'PACK_STEP copy'
dotnet build "$PSScriptRoot/combine/Combine.csproj" -c Release --nologo
if($LASTEXITCODE){throw 'Build failed'}
New-Item -ItemType Directory -Path $stage | Out-Null
[IO.File]::WriteAllText("$stage/main.sha256",$mainHash)
foreach($dir in 'scene-assets','loader','dll'){
 if(!(Test-Path -LiteralPath "$base/$dir")){continue}
 robocopy "$base/$dir" "$stage/$dir" /E /XJ /MT:16 /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
 if($LASTEXITCODE -ge 8){throw "Copy failed $dir"}
}
foreach($file in 'asset-mode.txt','Tower.IconCodec.dll','Launch-Preview.ps1','Tower-Loader.ps1','changes.tsv','merge-report.txt','remaps.tsv'){
 if(Test-Path -LiteralPath "$base/$file"){Copy-Item -LiteralPath "$base/$file" -Destination $stage}
}
$profile=[IO.File]::ReadAllText("$base/preview.me3")
if($profile -notmatch '(?m)^savefile = "ER_TOWER_[A-Z]+\.sl2"\s*$' -or !$profile.Contains('start_online = false')){throw 'Invalid offline profile'}
$profile=$profile -replace 'ER_TOWER_[A-Z]+\.sl2',"ER_TOWER_$($codes[$Pack]).sl2"
[IO.File]::WriteAllText("$stage/preview.me3",$profile)
foreach($donor in $donors){
 Write-Output 'PACK_STEP params'
 $tool="$PSScriptRoot/combine/bin/Release/net10.0/Combine.dll"
 $argsList=@("$Main/scene-assets","$inputs/$donor/scene-assets","$stage/scene-assets",$Defs)
 dotnet $tool @argsList
 if($LASTEXITCODE){throw "Param merge failed: $donor"}
 Write-Output 'PACK_STEP icons'
 dotnet $tool @argsList assets
 if($LASTEXITCODE){throw "Asset merge failed: $donor"}
}
# Recreate from the clean primary, including when copying a cached two-pack.
& "$PSScriptRoot/WeaponArts.ps1" -Pack $Pack -Root $inputs -OutputFile "$stage/scene-assets/action/script/c0000.hks"
if($Pack -eq 'erte-convergence'){
 dotnet $tool classic-combat "$Main/scene-assets" "$stage/scene-assets"
 if($LASTEXITCODE){throw 'Classic combat conversion failed'}
}
if($Pack -like 'erte-convergence*'){
 Write-Output 'PACK_STEP routing'
 dotnet build "$PSScriptRoot/routing/Routing.csproj" -c Release --nologo
 if($LASTEXITCODE){throw 'Routing tool build failed'}
 dotnet "$PSScriptRoot/routing/bin/Release/net10.0/Routing.dll" $Main $inputs $stage $Defs
 if($LASTEXITCODE){throw 'Weapon behavior verification failed'}
}
$rows=@(Get-Content -LiteralPath "$stage/changes.tsv" -Encoding utf8)
$count=0
foreach($id in $packs){$count+=@(Get-Content -LiteralPath "$inputs/$id/changes.tsv").Count}
$keys=@($rows | ForEach-Object {$c=$_.Split('|');($c[0] -replace 'sorcery|incantation','spell')+'|'+$c[1]} | Sort-Object -Unique)
if($keys.Count -ne $count -or $rows.Count -ne $count){throw 'Reward count or ID conflict'}
Write-Output 'PACK_STEP compile'
& "$PSScriptRoot/Finish.ps1" $stage $Main $Game $Pack $final $Defs -InputsRoot $inputs
}finally{$build.Dispose()}
