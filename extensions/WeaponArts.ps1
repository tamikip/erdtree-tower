param(
 [Parameter(Mandatory)][ValidateSet('erte-shs','convergence-shs','erte-convergence','erte-convergence-shs')][string]$Pack,
 [Parameter(Mandatory)][string]$Root,
 [Parameter(Mandatory)][string]$OutputFile
)
$ErrorActionPreference='Stop'
$parts=$Pack.Split('-')
$hasShs='shs' -in $parts
$primary=if($hasShs){'shs'}else{'erte'}
$source=(Get-Item -LiteralPath "$Root/$primary/scene-assets/action/script/c0000.hks").FullName
$expected=if($hasShs){@('385811537D45077259BE4877E663A771E03E9D2983E79DFA8EC850B8432BD1D5','18F3A0F5D7B44EBC98011D83280910A3F7FC110446C52EF6FBAEC3ED63297929')}else{@('1F23BA36B0FC5901C1DA97AB23869DC41D7EB1CAE8FA1960327B4B36B28FE007')}
if((Get-FileHash -LiteralPath $source).Hash -notin $expected){throw "Unsupported $primary player script"}
if([IO.Path]::GetFullPath($OutputFile) -eq $source){throw 'Refusing to change the primary pack'}
$text=[IO.File]::ReadAllText($source)
$nl=if($text.Contains("`r`n")){"`r`n"}else{"`n"}
function Edit([string]$old,[string]$new){
 if($script:text.IndexOf($old,[StringComparison]::Ordinal) -lt 0 -or
    $script:text.IndexOf($old,[StringComparison]::Ordinal) -ne $script:text.LastIndexOf($old,[StringComparison]::Ordinal)){
  throw "Expected one HKS anchor: $old"
 }
 $script:text=$script:text.Replace($old,$new)
}
$lua=[IO.File]::ReadAllText("$PSScriptRoot/WeaponArts.lua").TrimEnd() -replace '\r?\n',$nl
$lua=$lua.Replace('TOWER_HAS_ERTE',('erte' -in $parts).ToString().ToLowerInvariant())
$lua=$lua.Replace('TOWER_HAS_CONVERGENCE',('convergence' -in $parts).ToString().ToLowerInvariant())
$entry='function GetSwordArtInfo()'
Edit $entry ($lua+$nl+$nl+$entry)
# Left-hand priority is evaluated before the game refreshes c_SwordArtsHand.
foreach($name in 'IsShieldArts','IsArrowStanceArts'){
 Edit "$name(weaponswordartid)" "$name(weaponswordartid, HAND_LEFT)"
}
$checks=[ordered]@{
 IsShieldArts='mode == "shield" or mode == "deflect"'
 IsArrowStanceArts='mode == "bow"'
 IsStanceArts='mode == "stance" or mode == "attack" or mode == "bow"'
 IsAttackStanceArts='mode == "attack"'
 IsRollingArts='mode == "step"'
 IsHalfBlendArts='mode == "blend" or mode == "deflect"'
}
foreach($name in $checks.Keys){
 $head="function $name(arts_id, hand)"
 Edit "function $name(arts_id)" ($head+$nl+'    local mode = TowerArtMode(arts_id, hand)'+$nl+
  '    if mode then return ('+$checks[$name]+') and TRUE or FALSE end')
}
$loop='index == 10 or index == 11 or index == 340 or index == 341 or index == 309'
Edit $loop ('index == 10 or index == 11 or index == 341 or index == 309 or '+
 '(index == 340 and TowerArtMode(index) ~= "stance") or (index == 121 and TowerArtMode(index) == "attack")')
if('convergence' -in $parts){
 # Hound Assault uses the default selector, even when another weapon changes the idle category.
 $head='function TowerArtMode(id, hand)'
 Edit $head ('route(36, 30, "hound", 170)'+$nl+$head)
 $single='if id == 268 and TowerArtMode(id) == "step" then return true end'
 Edit $single ('if id == 36 and TowerArtMode(id) == "hound" then return true end'+$nl+'    '+$single)
 $cat='function TowerArtCategory(id, idle, category)'
 Edit $cat ($cat+$nl+'    if id == 36 and TowerArtMode(id) == "hound" then return 0 end')
 $shield='elseif (style == HAND_LEFT_BOTH or style == HAND_RIGHT_BOTH) and IsShieldArts(arts_id) == TRUE then'
 Edit $shield ('elseif style == HAND_LEFT_BOTH and arts_id == 139 and TowerArtMode(arts_id) == "deflect" then'+$nl+
  '        request = SWORDARTS_REQUEST_RIGHT_NORMAL'+$nl+'    '+$shield)
}
if($hasShs){
 $gate='and env(GetEquipWeaponCategory, HAND_LEFT) ~= 57 and env(GetEquipWeaponCategory, HAND_LEFT) ~= 21'
 Edit $gate ($gate+' and not TowerSingleArt(arts_id)')
 if('convergence' -in $parts){
  foreach($suffix in 'button == ACTION_ARM_L2','GetVariable("IsEnoughArtPointsL2") == 1'){
   $anchor="if c_SwordArtsID == 384 and $suffix then"
   if($text.Contains($anchor)){
    Edit $anchor ('if c_SwordArtsID == 384 and TowerArtMode(384) ~= "normal" and '+$suffix+' then')
   }
  }
 }
 # Onslaught and Hound Assault need different selectors from SHS.
 $cat='arts_cat = GetSwordArtsDiffCategory(c_SwordArtsID, idle_cat, wep_cat)'
 if(!$text.Contains($cat)){throw 'Missing SHS category selector'}
 $text=$text.Replace($cat,'arts_cat = TowerArtCategory(c_SwordArtsID, idle_cat, wep_cat)')
}
[IO.File]::WriteAllBytes($OutputFile,[Text.Encoding]::UTF8.GetBytes($text))
