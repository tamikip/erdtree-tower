use std::{collections::HashSet,sync::LazyLock};
use eldenring::cs::{EquipParamCustomWeapon,EquipParamGem,SoloParamRepository};
use fromsoftware_shared::FromStatic;

pub const SHOP_FIRST:u32=9500000;
/// 原版的“战灰：无技能”（战技 10，原版中文名是占位的“DLC dummy”）：装上后武器没有战技，不能当随机战灰发
pub const NO_SKILL:i32=30900;
pub const RADAHN_RAIN_GEM:i32=91169;
fn rollable(gem:i32)->bool {gem!=NO_SKILL&&gem!=RADAHN_RAIN_GEM&&erdtree_tower::dlc::gem_allowed(gem as u32)}

pub fn disable_rain_gem() {
    use std::sync::atomic::{AtomicBool,Ordering};
    static DONE:AtomicBool=AtomicBool::new(false);
    if DONE.load(Ordering::Relaxed){return;}
    let Ok(params)=(unsafe{SoloParamRepository::instance_mut()}) else{return;};
    let Some(gem)=params.get_mut::<EquipParamGem>(RADAHN_RAIN_GEM as u32) else{return;};
    gem.set_sword_arts_param_id(10);
    DONE.store(true,Ordering::Relaxed);
}
// 原版弓弩兼容池中的射击战灰保留给弓弩，普通武器不再从混合池抽到它们。
static BOW_ASHES:LazyLock<HashSet<i32>>=LazyLock::new(||include_str!("../../scene-assets/protected-ash-pools.tsv").lines().flat_map(|line|{
    let p:Vec<_>=line.split('\t').collect();
    if matches!(p[1].parse::<u32>().unwrap(),50|51|53|55|56){p[2].split(',').filter_map(|s|s.parse::<i32>().ok()).collect::<Vec<_>>()}else{Vec::new()}
}).collect());
// 没有 DLC 时 DLC 战灰不进池（DLL 启动时已按启动参数设好 DLC 模式，池子第一次用到时才建）
static POOL:LazyLock<Vec<i32>>=LazyLock::new(||include_str!("../../scene-assets/unrestricted-ashes.txt").lines().map(|s|s.parse().unwrap()).filter(|gem:&i32|rollable(*gem)&&!BOW_ASHES.contains(gem)).collect());
static WEAPONS:LazyLock<HashSet<u32>>=LazyLock::new(||include_str!("../../scene-assets/random-ash-weapon-rows.txt").lines().map(|s|s.parse().unwrap()).collect());
static PROTECTED:LazyLock<std::collections::HashMap<u32,Vec<i32>>>=LazyLock::new(||include_str!("../../scene-assets/protected-ash-pools.tsv").lines().map(|line|{
    let p:Vec<_>=line.split('\t').collect();(p[0].parse().unwrap(),p[2].split(',').filter(|s|!s.is_empty()).map(|s|s.parse().unwrap()).filter(|gem:&i32|rollable(*gem)).collect())
}).collect());
pub fn eligible(id:u32)->bool {id>>28==0&&WEAPONS.contains(&(id/100*100))&&PROTECTED.get(&(id/100*100)).is_none_or(|pool|!pool.is_empty())}
fn choose(entropy:u64)->i32 {POOL[(entropy%POOL.len() as u64) as usize]}
fn choose_for(weapon:u32,entropy:u64)->i32 {
    if !eligible(weapon){return -1;}
    PROTECTED.get(&(weapon/100*100)).map_or_else(||choose(entropy),|pool|pool[(entropy%pool.len() as u64) as usize])
}
pub fn preview(run:&erdtree_tower::Run,node:usize,slot:usize,weapon:u32)->i32 {
    if !eligible(weapon){return -1;}
    let mut n=run.reward_seed()^u64::from(run.act).wrapping_mul(0x9e3779b97f4a7c15)^(node as u64).wrapping_mul(0xbf58476d1ce4e5b9)^(slot as u64).wrapping_mul(0x94d049bb133111eb)^u64::from(weapon/100*100)^0x4153485052455631;
    n=(n^(n>>30)).wrapping_mul(0xbf58476d1ce4e5b9);n=(n^(n>>27)).wrapping_mul(0x94d049bb133111eb);choose_for(weapon,n^(n>>31))
}
pub fn description(gem:i32)->Option<(&'static str,&'static str)> {
    static TEXT:LazyLock<std::collections::HashMap<i32,(&str,&str)>>=LazyLock::new(||include_str!("../../scene-assets/random-ash-details.tsv").lines().map(|line|{let mut p=line.splitn(3,'\t');(p.next().unwrap().parse().unwrap(),(p.next().unwrap(),p.next().unwrap()))}).collect());
    if gem==NO_SKILL {return Some(("无战技","没有战技。可在铁匠处安装战灰。"));}
    TEXT.get(&gem).copied()
}
#[link(name="bcrypt")]
unsafe extern "system" {fn BCryptGenRandom(handle:*mut std::ffi::c_void,buffer:*mut u8,len:u32,flags:u32)->i32;}
fn draw(weapon:u32)->Result<i32,String> {
    let mut entropy=0u64;
    if unsafe {BCryptGenRandom(std::ptr::null_mut(),(&mut entropy as *mut u64).cast(),8,2)}<0{return Err("战灰随机源暂不可用，未发放装备".into());}
    Ok(choose_for(weapon,entropy))
}
fn plan(id:i32,quantity:i32,gem:i32,random:bool,draw:&mut impl FnMut()->Result<i32,String>)->Result<Vec<(i32,i32,i32)>,String> {
    if quantity<=0{return Err("无效物品数量".into());}
    if !random||gem>=0{return Ok(vec![(id,quantity,gem)]);}
    (0..quantity).map(|_|Ok((id,1,draw()?))).collect()
}
pub fn give(entries:&[(i32,i32,i32)])->Result<(),String> {
    if entries.len()>2{return Err("无效物品请求".into());}
    let mut grants=Vec::new();
    for &(id,qty,gem) in entries {grants.extend(plan(id,qty,gem,eligible(id as u32),&mut ||draw(id as u32))?);}
    let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"战灰参数未加载")?;
    for &(_,_,gem) in &grants {if gem>=0&&params.get::<EquipParamGem>(gem as u32).is_none(){return Err("随机战灰参数缺失，未发放装备".into());}}
    for batch in grants.chunks(2){super::items::give(batch)?;}
    Ok(())
}
fn custom_fields(weapon:u32,gem:i32)->(i32,u8,i32) {((weapon/100*100) as i32,(weapon%100) as u8,gem)}
pub fn shop_weapon(params:&mut SoloParamRepository,slot:u32,weapon:u32)->Result<i32,String> {
    if slot>=super::native_shop::MAX_STOCK{return Err("无效商店槽位".into());}
    let gem=draw(weapon)?;
    if gem<0{return Err("该武器没有兼容随机战灰".into());}
    if params.get::<EquipParamGem>(gem as u32).is_none(){return Err("随机战灰参数缺失".into());}
    let row=params.get_mut::<EquipParamCustomWeapon>(SHOP_FIRST+slot).ok_or("随机战灰商店参数缺失，请完整更新模组")?;
    let (base,level,gem)=custom_fields(weapon,gem);
    row.set_base_wep_id(base);row.set_reinforce_lv(level);row.set_gem_id(gem);
    super::log(format!("Random ash shop offer: slot={slot} weapon={weapon} gem={gem}"));
    Ok((SHOP_FIRST+slot) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_weapons_never_roll_bow_skills_but_bows_keep_them() {
        let bows=[40000,40100,40200,40400,40500,40600,548000];
        assert!(POOL.iter().all(|gem|!bows.contains(gem)),"ordinary weapons still draw bow-only skills");
        let run=erdtree_tower::Run::new(42,erdtree_tower::Class::Samurai);
        for weapon in [1000000,1000025,2000000] {for entropy in 0..1000 {
            assert!(!bows.contains(&choose_for(weapon,entropy)));
            assert!(!bows.contains(&preview(&run,entropy as usize,0,weapon)));
        }}
        for line in include_str!("../../scene-assets/protected-ash-pools.tsv").lines() {
            let p:Vec<_>=line.split('\t').collect();let kind:u32=p[1].parse().unwrap();
            if !matches!(kind,50|51|53|55|56){continue;}
            let weapon=p[0].parse().unwrap();let allowed:Vec<i32>=p[2].split(',').filter_map(|g|g.parse().ok()).filter(|g|rollable(*g)).collect();
            for entropy in 0..allowed.len(){assert_eq!(choose_for(weapon,entropy as u64),allowed[entropy]);}
        }
    }
    #[test]
    fn somber_bow_skills_never_reach_ordinary_weapons() {
        assert!(!rollable(RADAHN_RAIN_GEM));
        assert!(PROTECTED.values().all(|gems|!gems.contains(&RADAHN_RAIN_GEM)));
        // 弓类固有战技只留给弓；弩的战技（连射弩的射击）和踢击可以被普通武器抽到，玩家可以在铁匠那换掉
        let bows:Vec<i32>=include_str!("../../scene-builder/somber-ashes.tsv").lines().skip(1).filter_map(|row|{
            let p:Vec<_>=row.split('\t').collect();matches!(p[4],"50"|"51"|"53").then(||p[0].parse().unwrap())
        }).collect();
        assert_eq!(bows.len(),3);
        assert!(bows.iter().all(|gem|!POOL.contains(gem)),"ordinary weapons must not roll somber bow skills");
        let crossbow:Vec<i32>=include_str!("../../scene-builder/somber-ashes.tsv").lines().skip(1).filter_map(|row|{
            let p:Vec<_>=row.split('\t').collect();(p[4]=="55").then(||p[0].parse().unwrap())
        }).collect();
        assert!(!crossbow.is_empty()&&crossbow.iter().all(|gem|POOL.contains(gem)),"crossbow skills stay in the ordinary pool");
        let some_somber=POOL.iter().filter(|gem|(90000..100000).contains(*gem)||(900000..910000).contains(*gem)).count();
        assert!(some_somber>=130,"somber ashes join the general pool");
        for gem in POOL.iter() {assert!(description(*gem).is_some_and(|(n,d)|!n.is_empty()&&!d.is_empty()),"no text for {gem}");}
    }
    #[test]
    fn the_no_skill_ash_is_never_rolled_or_shown_as_a_placeholder() {
        assert!(!super::POOL.contains(&super::NO_SKILL));
        assert!(super::PROTECTED.values().all(|pool|!pool.contains(&super::NO_SKILL)));
        assert_eq!(super::description(super::NO_SKILL).unwrap().0,"无战技");
        assert!(!include_str!("../../scene-assets/shop-catalog.txt").lines().any(|l|l.starts_with("4|30900|")));
    }
    #[test]
    fn shield_and_bow_previews_never_leave_their_native_pool() {
        let run=erdtree_tower::Run::new(42,erdtree_tower::Class::Samurai);
        for line in include_str!("../../scene-assets/protected-ash-pools.tsv").lines() {
            let p:Vec<_>=line.split('\t').collect();let id:u32=p[0].parse().unwrap();
            let pool:Vec<i32>=p[2].split(',').filter(|s|!s.is_empty()).map(|s|s.parse().unwrap()).filter(|gem:&i32|rollable(*gem)).collect();
            if pool.is_empty(){assert!(!eligible(id),"Protected weapon {id} must retain its default skill");}
            for entropy in 0..pool.len(){assert_eq!(choose_for(id,entropy as u64),pool[entropy]);}
            for node in 0..20 {
                let gem=preview(&run,node,0,id);
                assert!(if pool.is_empty(){gem==-1}else{pool.contains(&gem)},"Incompatible gem {gem} for protected weapon {id}");
            }
        }
        for entropy in 0..POOL.len(){assert_eq!(choose_for(1000000,entropy as u64),choose(entropy as u64));}
    }
    #[test]
    fn preview_survives_reload_and_varies_by_reward_slot_and_act() {
        let run=erdtree_tower::Run::new(42,erdtree_tower::Class::Samurai);
        let loaded=erdtree_tower::Run::decode(&run.encode().unwrap()).unwrap();
        assert_eq!(preview(&run,3,0,1000000),preview(&loaded,3,0,1000000));
        let choices:HashSet<_>=(0..100).map(|node|preview(&run,node,0,1000000)).collect();
        assert!(choices.len()>30);
        let slots:HashSet<_>=(0..100).map(|slot|preview(&run,3,slot,1000000)).collect();assert!(slots.len()>30);
        let gem=preview(&run,3,0,1000000);
        assert_eq!(plan(1000025,1,gem,true,&mut ||Err("Must not reroll a previewed reward".into())).unwrap(),vec![(1000025,1,gem)]);
        assert_eq!(preview(&run,3,0,1000000),preview(&run,3,0,1000025));
        assert_eq!(preview(&run,3,0,0x40000000|8590),-1);
        for gem in POOL.iter(){let (name,description)=description(*gem).unwrap();assert!(!name.is_empty()&&!description.is_empty());}
    }
    #[test]
    fn each_acquisition_draws_again_and_explicit_gems_are_preserved() {
        let mut draw=0;
        let mut roll=||{draw+=1;Ok(100+draw)};
        assert_eq!(plan(1000000,2,-1,true,&mut roll).unwrap(),vec![(1000000,1,101),(1000000,1,102)]);
        assert_eq!(plan(1000000,1,999,true,&mut roll).unwrap(),vec![(1000000,1,999)]);
        assert_eq!(plan(50000000,30,-1,false,&mut roll).unwrap(),vec![(50000000,30,-1)]);
        assert_eq!(draw,2);
    }
    #[test]
    fn shop_refresh_preserves_gem_and_affinity_while_updating_level() {
        assert_eq!(custom_fields(160001215,400000),(160001200,15,400000));
        assert_eq!(custom_fields(160001218,400000),(160001200,18,400000));
    }
    #[test]
    fn non_bow_base_and_dlc_ashes_remain_reachable() {
        assert!(POOL.len()>100);assert!(POOL.iter().any(|id|*id>=400000));
        let seen:std::collections::HashSet<_>=(0..POOL.len()).map(|n|choose(n as u64)).collect();
        assert_eq!(seen.len(),POOL.len());
        assert!(WEAPONS.contains(&1000000));
        assert!(!WEAPONS.contains(&110000));
        assert!(!WEAPONS.contains(&50000000));
    }
}
