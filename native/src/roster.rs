const ROSTER_OPTION:usize=200_000;
pub struct Extra {
    pub spec:Enemy, pub pack:&'static str, pub tier:&'static str, pub en:&'static str, pub slot:u32,
}
fn parse_roster(text:&'static str)->Vec<Extra> {
    text.lines().filter(|l|!l.trim().is_empty()&&!l.starts_with('#')).filter_map(|line|{
        let v:Vec<_>=line.split('|').collect();
        if v.len()<11 || v[6]=="core" {return None;}
        let model:i32=v[2].parse().ok()?;
        let slot:u32=v[10].parse().ok()?;
        let kind=match v[6] {"weak"=>NodeKind::Monster,"boss"|"phase"|"trial"=>NodeKind::Boss,"add"=>NodeKind::Monster,_=>NodeKind::Elite};
        let npc=987000000+model;
        // c5662（法魂克隆「幽影神皮民兵」）仅含 9.6KB 骨架 stub anibnd + _div00/_div01，动态刷出时父资源 [+0x90] 为空（触发 0xCD270D 保护跳过），
        // 分包动画无法挂载导致全程/死后永久立正（A-pose）不消散；退役出随机池，仅保留联机实体槽位 678 兼容。
        // c5662（法魂克隆「幽影神皮民兵」）骨架 stub 缺动画；c8510 / c2300（宝箱怪）不加入常规战斗房，改为问号宝箱房随机替换触发。
        let retired=matches!(model,5662|8510|2300);
        let (name,en)=match (v[0],model,v[8],v[9]) {
            ("erte",3709,"骷髅侍从","Skeletal Page")=>("上流随从","High Page"),
            _=>(v[8],v[9]),
        };
        let spec=Enemy{npc,dlc:matches!(model,5662|5861|5253|5835),think:npc as u32,solo:slot==0,extended:slot!=0,appended:true,retired,
            bar:u32::from(kind==NodeKind::Boss),..enemy(name,model,v[5].parse().ok()?,kind)};
        Some(Extra{spec,pack:v[0],tier:v[6],en,slot})
    }).collect()
}
/// 运行时读取拓展包 `scene-assets/roster.tsv`（基础版无此文件时为空，零开销）；
/// 同一份通用核心 DLL 可自动激活 ERTE 魂 3 怪物、法魂拓展怪物与组合包全量怪物池。
pub static ROSTER:LazyLock<Vec<Extra>>=LazyLock::new(||{
    let list=parse_roster(erdtree_tower::assets::scene_text("roster.tsv",""));
    if !list.is_empty() {
        crate::log(format!("ROSTER loaded {} expansion actors from scene-assets/roster.tsv",list.len()));
    }
    list
});
fn mimic_enemy_from(list:&[Extra],act:u8)->Option<Enemy> {
    list.iter().find(|x|x.spec.model==8510).map(|x|Enemy{act:act.max(1),retired:false,..x.spec})
}
/// 问号宝箱房（三重宝匣）触发的宝箱怪（需加载含 c8510 的拓展包，如 ERTE）
pub fn mimic_enemy(act:u8)->Option<Enemy> {mimic_enemy_from(&ROSTER,act)}
pub fn roster_extra(e:&Enemy)->Option<&'static Extra>{
    if e.npc!=987000000+e.model {return None;}
    ROSTER.iter().find(|x|x.spec.npc==e.npc)
}
pub fn next_form(e:&Enemy)->Option<Enemy>{
    if roster_extra(e)?.tier!="boss"{return None;}
    let model=match e.model {8671=>8670,7910=>7900,4390=>4391,4135=>4400,_=>return None};
    ROSTER.iter().find(|x|x.spec.model==model&&x.tier=="phase").map(|x|x.spec)
}
pub fn adds_at(e:&Enemy)->Option<i32>{
    if !matches!(roster_extra(e)?.tier,"boss"|"trial"){return None;}
    Some(match e.model {9400=>50,8540=>55,4850=>75,7800=>70,8500=>55,9380=>100,_=>return None})
}
pub fn expand(mut team:Vec<Enemy>)->Vec<Enemy>{
    if team.len()!=1||adds_at(&team[0]).is_none(){return team;}
    let boss=team[0];
    let ids:&[i32]=match boss.model {
        9400=>&[9401],8540=>&[8530],4850=>&[4072],7800=>&[7810],9380=>&[9381,9382,9383],
        8500=>{
            team.push(Enemy{npc:988008500,kind:NodeKind::Monster,bar:0,name:"深渊监视者·援军",..boss});
            &[]
        },_=>&[]
    };
    for &id in ids {
        if let Some(x)=ROSTER.iter().find(|x|x.spec.model==id&&x.tier=="add") {
            team.push(x.spec);
        }
    }
    team
}
pub fn vanilla_phase_pair(e:&Enemy)->Option<(Enemy,Enemy)>{
    if e.kind!=NodeKind::Boss||e.bar==0{return None;}
    match (e.model,e.npc) {
        (2120,950000292)=>Some((*e,Enemy{name:"“腐败女神”玛莲妮亚",model:2120,npc:21202056,think:21200000,..*e})),
        (4721,950000296)=>Some((Enemy{name:"“初始之王”葛孚雷",model:4720,npc:47200070,think:47200000,..*e},*e)),
        _=>None,
    }
}
pub fn replica(mut group:Vec<Enemy>,form:Option<i32>)->Vec<Enemy>{
    if group.len()==1 {
        if let Some(next)=next_form(&group[0])&&Some(next.model)==form {
            group[0]=next;
        } else if extended_flags_ready()&&let Some((p1,p2))=vanilla_phase_pair(&group[0]) {
            group[0]=if form==Some(p2.npc)||(p2.model!=p1.model&&form==Some(p2.model)) {p2} else {p1};
        }
    }
    group
}
pub fn encounter_ids(team:&[Enemy])->Result<Vec<u32>,String>{
    let mut ids=map_entities(team)?;
    if team.len()==1 {
        if let Some(next)=next_form(&team[0]) {
            for id in map_entities(&[next])? {if !ids.contains(&id){ids.push(id);}}
        } else if let Some((p1,p2))=vanilla_phase_pair(&team[0]) {
            for spec in [p1,p2] {
                if let Ok(extra)=map_entities(&[spec]) {
                    for id in extra {if !ids.contains(&id){ids.push(id);}}
                }
            }
        }
    }
    Ok(ids)
}
pub fn wave_ready(boss:&Enemy,hp:i32,max:i32)->bool{
    hp>0&&max>0&&adds_at(boss).is_some_and(|limit|i64::from(hp)*100<=i64::from(max)*i64::from(limit))
}
fn roster_tests()->Vec<Vec<Enemy>> {
    let mut entries:Vec<_>=ROSTER.iter().filter(|x|matches!(x.tier,"boss"|"trial")).collect();
    entries.sort_by_key(|x|if x.slot<=720{0}else{x.slot});
    entries.into_iter().map(|x|expand(vec![x.spec])).collect()
}
fn strong_variant(e:Enemy,seed:u64,cycle:usize)->Enemy{
    if e.npc!=987009100{return e;}
    let model=9100+((mix(seed^0x9100)%3+cycle as u64%3)%3) as i32;
    ROSTER.iter().find(|x|x.spec.model==model&&x.spec.act==e.act&&ordinary_strong(&x.spec))
        .map_or(e,|x|x.spec)
}
#[cfg(test)]
mod roster_unit_tests {
    use super::*;
    #[test]
    fn legacy_page_keeps_its_encounter_and_ai() {
        let list=parse_roster("erte|3705|3709|37050010|37030000|2|weak|520|骷髅侍从|Skeletal Page|768");
        let page=&list[0];
        assert_eq!((page.spec.name,page.en,page.spec.act,page.spec.think,page.slot),("上流随从","High Page",2,987003709,768));
    }
    #[test]
    fn actors_tsv_slots_and_flags_are_unique_and_collision_free() {
        let list=parse_roster(include_str!("../../extensions/roster/actors.tsv"));
        assert!(list.len()>=170,"expected full ERTE + Convergence actors.tsv");
        let mut entity_ids=std::collections::HashSet::new();
        // 48040599..=48040617 are reserved by extra_party_entity for Nightlords & phase transitions
        for reserved in 599u32..=617 {
            assert!(entity_ids.insert(EXTENDED_FIRST+reserved));
        }
        assert!(entity_ids.insert(48040720)); // Abyss Watcher ally slot
        for x in &list {
            if x.tier=="debug" {
                assert_eq!(x.slot,0,"debug actor {} must have slot 0",x.spec.name);
                continue;
            }
            assert!(x.slot>=618 && x.slot<EXTENDED_SLOTS,"actor {} slot {} out of safe range",x.spec.name,x.slot);
            let id=EXTENDED_FIRST+x.slot;
            assert!(entity_ids.insert(id),"entity collision for {} ({id})",x.spec.name);
            assert!(map_controls(id).is_some(),"missing controls for {id}");
            assert!(map_position_flags(id,0).is_some(),"missing pos flags for {id}");
        }
        let mut flags=std::collections::HashSet::new();
        for e in 0..EXTENDED_SLOTS {
            let id=EXTENDED_FIRST+e;
            let (r,b)=map_controls(id).unwrap();
            assert!(flags.insert(r)&&flags.insert(b),"duplicate control flag at slot {e}");
            for (f,_) in map_position_flags(id,0).unwrap() {
                assert!(flags.insert(f),"duplicate pos flag {f} at slot {e}");
            }
        }
    }
    #[test]
    fn mimic_excluded_from_combat_pool_and_available_for_chest_event() {
        let list=parse_roster(include_str!("../../extensions/roster/actors.tsv"));
        let mimics:Vec<_>=list.iter().filter(|x|matches!(x.spec.model,8510|2300)).collect();
        assert!(!mimics.is_empty(),"expected mimic entries in actors.tsv");
        for x in mimics {
            assert!(x.spec.retired,"mimic c{} must stay retired from normal combat pools",x.spec.model);
        }
        let m=mimic_enemy_from(&list,2).expect("expected ERTE c8510 mimic");
        assert_eq!(m.model,8510);
        assert_eq!(m.npc,987008510);
        assert_eq!(m.think,987008510);
        assert_eq!(m.act,2);
        assert!(!m.retired);
    }
}
