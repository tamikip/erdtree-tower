use std::sync::{Mutex,atomic::{AtomicBool,Ordering}};
static INITIALIZED:AtomicBool=AtomicBool::new(false);
static FLAGS:Mutex<Vec<u32>>=Mutex::new(Vec::new());
const ACTIVE_FLAG:u32=47000003;
pub fn flag(index:u32,slot:usize)->Option<u32> {
    (index>0&&slot<3).then(||47000000+(index-1)*4+slot as u32)
}
fn sync_flags(active:Vec<u32>) {
    let Ok(mut previous)=FLAGS.lock() else{return;};
    if !INITIALIZED.load(Ordering::Relaxed) {
        if crate::native_talk::set_flag(ACTIVE_FLAG,false).is_err(){return;}
        for index in 1..=crate::enemies::boss_name_count() as u32 {
            for slot in 0..3 {if crate::native_talk::set_flag(flag(index,slot).unwrap(),false).is_err(){return;}}
        }
        INITIALIZED.store(true,Ordering::Relaxed);
    }
    for old in previous.iter().filter(|f|!active.contains(f)){let _=crate::native_talk::set_flag(*old,false);}
    for new in active.iter().filter(|f|!previous.contains(f)){let _=crate::native_talk::set_flag(*new,true);}
    let _=crate::native_talk::set_flag(ACTIVE_FLAG,!active.is_empty());
    *previous=active;
}
pub fn select(mut candidates:Vec<(u8,i32,eldenring::cs::FieldInsHandle)>)->Vec<(usize,i32,eldenring::cs::FieldInsHandle)> {
    candidates.sort_by_key(|(rank,_,_)|*rank);candidates.dedup_by_key(|(_,_,handle)|*handle);
    candidates.into_iter().take(3).enumerate().map(|(slot,(_,name,handle))|(slot,name,handle)).collect()
}
fn ours(name:i32)->bool {
    (crate::enemies::BOSS_NAME_FIRST..crate::enemies::BOSS_NAME_FIRST+crate::enemies::boss_name_count() as i32).contains(&name)
        ||(crate::enemies::POOL_NAME_FIRST..crate::enemies::POOL_NAME_FIRST+crate::enemies::pool_name_count() as i32).contains(&name)
        ||erdtree_tower::boss_affixes::bar_name_range().contains(&name)
        ||erdtree_tower::boss_affixes::is_pool_bar_name(name)
        ||crate::tarnished_foes::is_bar(name)
        ||crate::boss_affixes::extra_bar_label(name).is_some()
        ||crate::enemies::erte_text(name)
        ||crate::boss_phases::is_bar_name(name)
        ||name==crate::boss_affixes::BAR_TAG_TEST_NAME
}
pub fn sync(active:Vec<(usize,i32,eldenring::cs::FieldInsHandle)>) {
    use fromsoftware_shared::FromStatic;
    // Map-event entity lookup cannot reliably resolve debug-spawned characters.
    sync_flags(Vec::new());
    let Ok(frontend)=(unsafe {eldenring::cs::CSFeManImp::instance_mut()}) else{return;};
    for (slot,entry) in frontend.boss_health_displays.iter_mut().enumerate() {
        let desired=active.iter().find(|(s,name,handle)|*s==slot&&ours(*name)&&!handle.is_empty()).map(|(_,name,handle)|(*name,*handle));
        bind(entry,desired);
    }
}
fn bind(entry:&mut eldenring::cs::BossHealthDisplayEntry,desired:Option<(i32,eldenring::cs::FieldInsHandle)>) {
    if let Some((name,handle))=desired {
        if entry.fmg_id!=name||entry.field_ins_handle!=handle {
            entry.damage_taken=0;
            crate::log(format!("Native boss bar bound: name={name} handle={handle}"));
        }
        entry.fmg_id=name;entry.field_ins_handle=handle;
    }else if ours(entry.fmg_id) {
        entry.fmg_id=-1;entry.field_ins_handle.selector.0=u32::MAX;entry.damage_taken=0;
    }
}
const HP_CAP:u32=524_287;

fn trim_overflow(max_hp:i32,hp:u32,uncapped:&mut u32,grey:&mut u32)->bool {
    // 只去除引擎血量封顶产生的差额，保留命定之死等真实的上限削减。
    if max_hp!=HP_CAP as i32 || hp>HP_CAP || *uncapped<=HP_CAP || *grey!=*uncapped-HP_CAP {
        return false;
    }
    *uncapped=HP_CAP;
    *grey=0;
    true
}

// MenuMan 已填好本帧血条，Scaleform 尚未绘制。封顶时同步收敛角色 uncapped 与 HUD 副本，杜绝高倍率/联机撞 524,287 上限后出现半截灰血条。
pub fn fix_capped_bars(world:&mut eldenring::cs::WorldChrMan) {
    use fromsoftware_shared::FromStatic;
    let Ok(fe)=(unsafe {eldenring::cs::CSFeManImp::instance_mut()}) else{return;};
    for (slot,entry) in fe.boss_health_displays.iter().enumerate() {
        let handle=entry.field_ins_handle;
        if handle.is_empty() || !ours(entry.fmg_id) {continue;}
        let Some(chr)=world.chr_ins_by_handle_mut(&handle) else{continue};
        let max=chr.modules.data.max_hp;
        if max!=HP_CAP as i32 {continue;}
        if chr.modules.data.max_uncapped_hp>HP_CAP as i32 {
            chr.modules.data.max_uncapped_hp=HP_CAP as i32;
        }
        let values=unsafe {fe.front_end_view.front_end_view_values.as_mut()};
        let tag=&mut values.boss_list_tag_data[slot];
        let raw=tag.hp_max_uncapped;
        let grey=tag.hp_max_uncapped_difference;
        let matched=tag.field_ins_handle==handle;
        let fixed=matched && trim_overflow(max,tag.hp,&mut tag.hp_max_uncapped,&mut tag.hp_max_uncapped_difference);
        static LOGGED:[AtomicBool;2]=[const {AtomicBool::new(false)};2];
        if !LOGGED[usize::from(fixed)].swap(true,Ordering::Relaxed) {
            crate::log(format!("BOSS_BAR_CAP npc={} slot={slot} hp={} max={max} uncapped={} raw={raw} grey={grey} matched={matched} fixed={fixed}",chr.npc_param_id,tag.hp,chr.modules.data.max_uncapped_hp));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn late_boss_bar_shows_actual_full_and_damaged_health() {
        let cap=524_287;
        for hp in [cap,468_430,391_899,1,0] {
            let mut max=1_134_000;
            let mut grey=max-cap;
            assert!(super::trim_overflow(cap as i32,hp,&mut max,&mut grey));
            assert_eq!((max,grey),(cap,0));
            assert!(!super::trim_overflow(cap as i32,hp,&mut max,&mut grey));
        }
    }

    #[test]
    fn keep_real_max_hp_debuffs_and_ignore_stale_tags() {
        for (cap,hp,raw,diff) in [(20_000,20_000,25_000,5000),(524_287,500_000,520_000,0),
            (524_287,524_288,900_000,375_713),(524_287,100,900_000,400_000),(0,0,600_000,0)] {
            let (mut max,mut grey)=(raw,diff);
            assert!(!super::trim_overflow(cap,hp,&mut max,&mut grey));
            assert_eq!((max,grey),(raw,diff));
        }
    }

    #[test]
    fn native_display_uses_live_handle_and_clears_only_tower_slots() {
        use eldenring::cs::{BossHealthDisplayEntry,FieldInsHandle,FieldInsSelector,BlockId};
        let mut entry:BossHealthDisplayEntry=unsafe {std::mem::zeroed()};
        let handle=FieldInsHandle{selector:FieldInsSelector(0x17200000),block_id:BlockId::from(-1)};
        super::bind(&mut entry,Some((9600005,handle)));
        assert_eq!(entry.field_ins_handle,handle);assert_eq!(entry.fmg_id,9600005);
        entry.damage_taken=125;super::bind(&mut entry,Some((9600005,handle)));assert_eq!(entry.damage_taken,125);
        super::bind(&mut entry,None);assert!(entry.field_ins_handle.is_empty());assert_eq!(entry.fmg_id,-1);
        entry.fmg_id=1234;entry.field_ins_handle=handle;super::bind(&mut entry,None);assert_eq!(entry.field_ins_handle,handle);
    }
    #[test]
    fn bars_prefer_bosses_then_elites_and_cap_at_three() {
        use eldenring::cs::{FieldInsHandle,FieldInsSelector,BlockId};
        let h=|n:u32|FieldInsHandle{selector:FieldInsSelector(0x17200000+n),block_id:BlockId::from(-1)};
        let picked=super::select(vec![(3,9610001,h(1)),(2,9610002,h(2)),(0,9600003,h(3)),(3,9610004,h(4)),(2,9610005,h(5))]);
        assert_eq!(picked.iter().map(|(slot,name,_)|(*slot,*name)).collect::<Vec<_>>(),vec![(0,9600003),(1,9610002),(2,9610005)]);
    }
    #[test]
    fn bar_slots_are_distinct_and_regular_enemies_have_none() {
        assert_eq!(super::flag(0,0),None);assert_eq!(super::flag(1,3),None);
        let count=include_str!("../../scene-assets/boss-pool.txt").lines().count() as u32;
        let flags:std::collections::HashSet<_>=(1..=count).flat_map(|i|(0..3).map(move|s|super::flag(i,s).unwrap())).collect();
        assert_eq!(flags.len(),count as usize*3);
        assert!(!flags.contains(&super::ACTIVE_FLAG));
        assert!(![45020970,45020971].contains(&super::ACTIVE_FLAG));
        let script=include_str!("../../scene-builder/BossAssets.cs");
        assert!(!script.contains("45020971"));
        assert!(script.contains(&format!("{}u",super::ACTIVE_FLAG)));
    }
    #[test]
    fn erte_bars_use_only_registered_debug_names() {
        for e in crate::enemies::ERTE.iter() {
            assert!(super::ours(crate::enemies::bar_text(e).unwrap()));
        }
        assert!(!super::ours(crate::enemies::ERTE_NAME_FIRST+7501));
    }
    fn assert_extra_label(base: i32, expected: &str) {
        use crate::{boss_affixes, instance_description};
        use erdtree_tower::boss_affixes::Affix;
        let affixes = [Affix::Envious, Affix::Golden, Affix::Thorned];
        let id = boss_affixes::bar_name(&affixes, base);
        assert_ne!(id, base);
        assert_eq!(id, boss_affixes::elite_bar_name(&affixes, base));
        assert_eq!(boss_affixes::bar_name(&[], base), base);
        assert!(super::ours(id));
        let text = instance_description::boss_label(id).unwrap();
        let prefix = affixes.iter().map(|a| crate::i18n::t(a.name())).collect::<Vec<_>>().join("·");
        assert_eq!(String::from_utf16_lossy(text), format!("{prefix} {expected}\0"));
        assert_eq!(instance_description::boss_label(id).unwrap().as_ptr(), text.as_ptr());
    }

    #[test]
    fn extra_boss_and_phase_labels_reach_native_bars() {
        use crate::{enemies, boss_phases};
        for e in enemies::ERTE.iter() {
            assert_extra_label(enemies::bar_text(e).unwrap(), e.name);
        }
        for id in [boss_phases::BAR_MALENIA_P2, boss_phases::BAR_GODFREY_P1] {
            assert_extra_label(id, boss_phases::phase_label(id).unwrap());
        }
    }

    #[test]
    #[ignore = "Run alone with TOWER_TEST_PACK pointing at a converted pack"]
    fn installed_roster_preserves_affixed_names() {
        use crate::enemies;
        let root = std::path::PathBuf::from(std::env::var_os("TOWER_TEST_PACK").unwrap());
        erdtree_tower::assets::init(root.join("scene-assets"), root);
        assert!(!enemies::ROSTER.is_empty());
        for actor in enemies::ROSTER.iter() {
            assert_extra_label(enemies::bar_text(&actor.spec).unwrap(), actor.spec.name);
        }
    }

    #[test]
    fn affixed_pool_elites_are_accepted_as_tower_bars() {
        use eldenring::cs::{BossHealthDisplayEntry,FieldInsHandle,FieldInsSelector,BlockId};
        let handle=FieldInsHandle{selector:FieldInsSelector(0x17200010),block_id:BlockId::from(-1)};
        for combo in erdtree_tower::boss_affixes::combos() {
            let id=erdtree_tower::boss_affixes::pool_bar_name(combo,crate::enemies::POOL_NAME_FIRST+18,crate::enemies::POOL_NAME_FIRST).unwrap();
            assert!(super::ours(id),"pool affix bar {id} must be accepted");
        }
        let sample=erdtree_tower::boss_affixes::pool_bar_name(&[erdtree_tower::boss_affixes::Affix::Golden],crate::enemies::POOL_NAME_FIRST+18,crate::enemies::POOL_NAME_FIRST).unwrap();
        let mut entry:BossHealthDisplayEntry=unsafe {std::mem::zeroed()};
        super::bind(&mut entry,Some((sample,handle)));
        assert_eq!(entry.fmg_id,sample);assert_eq!(entry.field_ins_handle,handle);
        super::bind(&mut entry,None);
        assert_eq!(entry.fmg_id,-1);assert!(entry.field_ins_handle.is_empty());
        assert!(!super::ours(erdtree_tower::boss_affixes::POOL_BAR_NAME_FIRST-1));
        assert!(!super::ours(erdtree_tower::boss_affixes::pool_bar_name_range().end));
    }
}
