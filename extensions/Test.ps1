param($Paths)
$ErrorActionPreference='Stop'
foreach($id in 'erte','convergence','shs','erte-shs','convergence-shs','erte-convergence','erte-convergence-shs'){
 if(Test-Path -LiteralPath "$Paths/$id"){
  if((Get-FileHash -LiteralPath "$Paths/$id/tower_transmog.dll").Hash -ne '20877807518274BD8A3CDAE6748BC7E4C9405849591E46FD8AF30E401CE90DCB'){throw "Missing or invalid transmog engine: $id"}
 }
}
foreach($id in 'erte','convergence','erte-shs','convergence-shs','erte-convergence','erte-convergence-shs'){
 if(Test-Path -LiteralPath "$Paths/$id"){
  python -X utf8 "$PSScriptRoot/pools/Check.py" $id "$Paths/$id"
  if($LASTEXITCODE){throw "Invalid expansion pools: $id"}
 }
}
foreach($id in 'erte','convergence','shs') {
 $dir=Join-Path $Paths $id
 if([IO.File]::ReadAllText("$dir/pack.id").Trim() -cne $id){throw $id}
 $profile=[IO.File]::ReadAllText("$dir/preview.me3")
 if(!$profile.Contains("ER_TOWER_$($id.ToUpperInvariant()).sl2") -or !$profile.Contains("start_online = false")){throw "Save isolation: $id"}
 foreach($name in 'regulation.bin','reward-catalog.txt','reward-details.tsv'){
  if(!(Test-Path -LiteralPath "$dir/scene-assets/$name" -PathType Leaf)){throw $name}
 }
 if(!(Select-String -LiteralPath "$dir/changes.tsv" -Pattern '^weapon\|')){throw "Missing weapons: $id"}
 if($id -ne 'shs' -and !(Select-String -LiteralPath "$dir/changes.tsv" -Pattern '^(sorcery|incantation)\|')){throw "Missing spells: $id"}
}
foreach($id in 'erte-convergence','erte-shs','convergence-shs','erte-convergence-shs'){
 if(Test-Path -LiteralPath "$Paths/$id"){
  python -X utf8 "$PSScriptRoot/VerifyCombination.py" $Paths $id "$Paths/$id"
  if($LASTEXITCODE){throw "Invalid pack: $id"}
 }
}
