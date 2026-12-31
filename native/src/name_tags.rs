// Replace only the friendly HUD role. The native name and HP bar stay untouched.
use eldenring::cs::{CSFeManImp,WorldChrMan};
use fromsoftware_shared::FromStatic;

/// 本机选用的称号（已按旅程档案校验解锁），联机时随汇报发给房主
static WORN:std::sync::atomic::AtomicU8=std::sync::atomic::AtomicU8::new(0);
pub fn worn()->u8 {WORN.load(std::sync::atomic::Ordering::Relaxed)}

/// 称号选择存在角色存档旁的 .title 文件（与职业传承一样每个角色一份）
fn path(owner:(u32,i32))->std::path::PathBuf {super::hub::path(owner,"title")}
/// 读取并校验本机的称号：没解锁的称号不戴
pub fn load(owner:(u32,i32)) {
    let chosen=std::fs::read_to_string(path(owner)).ok().and_then(|s|s.trim().parse::<u8>().ok()).unwrap_or(0);
    let records=super::run_log::records();
    let worn=if super::cosmetic_unlocks::Unlocks::load(owner).title(chosen,&records){chosen}else{0};
    WORN.store(worn,std::sync::atomic::Ordering::Relaxed);
}
/// 选用称号（0 为摘下），立即写盘
pub fn choose(owner:(u32,i32),id:u8)->Result<(),String> {
    if id!=0&&!super::cosmetic_unlocks::Unlocks::load(owner).title(id,&super::run_log::records()) {return Err("这个称号还没有解锁".into());}
    std::fs::write(path(owner),id.to_string()).map_err(|e|format!("称号保存失败：{e}"))?;
    WORN.store(id,std::sync::atomic::Ordering::Relaxed);
    super::log(format!("Title chosen: {id}"));Ok(())
}

/// 全队称号（Steam ID → 编号），由运行时每帧更新；单人或离队时为空表
static TITLES:std::sync::Mutex<Vec<(u64,u8)>>=std::sync::Mutex::new(Vec::new());
pub fn publish(titles:&[(u64,u8)]) {
    if let Ok(mut current)=TITLES.lock()&&current.as_slice()!=titles {*current=titles.to_vec();}
}
/// 名牌改写放在 GameFlowStep_Post（菜单 / HUD 管理器更新完名牌数据之后、ScaleformStep 画界面之前）：
/// 原先在 ChrIns_PostPhysics 里改，游戏随后在菜单阶段用原名重新填一遍，称号一直显示不出来
pub fn late_tick(_:&eldenring::fd4::FD4TaskData) {
    let Ok(world)=(unsafe {WorldChrMan::instance_mut()}) else{return;};
    super::boss_bars::fix_capped_bars(world);

    if let Ok(titles)=TITLES.try_lock() {sync(world,&titles);}
}

#[derive(Default)]
struct RoleSlot {
    original:String,
    applied:Option<&'static str>,
}

impl RoleSlot {
    // The game can refresh the native role every frame, or leave our previous text in place.
    fn update(&mut self, current:&str, title:Option<&'static str>)->Option<&str> {
        let ours=self.applied==Some(current);
        if let Some(text)=title {
            if !ours {current.clone_into(&mut self.original);}
            self.applied=Some(text);
            return (current!=text).then_some(text);
        }
        self.applied=None;
        ours.then_some(self.original.as_str())
    }
}

fn sync(world:&WorldChrMan,titles:&[(u64,u8)]) {
    static SLOTS:std::sync::Mutex<[RoleSlot;7]>=std::sync::Mutex::new([const {RoleSlot{original:String::new(),applied:None}};7]);
    let Ok(mut slots)=SLOTS.try_lock() else{return};
    if titles.is_empty() && slots.iter().all(|slot|slot.applied.is_none()) {return;}
    let Ok(frontend)=(unsafe {CSFeManImp::instance_mut()}) else{return};
    for (entry,slot) in frontend.friendly_chr_tag_displays.iter_mut().zip(slots.iter_mut()) {
        let handle=entry.field_ins_handle;
        let title=if handle.is_empty() || titles.is_empty() || entry.name_string.is_empty() {None} else {
            world.player_chr_set.characters().find(|p|p.chr_ins.field_ins_handle==handle)
                .map(|p|p.player_session_holder.player_network_session.remote_identity)
                .and_then(|id|titles.iter().find(|(p,_)|*p==id))
                .and_then(|(_,t)|erdtree_tower::titles::lookup(*t)).map(|t|t.text)
        };
        if title==slot.applied && title.is_none_or(|t|entry.role_string==t) {continue;}
        let Ok(current)=entry.role_string.to_string() else{continue};
        let previous=slot.applied;
        if let Some(desired)=slot.update(&current,title) {
            if let Err(error)=entry.role_string.assign_str(desired) {
                slot.applied=previous;
                super::log_repeating(format!("Role title failed: {error:?}"));
            } else if previous!=title {
                super::log(format!("Role title updated: slot={handle} role={current:?} title={title:?}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn change_and_remove_restore_the_latest_native_role() {
        let mut slot=RoleSlot::default();
        assert_eq!(slot.update("Wanderer",Some("Gold")),Some("Gold"));
        assert_eq!(slot.update("Gold",Some("Gold")),None);
        assert_eq!(slot.update("Gold",Some("Moon")),Some("Moon"));
        assert_eq!(slot.update("Moon",None),Some("Wanderer"));
        assert_eq!(slot.update("Wanderer",None),None);
        assert_eq!(slot.update("Wanderer",Some("Gold")),Some("Gold"));
        assert_eq!(slot.update("Host",Some("Gold")),Some("Gold"));
        assert_eq!(slot.update("Gold",None),Some("Host"));
    }
    #[test]
    fn reused_slot_keeps_new_native_text_and_other_players_are_independent() {
        let mut a=RoleSlot::default();
        let mut b=RoleSlot::default();
        a.update("Wanderer",Some("Gold"));
        b.update("",Some("Moon"));
        assert_eq!(a.update("New player role",None),None);
        assert_eq!(b.update("Moon",None),Some(""));
        assert_eq!(a.update("Gold",None),None);
    }
}
