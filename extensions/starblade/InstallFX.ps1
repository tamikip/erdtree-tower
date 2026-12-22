param([Parameter(Mandatory)]$Work,[Parameter(Mandatory)]$ProjectileArt)
$ErrorActionPreference='Stop'
$src=Join-Path $Work 'build/native/src'
$atlas=Join-Path $ProjectileArt 'terra-projectiles.rgba'
if((Get-Item -LiteralPath $atlas).Length -ne 4194304){throw 'Expected 1024x1024 RGBA'}
$files=@{}
function Set-TrialHook($file,$old,$new){
 if(!$files.ContainsKey($file)){$files[$file]=[IO.File]::ReadAllText("$src/$file.rs")}
 $text=$files[$file]
 if($text.Contains($new)){return}
 if($text.Split([string[]]@($old),[StringSplitOptions]::None).Length -ne 2){throw "Unexpected source in $file for $old"}
 $files[$file]=$text.Replace($old,$new)
}
Set-TrialHook tears 'static CAMERA:' 'pub(crate) static CAMERA:'
Set-TrialHook tears 'fn project(pos:' 'pub(crate) fn project(pos:'
Set-TrialHook lib 'mod dance_art;' "mod dance_art;`nmod terra_fx;"
Set-TrialHook lib 'dance_art::initialize(renderer);' "dance_art::initialize(renderer);`n        terra_fx::initialize(renderer);"
Set-TrialHook lib 'title_fx::draw(ui);' "title_fx::draw(ui);`n        terra_fx::draw(ui);"
$hook='super::charms::melee::tick(world,placed&&state.view.run.is_some());'
Set-TrialHook runtime $hook "$hook`n    super::terra_fx::tick(world,placed&&state.view.run.is_some());"
Copy-Item -LiteralPath $atlas,"$PSScriptRoot/terra_fx.rs","$PSScriptRoot/prism_art.rs" -Destination $src -Force
foreach($file in $files.Keys){[IO.File]::WriteAllText("$src/$file.rs",$files[$file])}
