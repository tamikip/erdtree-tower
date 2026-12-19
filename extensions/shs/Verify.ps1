param($Result,$Source,$Tower)
$ErrorActionPreference='Stop'
if(!(Test-Path "$Result/preview.me3")){throw "Missing output"}
if((Get-Content "$Result/preview.me3" -Raw) -notmatch 'ER_TOWER_SHS.sl2'){throw "Save isolation"}
foreach($f in 'map','event','script'){
 foreach($a in Get-ChildItem "$Result/scene-assets/$f" -Recurse -File){
  if((Get-FileHash $a.FullName).Hash -ne (Get-FileHash ($Tower+$a.FullName.Substring($Result.Length))).Hash){throw $a.FullName}
 }
}
foreach($n in '0560','0570','0580','0581','0582'){
 $rel="parts/wp_a_$n.partsbnd.dcx"
 if((Get-FileHash "$Result/scene-assets/$rel").Hash -ne (Get-FileHash "$Source/$rel").Hash){throw $rel}
}
if(Test-Path "$Result/scene-assets/script/029999_battle.luabnd.dcx"){throw "AI leak"}
if(Get-ChildItem "$Result/dll" -Filter '*.dll'|Where-Object BaseName -notin @('SHSWeaponSwap','SHSTime','SHSProximityProbe','SHSHurtbox')){throw "Native plugin leak"}
if((Get-ChildItem "$Result/dll" -Filter '*.dll').Count -ne 4){throw "Incomplete plugins"}
if(!(Select-String -LiteralPath "$Result/scene-assets/spell-affix-bullets.tsv" -Pattern '^80020704\s10406000$')){throw 'Bullet mapping'}
if((Get-FileHash "$Result/scene-assets/action/script/c0000.hks").Hash -ne (Get-FileHash "$Source/action/script/c0000.hks").Hash){throw 'Script mismatch'}
python "$PSScriptRoot/HudScale.py" "$Source/menu/01_000_fe.gfx" "$Result/scene-assets/menu/01_000_fe.gfx" --verify
if($LASTEXITCODE){throw "Scaled HUD mismatch"}
foreach($n in '01_001_fe_soul.gfx'){
 if((Get-FileHash "$Result/scene-assets/menu/$n").Hash -ne (Get-FileHash "$Source/menu/$n").Hash){throw "HUD mismatch: $n"}
}
foreach($n in '05_000_title.gfx','05_001_title_logo.gfx','02_055_detailstatus_weapon1.gfx'){
 if((Get-FileHash "$Result/scene-assets/menu/$n").Hash -ne (Get-FileHash "$Tower/scene-assets/menu/$n").Hash){throw "Tower UI mismatch: $n"}
}
$reward=Get-Content -LiteralPath "$Result/scene-assets/reward-details.tsv" -Encoding UTF8
$seen=@{}
foreach($id in 45001..45009){
 $file=Get-Item "$Result/scene-assets/reward-icons/$id.rgba"
 $hash=(Get-FileHash $file.FullName).Hash
 if($file.Length -ne 102400 -or $seen[$hash] -or !($reward -match "^\d+\s+$id\s+")){throw "Reward icon $id"}
 $seen[$hash]=$true
}
'PASS'
