// 角色光环：本机角色身上常驻选用的光环特效（src/auras.rs，9870000 + 编号，只有原版增益的身体光效）。
// 挂特效时同步给联机队友，队友也看得到；换光环或摘下时撤下其他光环。选择存在角色存档旁的 .aura 文件。
use eldenring::cs::{ChrIns,ChrInsExt,SoloParamRepository,SpEffectParam};
use fromsoftware_shared::FromStatic;

static WORN:std::sync::atomic::AtomicU8=std::sync::atomic::AtomicU8::new(0);
pub fn worn()->u8 {WORN.load(std::sync::atomic::Ordering::Relaxed)}
pub fn countdown(chr:&mut ChrIns,active:bool) {
    const EFFECT:i32=9870100;
    let present=chr.special_effect.entries().any(|e|e.param_id==EFFECT);
    let active=active&&chr.modules.data.hp>0&&!chr.chr_flags1c5.death_flag();
    if !active&&present {chr.remove_speffect(EFFECT);super::log("Countdown ground effect removed");}
    if active&&!present&&unsafe {SoloParamRepository::instance()}.is_ok_and(|p|p.get::<SpEffectParam>(EFFECT as u32).is_some()) {
        chr.apply_speffect(EFFECT,false);
        let attached=chr.special_effect.entries().any(|e|e.param_id==EFFECT);
        let loaded=unsafe {eldenring::cs::CSSfxImp::instance()}.ok().map(|sfx| {
            let manager=unsafe {sfx.scene_ctrl.graphics_resource_manager.as_ref()};
            manager.resource_container.fxr_definitions.iter().any(|fx|fx.id==9872000)
        });
        super::log(format!("Countdown ground effect requested: attached={attached} fxr_loaded={loaded:?}"));
    }
}

fn path(owner:(u32,i32))->std::path::PathBuf {super::hub::path(owner,"aura")}
/// 战斗中是否也显示光环（默认不显示：身体光效和粒子挂在角色周围，战斗时会挡住镜头前方的敌人）
static IN_COMBAT:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
pub fn in_combat()->bool {IN_COMBAT.load(std::sync::atomic::Ordering::Relaxed)}
/// `.aura` 文件：第一项是光环编号，可选的 `combat` 表示战斗中也显示；旧文件只有编号，按默认（战斗中隐藏）读
fn parse(text:&str)->(u8,bool) {
    let mut words=text.split_whitespace();
    (words.next().and_then(|w|w.parse().ok()).unwrap_or(0),words.any(|w|w=="combat"))
}
fn save(owner:(u32,i32),id:u8,combat:bool)->Result<(),String> {
    std::fs::write(path(owner),if combat{format!("{id} combat")}else{id.to_string()}).map_err(|e|format!("光环保存失败：{e}"))
}
/// 读取并校验本机的光环：没解锁的光环不挂
pub fn load(owner:(u32,i32)) {
    let (chosen,combat)=parse(&std::fs::read_to_string(path(owner)).unwrap_or_default());
    let worn=if super::cosmetic_unlocks::Unlocks::load(owner).aura(chosen,&super::run_log::records()){chosen}else{0};
    WORN.store(worn,std::sync::atomic::Ordering::Relaxed);IN_COMBAT.store(combat,std::sync::atomic::Ordering::Relaxed);
}
/// 选用光环（0 为摘下），立即写盘
pub fn choose(owner:(u32,i32),id:u8)->Result<(),String> {
    if id!=0&&!super::cosmetic_unlocks::Unlocks::load(owner).aura(id,&super::run_log::records()) {return Err("这个光环还没有解锁".into());}
    save(owner,id,in_combat())?;
    WORN.store(id,std::sync::atomic::Ordering::Relaxed);
    super::log(format!("Aura chosen: {id}"));Ok(())
}
/// 切换「战斗中也显示」，立即写盘，返回新状态
pub fn toggle_combat(owner:(u32,i32))->Result<bool,String> {
    let combat=!in_combat();save(owner,worn(),combat)?;
    IN_COMBAT.store(combat,std::sync::atomic::Ordering::Relaxed);
    super::log(format!("Aura in combat: {combat}"));Ok(combat)
}
/// 这一帧要挂的光环效果：没选、或正在战斗且没开「战斗中也显示」时不挂
fn wanted(worn:u8,fighting:bool,in_combat:bool)->Option<i32> {
    Some(worn).filter(|id|*id!=0&&(!fighting||in_combat)).map(erdtree_tower::auras::effect)
}
/// 每帧：本机角色挂上选用的光环、撤下其他光环（参数缺失时不挂）；fighting 为敌人在场的战斗中
pub fn sync(chr:&mut ChrIns,fighting:bool) {
    if chr.modules.data.hp<=0||chr.chr_flags1c5.death_flag() {return;}
    let Ok(params)=(unsafe {SoloParamRepository::instance()}) else{return;};
    let wanted=wanted(worn(),fighting,in_combat());
    let present:Vec<i32>=chr.special_effect.entries().map(|e|e.param_id).collect();
    for aura in erdtree_tower::auras::AURAS.iter() {
        let id=erdtree_tower::auras::effect(aura.id);
        if present.contains(&id)&&wanted!=Some(id) {chr.remove_speffect(id);}
    }
    if let Some(id)=wanted.filter(|id|!present.contains(id)&&params.get::<SpEffectParam>(*id as u32).is_some()) {chr.apply_speffect(id,false);}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aura_file_keeps_old_format_and_combat_flag() {
        assert_eq!(parse("5"),(5,false));
        assert_eq!(parse("5 combat\n"),(5,true));
        assert_eq!(parse(""),(0,false));
        assert_eq!(parse("bad combat"),(0,true));
    }
    #[test]
    fn auras_step_aside_in_combat_unless_asked() {
        let effect=erdtree_tower::auras::effect(3);
        assert_eq!(wanted(3,false,false),Some(effect));
        assert_eq!(wanted(3,true,false),None,"hidden while enemies are up so it never blocks the view");
        assert_eq!(wanted(3,true,true),Some(effect));
        assert_eq!(wanted(0,false,true),None);
    }
}
