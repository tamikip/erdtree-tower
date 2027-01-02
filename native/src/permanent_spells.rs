// 开新的一局时清掉上一局留下的永久增益法术。
// 持续时间为 -1 的法术效果（主要是法魂那批再放一次才关闭的增益）只有死亡时游戏才会清，
// 活着结束一局再开新局时会一直带下去。限时增益自己会到期，不处理。
use eldenring::cs::{Bullet,ChrIns,ChrInsExt,Magic,SoloParamRepository,SpEffectParam};
use fromsoftware_shared::FromStatic;
use std::collections::HashSet;

/// 法术直接挂给施法者的永久效果：法术表直接引用的，和弹体发射时挂给施法者的
fn cast_effects(repo:&SoloParamRepository)->HashSet<i32> {
    repo.rows::<Magic>().flat_map(|(_,m)|super::spell_affixes::magic_refs(m))
        .filter_map(|(category,id)|match category {
            1=>repo.get::<Bullet>(u32::try_from(id).ok()?).map(|b|b.sp_effect_id_for_shooter()),
            2=>Some(id),
            _=>None,
        })
        .filter(|&id|id>0&&repo.get::<SpEffectParam>(id as u32).is_some_and(|e|e.effect_endurance()<0.0))
        .collect()
}
fn leftovers(present:&[i32],cast:&HashSet<i32>,toggled:impl Fn(i32)->bool)->Vec<i32> {
    let mut seen=HashSet::new();
    present.iter().copied().filter(|id|(cast.contains(id)||toggled(*id))&&seen.insert(*id)).collect()
}
/// 新的一局开始时调用一次（和 run_clock::new_run 一起）。装备、护符自带的常驻效果由各自的同步每帧补回
pub fn new_run(chr:&mut ChrIns) {
    let Ok(repo)=(unsafe {SoloParamRepository::instance()}) else{return};
    let present:Vec<i32>=chr.special_effect.entries().map(|e|e.param_id).collect();
    let old=leftovers(&present,&cast_effects(repo),super::dark_mechanics::is_toggled_spell_buff);
    for &id in &old {chr.remove_speffect(id);}
    if !old.is_empty() {super::log(format!("New run cleared permanent spell effects: {old:?}"));}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_spell_leftovers_are_cleared_once_each() {
        let cast=HashSet::from([500]);
        assert_eq!(leftovers(&[9_810_030,500,1_414_000,500,360_700],&cast,|id|id==1_414_000),vec![500,1_414_000]);
        assert!(leftovers(&[9_810_030,360_700],&cast,|_|false).is_empty());
    }
}
