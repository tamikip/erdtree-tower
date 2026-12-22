param([Parameter(Mandatory)]$Work,[Parameter(Mandatory)]$Assets)
$ErrorActionPreference='Stop'
$src=Join-Path $Work 'build/native/src'
function Set-TrialQualityHook($file,$old,$new){
 $path="$src/$file.rs"
 $text=[IO.File]::ReadAllText($path)
 if($text.Contains($new)){return}
 if($text.Split([string[]]@($old),[StringSplitOptions]::None).Length -ne 2){throw "Unexpected source in $file for $old"}
 [IO.File]::WriteAllText($path,$text.Replace($old,$new))
}
if([IO.File]::ReadAllLines("$Assets/terra-legendary.tsv").Count -ne 21){throw 'Missing trial items'}
Copy-Item -LiteralPath "$PSScriptRoot/terra_legendary.rs","$Assets/terra-legendary.tsv" -Destination $src -Force
Set-TrialQualityHook lib 'mod reward_ui;' "mod reward_ui;`nmod terra_legendary;"
Set-TrialQualityHook reward_ui 'pub fn item_quality(id:u32)->u8 {' 'pub fn item_quality(id:u32)->u8 {if super::terra_legendary::legendary(id){return 3;}'
Set-TrialQualityHook reward_ui 'pub fn known_weapon_quality(id:u32)->Option<u8> {' "pub fn known_weapon_quality(id:u32)->Option<u8> {`n    if id>>28==0&&super::terra_legendary::legendary(id){return Some(3);}"
Set-TrialQualityHook reward_ui '    erdtree_tower::talismans::tier(tagged)' "    if super::terra_legendary::legendary(tagged){return Some(3);}`n    erdtree_tower::talismans::tier(tagged)"
Set-TrialQualityHook reward_ui 'pub fn affix_summary(id:u32)->Option<Gear> {' "pub fn affix_summary(id:u32)->Option<Gear> {`n    if let Some(gear)=super::terra_legendary::summary(id){return Some(gear);}"
Set-TrialQualityHook reward_ui 'pub fn talisman_icon(id:u32)->Option<u32> {' 'pub fn talisman_icon(id:u32)->Option<u32> {if let Some(g)=super::terra_legendary::summary(0x20000000|id){return Some(g.icon);}'
Set-TrialQualityHook reward_ui 'pub fn talisman_description(id:u32)->(String,String) {' "pub fn talisman_description(id:u32)->(String,String) {`n    if let Some(g)=super::terra_legendary::summary(0x20000000|id){return (g.name,g.lines.join(`"\n`"));}"
Set-TrialQualityHook weapon_glow 'preview||erdtree_tower::affixes::tier(base)==Some(3)' 'preview||super::reward_ui::known_weapon_quality(base)==Some(3)'
$hook='        .chain(super::affix_stack::equipped_talismans(data).filter_map(|(v, sort)| super::reward_ui::talisman_summary(v, data.character_id, sort)))'
Set-TrialQualityHook runtime $hook "$hook`n        .chain(equipment.equipment_param_ids[17..=20].iter().filter_map(|&raw| super::terra_legendary::summary(0x20000000|u32::try_from(raw).ok()?)))"
