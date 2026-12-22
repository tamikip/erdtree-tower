param([Parameter(Mandatory)]$Work)
$ErrorActionPreference='Stop'
$src=Join-Path $Work 'build/native/src'
function Set-PrismHook($file,$old,$new){
 $path="$src/$file.rs"
 $text=[IO.File]::ReadAllText($path)
 if($text.Contains($new)){return}
 if($text.Split([string[]]@($old),[StringSplitOptions]::None).Length -ne 2){throw "Unexpected source in $file for $old"}
 [IO.File]::WriteAllText($path,$text.Replace($old,$new))
}
Copy-Item -LiteralPath "$PSScriptRoot/prism.rs" -Destination $src -Force
Set-PrismHook embers 'super::charms::tick(world,key,foes,party);' "super::charms::tick(world,key,foes,party);`n        super::charms::prism::combat(world,foes,held,keeper);"
Set-PrismHook embers 'resonance_active(&embers,spirit_alive)' 'resonance_active(&embers,spirit_alive||super::charms::prism::active())'
Set-PrismHook embers 'let by_spirit=killed_by_spirit(' 'let by_spirit=super::charms::prism::take_kill(handle)||killed_by_spirit('
Set-PrismHook embers 'let lone_king=has(Ember::SpiritCommand)&&super::spirits::local_living_group_count(world)==1;' 'let lone_king=has(Ember::SpiritCommand)&&!super::charms::prism::active()&&super::spirits::local_living_group_count(world)==1;'
Set-PrismHook inscriptions 'Class::Confessor=>s.groups=super::spirits::local_living_group_count(world),' 'Class::Confessor=>s.groups=super::spirits::local_living_group_count(world)+usize::from(super::charms::prism::active()),'
$hook='pub fn sync_spirits(world:&mut eldenring::cs::WorldChrMan,wanted:u16) {'
Set-PrismHook inscriptions $hook "$hook`n    super::charms::prism::traits(wanted);"
$hook='super::charms::observe(attacker_handle,chr.field_ins_handle,ids(packet).1);'
Set-PrismHook damage $hook "$hook`n    if chr.modules.data.hp<=0&&ids(packet).1==super::charms::prism::ID {super::charms::prism::kill(attacker_handle,chr.field_ins_handle);}"
