param(
 [Parameter(Mandatory)][ValidateSet('erte','convergence','shs')][string]$Pack,
 [Parameter(Mandatory)][string]$Source,
 [Parameter(Mandatory)][string]$Tower,
 [Parameter(Mandatory)][string]$Game,
 [Parameter(Mandatory)][string]$Tools,
 [Parameter(Mandatory)][string]$Defs,
 [string]$Main,
 [string]$Destination="$Tower/expansions"
)
$ErrorActionPreference='Stop'
if(!$Main){$Main=Split-Path -Parent $PSScriptRoot}
$Pack=$Pack.ToLowerInvariant()
foreach($exe in 'python','cargo','dotnet','robocopy'){Get-Command $exe -ErrorAction Stop | Out-Null}
python -c "from PIL import Image"
if($LASTEXITCODE){throw "Install Pillow before converting"}
$Source=(Get-Item -LiteralPath $Source).FullName
$Tower=(Get-Item -LiteralPath $Tower).FullName
$Main=(Get-Item -LiteralPath $Main).FullName
$Game=(Get-Item -LiteralPath $Game).FullName
$Tools=(Get-Item -LiteralPath $Tools).FullName
$Defs=(Get-Item -LiteralPath $Defs).FullName
$Destination=[IO.Path]::GetFullPath($Destination)
foreach($path in "$Tools/SoulsFormats.dll","$Defs/EquipParamWeapon.xml","$Tower/loader/bin/me3.exe","$Main/native/Cargo.lock"){
 if(!(Test-Path -LiteralPath $path -PathType Leaf)){throw "Missing input: $path"}
}
$final=Join-Path $Destination $Pack
if(Test-Path -LiteralPath $final){throw "Pack exists. Move it aside with its saves first: $final"}
if(Get-Process eldenring -ErrorAction SilentlyContinue){throw 'Exit Elden Ring before converting'}
$hashes=@{erte='B5A365E9411F190418FC54724538C7BD15C43C96F9EC69ADCE0C26F192182B61';convergence='548BF324D608FB7B48F28B3657FCD2AD41B08B251858847D6CE89663676DD226';shs='C8A8EDAD8DA694F8D4211E1818DFB0A085B111CBE6A0E6E15E83E819B2E37CA1'}
foreach($pair in @(@($Source,$hashes[$Pack]),@($Game,'B8CDAB84C0772F66811FDC5176A381877CA6657B37D420CC2C1562A90D63870E'))){
 if((Get-FileHash -LiteralPath "$($pair[0])/regulation.bin").Hash -ne $pair[1]){throw "Unsupported regulation: $($pair[0])"}
}
$mainHash=(Get-FileHash -LiteralPath "$Main/scene-assets/regulation.bin").Hash
if($mainHash -notin @(Get-Content -LiteralPath "$PSScriptRoot/main-regulations.txt" | ForEach-Object {$_.Split(' ')[0]})){throw "Unsupported main source: $Main"}
if(Test-Path -LiteralPath "$Main/atlas-parts/manifest.json" -PathType Leaf){
 foreach($atlas in (Get-Content -Raw -LiteralPath "$Main/atlas-parts/manifest.json" | ConvertFrom-Json).PSObject.Properties){
  $file="$Main/scene-assets/$($atlas.Name)"
  if(!(Test-Path -LiteralPath $file -PathType Leaf) -or (Get-FileHash -LiteralPath $file).Hash -ne $atlas.Value.sha256){
   throw "Icon atlas missing or outdated: $file. Run 'python distribution/atlas_parts.py restore' in the main source first."
  }
 }
}
function Copy-Tree($from,$to){
 robocopy $from $to /E /XJ /IS /IT /MT:16 /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
 if($LASTEXITCODE -ge 8){throw "Copy failed: $from"}
}
foreach($inputRoot in $Source,$Game,"$Main/scene-assets","$Tower/scene-assets","$Tower/loader"){
 if($final.StartsWith([IO.Path]::GetFullPath($inputRoot).TrimEnd('\')+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Nested output'}
}
$stage=$final+'.partial-'+[guid]::NewGuid().ToString('N')
foreach($mode in 'hi','low'){
 foreach($ext in 'tpfbhd','tpfbdt'){
  if(!(Test-Path -LiteralPath "$Tower/scene-assets/menu/$mode/00_solo.$ext")){throw 'Restore base assets with the launcher before converting'}
 }
}
New-Item -ItemType Directory -Path $stage | Out-Null
Write-Host $stage
foreach($d in 'scene-assets','loader'){Copy-Tree "$Tower/$d" "$stage/$d"}
Copy-Tree "$Main/scene-assets" "$stage/scene-assets"
# A pack runs on the original mod's behavior graph and motions. Main's own set (since 15bdd90) does not match it, see pools/Motions.cs.
Get-ChildItem -LiteralPath "$stage/scene-assets/chr" -File | Where-Object {$_.Name -match '^c0000(\.behbnd|_a[0-9]x\.anibnd)\.dcx$'} | Remove-Item
foreach($f in 'Tower.IconCodec.dll','preview.me3'){Copy-Item -LiteralPath "$Tower/$f" -Destination $stage}
Copy-Item -LiteralPath "$Main/Launch-Preview.ps1","$Main/distribution/Tower-Loader.ps1" -Destination $stage
$utf=New-Object System.Text.UTF8Encoding($false)
$profile=[IO.File]::ReadAllText("$stage/preview.me3")
if(!$profile.Contains('ER_TOWER_PREVIEW.sl2') -or !$profile.Contains("erdtree_tower_preview_v146.dll") -or !$profile.Contains("start_online = false")){throw 'Expected clean v146 preview profile'}
[IO.File]::WriteAllText("$stage/preview.me3",$profile.Replace('ER_TOWER_PREVIEW.sl2',"ER_TOWER_$($Pack.ToUpperInvariant()).sl2"),$utf)
[IO.File]::WriteAllText("$stage/asset-mode.txt",'full',$utf)
[IO.File]::WriteAllText("$stage/main.sha256",$mainHash,$utf)
$env:SFROOT=$Tools
$env:PATH="$Game;$Tools/x64;"+$env:PATH
if($Pack -eq 'shs'){
 & "$PSScriptRoot/shs/Apply.ps1" $Source $stage $Game $Tools $Defs $Main
}else{
 dotnet build "$PSScriptRoot/import/Import.csproj" -c Release --nologo
 if($LASTEXITCODE){throw 'Converter build failed'}
 dotnet "$PSScriptRoot/import/bin/Release/net10.0/Import.dll" $Pack $Source $Game "$stage/scene-assets" $Defs
 if($LASTEXITCODE){throw 'Import failed'}
 dotnet "$PSScriptRoot/import/bin/Release/net10.0/Import.dll" atlas $Source $Game "$stage/scene-assets" $Defs
 if($LASTEXITCODE){throw 'Atlas failed'}
 python "$PSScriptRoot/import/Icons.py" "$stage/scene-assets"
 if($LASTEXITCODE){throw 'Icons failed'}
}
$old=[Collections.Generic.HashSet[string]]::new([string[]][IO.File]::ReadAllLines("$Main/scene-assets/reward-catalog.txt"))
$delta=@([IO.File]::ReadAllLines("$stage/scene-assets/reward-catalog.txt")|Where-Object {!$old.Contains($_)})
if(!$delta.Count){throw 'Empty import'}
[IO.File]::WriteAllLines("$stage/changes.tsv",[string[]]$delta,$utf)
& "$PSScriptRoot/Finish.ps1" $stage $Main $Game $Pack $final $Defs $Source
if($Pack -eq 'convergence'){[IO.File]::WriteAllText("$Destination/convergence-source.txt",$Source,$utf)}
@{Main=$Main;Game=$Game;Tools=$Tools;Defs=$Defs} | ConvertTo-Json | Set-Content -LiteralPath "$Destination/build-paths.json" -Encoding utf8
