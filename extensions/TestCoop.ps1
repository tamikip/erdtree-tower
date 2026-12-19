param($Tower,$Game,$Launcher)
$ErrorActionPreference='Stop'
$assembly=[Reflection.Assembly]::LoadFrom($Launcher)
$method=$assembly.GetType('Tower.Launcher.Expansion').GetMethod('NetworkVersion',[Reflection.BindingFlags]'Static,NonPublic')
$used=@{}
$all=@('erte','convergence','shs','erte-convergence','erte-shs','convergence-shs','erte-convergence-shs')
foreach($id in $all){
 $key=$method.Invoke($null,@($Tower,$id))
 $result=& "$Tower/Start-Tower.ps1" -Expansion $id -ExpansionVersion $key -CheckOnly -Network Steam -GameDir $Game
 $dir=Join-Path $Tower "expansions/$id"
 if($result.ExpansionVersion -cne $key -or $used[$result.SaveExtension] -or !$result.SaveExtension.StartsWith("ertmp")){throw "Version or save extension error: $id"}
 if(($result.ExtraNatives -eq 4) -ne $id.Contains('shs')){throw "Missing native: $id"}
 $used[$result.SaveExtension]=1
 foreach($file in 'regulation.bin','arenas-resources.txt','enemy-pools.txt','boss-pool.txt','battlefields.txt','party-dlc-slots.tsv','party-extra-slots.tsv','party-pool-slots.tsv','hidden-road-resources.txt','event-hosts.txt','party-services.txt'){
  if(!(Test-Path -LiteralPath "$dir/scene-assets/$file")){throw "Missing $file"}
 }
 Write-Host $id $result.SaveExtension $result.ExpansionVersion
}
$result=& "$Tower/Start-Tower.ps1" -GameDir $Game -Network Steam -CheckOnly
if($result.SaveExtension -ne 'ertowercoop'){throw "Base save"}
Write-Host 'BASE OK'
