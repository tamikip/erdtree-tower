param([Parameter(Mandatory)]$Work,[string]$CharmAssets,[switch]$Melee,[string]$ProjectileArt,[string]$LegendaryAssets)
if($ProjectileArt -and !$Melee){throw 'Projectile art requires the melee trial'}
$ErrorActionPreference='Stop'
$main=(Resolve-Path "$PSScriptRoot/../..").Path
$build=Join-Path $Work 'build'
foreach($sub in 'native/src','src','localization','distribution','atlas-parts','scene-assets'){
 robocopy "$main/$sub" "$build/$sub" /E /R:1 /W:1 /XJ /NFL /NDL /NJH /NJS /NP|Out-Null
 if($LASTEXITCODE -ge 8){throw "Copy $sub failed"}
}
foreach($sub in 'native/vendor','scene-builder'){
 if(!(Test-Path "$build/$sub")){New-Item -ItemType Junction -Path "$build/$sub" -Target "$main/$sub"|Out-Null}
}
foreach($file in 'Cargo.toml','Cargo.lock','native/Cargo.toml','native/Cargo.lock','native/build.rs','ProductInfo.props'){Copy-Item "$main/$file" "$build/$file"}
function Add-StarbladeAction($file,$needle,$line){
 $path="$build/native/src/$file.rs"
 $source=[IO.File]::ReadAllText($path)
 if($source.Split([string[]]@($needle),[StringSplitOptions]::None).Length -ne 2){throw "Unexpected source: $file"}
 [IO.File]::WriteAllText($path,$source.Replace($needle,$needle+[environment]::NewLine+$line))
}
Add-StarbladeAction debug_menu 'fn items(&mut self,ui:&Ui) {' '        ui.text("基础包试用 · 重攻击发射剑气");
        for (id,label) in [7990000,7980000,7970000].into_iter().zip("领取泰拉刃|领取星怒|领取波涌之刃".split("|")) {
            if ui.button(label) {send(Command::Item(id));}
        }
        ui.separator();'
Add-StarbladeAction runtime 'Command::Item(id)=>{' '            if matches!(id,7990000|7980000|7970000) {super::items::give(&[(id as i32,1,-1)])?; "已领取试用武器".into()} else'
if($CharmAssets){
 Copy-Item "$PSScriptRoot/charms.rs" "$build/native/src/charms.rs" -Force
 Copy-Item "$CharmAssets/melee.txt" "$build/native/src/charm-melee.txt" -Force
 Add-StarbladeAction lib 'mod star_stream;' 'mod charms;'
 Add-StarbladeAction debug_menu 'fn items(&mut self,ui:&Ui) {' '        crate::charms::menu(ui);'
 Add-StarbladeAction debug_menu 'fn overview(&self,ui:&Ui,view:&crate::runtime::View,run:&Run) {' '        if !solo(){crate::charms::menu(ui);}'
 Add-StarbladeAction runtime 'if placed&&let Some(player)=world.main_player.as_mut() {super::deadeye_lab::tick(player);}' '    super::charms::grant(placed&&state.view.run.is_some()&&!state.view.travelling);'
 Add-StarbladeAction affix_stack 'pub fn sync(chr:&mut ChrIns,data:&PlayerGameData) {' '    super::charms::shell(chr,&data.equipment.chr_asm.equipment_param_ids);'
 Add-StarbladeAction embers 'if !held.contains(&Ember::Capture) {super::capture::deactivate();}' '        super::charms::tick(world,key,foes,party);'
 Add-StarbladeAction damage 'if revival&&let Some(v)=super::spirits::revival::damage(&hit,damage) {damage=v;}' '    damage=super::charms::damage(&hit,damage);'
 Add-StarbladeAction damage 'let attacker_handle=if attacker==0 {None}else{Some(unsafe {((attacker+8) as *const FieldInsHandle).read_unaligned()})};' '    super::charms::observe(attacker_handle,chr.field_ins_handle,ids(packet).1);'
 Add-StarbladeAction star_stream 'if super::deadeye::rewrite_spawn(&mut local.0) {return unsafe {original(manager,out,&local,error)};}' '        if super::charms::aim(&mut local.0){return unsafe {original(manager,out,&local,error)};}'
 Add-StarbladeAction star_stream 'static POINT_TARGET:AtomicUsize=AtomicUsize::new(0);' ([IO.File]::ReadAllText("$PSScriptRoot/trial_point.rs"))
 Add-StarbladeAction party 'let host=self.config.host;let guest=self.config.player!=host;' '                super::charms::send(&steam.transport,self.config.session,&steam.roster);'
 Add-StarbladeAction party 'for (peer,bytes) in steam.transport.receive()? {' '                    if super::charms::receive(peer,self.config.session,&bytes){continue;}'
 $damage="$build/native/src/damage.rs"
 $source=[IO.File]::ReadAllText($damage)
 $gate='&&!revival&&!*TRACE'
 if(!$source.Contains($gate)){throw 'Damage filter changed'}
 [IO.File]::WriteAllText($damage,$source.Replace($gate,$gate+'&&!super::charms::filtering()'))
 $dark="$build/native/src/dark_mechanics.rs"
 [IO.File]::WriteAllText($dark,[IO.File]::ReadAllText($dark).Replace('if CUSTOM_IFRAME.load(Ordering::Relaxed) {','if CUSTOM_IFRAME.load(Ordering::Relaxed)||super::charms::ward() {'))
}
if($Melee){
 if(!$CharmAssets){throw 'Melee trial requires the charm runtime'}
 Copy-Item "$PSScriptRoot/melee.rs" "$build/native/src/melee.rs" -Force
 Add-StarbladeAction charms 'use eldenring::cs::{ChrIns, ChrInsExt, FieldInsHandle, WorldChrMan};' '#[path="melee.rs"] pub(crate) mod melee;'
 Add-StarbladeAction charms 'let me = bits(&p.chr_ins.field_ins_handle);' '    melee::targets(world,targets);'
 Add-StarbladeAction charms 'pub fn menu(ui: &hudhook::imgui::Ui) {' '    melee::menu(ui);'
 Add-StarbladeAction charms 'pub fn grant(ready: bool) {' '    melee::grant(ready);'
 Add-StarbladeAction charms 'pub fn observe(by: Option<FieldInsHandle>, target: FieldInsHandle, atk: i32) {' '    melee::observe(by,target,atk);'
 Add-StarbladeAction charms 'pub fn aim(data: &mut [u8; 0x110]) -> bool {' '    if melee::aim(data){return true;}'
 Add-StarbladeAction runtime 'if placed&&let Some(player)=world.main_player.as_mut() {super::deadeye_lab::tick(player);}' '    super::charms::melee::tick(world,placed&&state.view.run.is_some());'
}
if($CharmAssets){& "$PSScriptRoot/InstallPrism.ps1" -Work $Work}
if($ProjectileArt){& "$PSScriptRoot/InstallFX.ps1" -Work $Work -ProjectileArt $ProjectileArt}
if($LegendaryAssets){& "$PSScriptRoot/InstallLegendary.ps1" -Work $Work -Assets $LegendaryAssets}
cargo build --locked --release --manifest-path "$build/native/Cargo.toml" --target-dir "$Work/native-target"
if($LASTEXITCODE){throw 'Native build failed'}
