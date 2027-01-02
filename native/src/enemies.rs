use erdtree_tower::NodeKind;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Enemy {
    pub name: &'static str,
    pub model: i32,
    pub npc: i32,
    pub think: u32,
    pub act:u8,
    pub kind:NodeKind,
    pub bar:u32,
    /// 停用：保留名称编号与联机实体，但不再抽到
    pub retired:bool,
    /// DLC 敌人：在原有联机实体之后追加槽位
    pub dlc:bool,
    /// 仅单人：地图里没有预置实体（boss-pool.txt 第 11 列为 solo 或 trial），不分配联机槽位，联机时抽不到
    pub solo:bool,
    /// 后追加的实体与名称，不参与旧槽位排序。
    pub appended:bool,
    /// 2026-11 批量扩充的怪池（enemy-pools.txt 第 7 列 ext）：联机实体在扩展段 48040000 起（party-pool-slots.tsv），
    /// 没有事件守卫替身，所以不进事件房守卫与「坚持 30 秒」名单；预览名排在最后
    pub extended:bool,
}
/// 联机时只能抽到地图里预先摆放过的敌人；由运行时每帧同步
static PARTY:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
pub fn set_party(active:bool) {PARTY.store(active,std::sync::atomic::Ordering::Relaxed);}
pub(crate) fn party()->bool {PARTY.load(std::sync::atomic::Ordering::Relaxed)}
/// 停用的不抽；仅单人的（地图里没有联机实体）联机时不抽；没有 DLC 时不抽 DLC 敌人
fn selectable(e:&Enemy,party:bool)->bool {!e.retired&&!(party&&(e.solo||e.extended&&!extended_flags_ready()))&&(!e.dlc||erdtree_tower::dlc::enemies_allowed())}
/// 扩展联机实体用的旗标组（45018xxx、45019xxx、45027xxx、45028xxx、45029xxx）在游戏里存在才在联机里抽扩展怪池；
/// 万一缺失，扩展敌人只在单人出现，联机照旧（双方读的是同一份游戏数据，结果一致）。检查一次后缓存
pub fn extended_flags_ready()->bool {
    #[cfg(test)] {true}
    #[cfg(not(test))] {
        use std::sync::atomic::{AtomicU8,Ordering};use fromsoftware_shared::FromStatic;
        static STATE:AtomicU8=AtomicU8::new(0);
        match STATE.load(Ordering::Relaxed) {1=>return true,2=>return false,_=>{}}
        let Ok(flags)=(unsafe {eldenring::cs::CSEventFlagMan::instance()}) else{return false;};
        let blocks=&flags.virtual_memory_flag.flag_block_descriptors;
        let ready=[45018u32,45019,45027,45028,45029].iter().all(|b|blocks.find(b).is_some());
        STATE.store(if ready {1}else{2},Ordering::Relaxed);
        if !ready {crate::log("POOL_EXPANSION flag blocks 45018/45019/45027/45028/45029 missing; extended enemies stay solo-only");}
        ready
    }
}
/// Boss 与精英版 Boss 的参数编号段（BossAssets.Npc）；DLC 怪物池的编号也在 950000000 之上，不能只比大小
pub fn boss_npc(npc:i32)->bool {(950000000..950100000).contains(&npc)}
// 950000344/345 保留给原双王槽位；拓展包 pool Boss 序号在此基础上偏移 1
fn boss_index(e:&Enemy)->i32 {(e.npc-950000000)/2-i32::from(e.extended)}
fn boss_pool_text()->&'static str {
    static TEXT:LazyLock<&'static str>=LazyLock::new(||
        erdtree_tower::assets::scene_text("boss-pool.txt",include_str!("../../scene-assets/boss-pool.txt")));
    *TEXT
}
fn enemy_pools_text()->&'static str {
    static TEXT:LazyLock<&'static str>=LazyLock::new(||
        erdtree_tower::assets::scene_text("enemy-pools.txt",include_str!("../../scene-assets/enemy-pools.txt")));
    *TEXT
}
fn party_pool_slots_text()->&'static str {
    static TEXT:LazyLock<&'static str>=LazyLock::new(||
        erdtree_tower::assets::scene_text("party-pool-slots.tsv",include_str!("../../scene-assets/party-pool-slots.tsv")));
    *TEXT
}
/// 敌人的来源参数行（捕灵壶按它对应骨灰）：Boss / 精英版 Boss 取 boss-pool 第 5 列的原版参数行，怪池敌人就是自己的参数行
pub fn source_npc(spec:&Enemy)->i32 {
    if !boss_npc(spec.npc) {return spec.npc;}
    let index=boss_index(spec) as u32;
    boss_pool_text().lines().filter(|l|!l.trim().is_empty()).find_map(|line|{
        let p:Vec<_>=line.split('|').collect();
        (p.get(2)?.parse::<u32>().ok()?==index).then(||p.get(4)?.parse::<i32>().ok()).flatten()
    }).unwrap_or(spec.npc)
}
fn enemy(name: &'static str, model: i32,act:u8,kind:NodeKind) -> Enemy {
    Enemy {
        name,
        model,
        npc: 900000000 + model * 10000,
        think: model as u32 * 10000,
        act,kind,bar:0,retired:false,dlc:false,solo:false,appended:false,extended:false,
    }
}
/// 预览名称追加在普通怪之后的 Boss 序号起点（DLC 的融泥骑士、黄金河马、贝勒、拉塔恩、梅瑟莫）
#[cfg(test)]
const LATE_BOSS_FIRST:i32=153;
#[cfg(test)]
const WOLF_AND_SKELETON:[i32;2]=[4070,3510];
#[cfg(test)]
const LATEST_POOL_MODELS:[i32;3]=[4000,4491,4460];
#[cfg(test)]
static PREVIEW_NAMES:LazyLock<Vec<&'static str>>=LazyLock::new(|| {
    let mut names=Vec::new();
    // 追加顺序固定：旧敌人、旧 Boss、DLC 敌人、新 Boss、新普通怪、再之后追加的 Boss（序号 153 起），保持名称编号不变。
    let late=|e:&Enemy|e.npc>=950000000+LATE_BOSS_FIRST*2;
    let old=||POOLS.iter().filter(|e|!e.extended);
    for name in old().filter(|e|!e.dlc&&!e.appended).map(|e|e.name).chain(BOSSES.iter().filter(|(_,e)|!e.appended).map(|(_,e)|e.name))
        .chain(old().filter(|e|e.dlc).map(|e|e.name)).chain(BOSSES.iter().filter(|(_,e)|e.appended&&!late(e)).map(|(_,e)|e.name))
        .chain(old().filter(|e|e.appended&&!WOLF_AND_SKELETON.contains(&e.model)&&!LATEST_POOL_MODELS.contains(&e.model)).map(|e|e.name)).chain(BOSSES.iter().filter(|(_,e)|late(e)&&e.npc<950000318).map(|(_,e)|e.name))
        .chain(std::iter::once(LEGACY_GARGOYLE_PREVIEW)).chain(BOSSES.iter().filter(|(_,e)|(950000318..950000328).contains(&e.npc)).map(|(_,e)|e.name))
        .chain(POOLS.iter().filter(|e|LATEST_POOL_MODELS.contains(&e.model)).map(|e|e.name)).chain(BOSSES.iter().filter(|(_,e)|e.npc>=950000328).map(|(_,e)|e.name)).chain(old().filter(|e|WOLF_AND_SKELETON.contains(&e.model)).map(|e|e.name))
        .chain(POOLS.iter().filter(|e|e.extended).map(|e|e.name)) {if !names.contains(&name){names.push(name);}}
    names
});
fn preview_counts(group:&[Enemy])->Vec<(&'static str,usize)> {
    let mut counts:Vec<(&str,usize)>=Vec::new();
    for enemy in group {
        if let Some((_,count))=counts.iter_mut().find(|(name,_)|*name==enemy.name){*count+=1;}else{counts.push((enemy.name,1));}
    }
    counts
}
pub fn preview_names(group:&[Enemy])->String {
    preview_counts(group).into_iter().map(|(name,count)|{
        let name=if erdtree_tower::localization::english() {
            ROSTER.iter().find(|x|x.spec.name==name).map(|x|x.en.to_owned()).unwrap_or_else(||crate::i18n::t(name))
        } else {
            crate::i18n::t(name)
        };
        if count>1{format!("{name} ×{count}")}else{name}
    }).collect::<Vec<_>>().join("  ·  ")
}
#[cfg(test)]
fn preview_texts(group:&[Enemy])->Vec<i32> {
    preview_counts(group).into_iter().map(|(name,count)|ROSTER.iter().find(|x|x.spec.name==name||x.spec.model==8500&&name=="深渊监视者·援军").map(|x|bar_text(&x.spec).unwrap()).unwrap_or_else(||preview_text(PREVIEW_NAMES.iter().position(|n|*n==name).expect("Preview enemy missing"),count))).collect()
}
/// 预览名文本：前 312 个在 9510000 起（之后的 9515000 是护符换购文本），再往后放在空着的 9516000～9518999（最多 187 个）。
/// 与 scene-builder/MelinaAssets.PreviewId 一致
#[cfg(test)]
const PREVIEW_FIRST_LIMIT:usize=312;
#[cfg(test)]
const PREVIEW_OVERFLOW_FIRST:i32=9516000;
#[cfg(test)]
fn preview_text(index:usize,count:usize)->i32 {
    let base=if index<PREVIEW_FIRST_LIMIT {9510000+index as i32*16}else{PREVIEW_OVERFLOW_FIRST+(index-PREVIEW_FIRST_LIMIT) as i32*16};
    base+count.min(15) as i32
}
const CRYSTALIAN_MODEL:i32=3350;
static POOLS:LazyLock<Vec<Enemy>>=LazyLock::new(||enemy_pools_text().lines().filter(|l|!l.trim().is_empty()).map(|line| {
    let p:Vec<_>=line.split('|').collect();
    let kind=match p[1]{"weak"=>NodeKind::Monster,"elite"=>NodeKind::Elite,"boss"=>NodeKind::Boss,_=>panic!("Invalid enemy tier")};
    // party 为已补齐联机实体的追加敌人；solo 保留用于未移植敌人。DLC 与追加敌人的停用标记在第 7 列（保留联机实体编号）。
    let flag=p.get(5).copied().unwrap_or("");let extra=p.get(6).copied().unwrap_or("");
    assert!(matches!(flag,""|"retired"|"dlc"|"solo"|"party")&&matches!(extra,"")||(matches!(flag,"dlc"|"party")&&matches!(extra,"retired"|"ext")),"Invalid enemy pool flag");
    let model:i32=p[2].parse().unwrap();
    // 停用模型保留原始行与联机槽位，避免后续实体编号变化。
    let mut spec=Enemy{retired:flag=="retired"||extra=="retired"||matches!(model,CRYSTALIAN_MODEL|4191|4960|5410|6060|5850),dlc:flag=="dlc",solo:flag=="solo",appended:matches!(flag,"solo"|"party"),extended:extra=="ext",..enemy(p[4],model,p[0].parse().unwrap(),kind)};
    // 扩充怪池的变体：第 8、9 列是原版参数行与 AI 行（同一模型的不同武器 / 打法），塔内参数行是 900000000 + 原版行；
    // 没有这两列时与原有怪池相同，用模型号×10000（两种写法对基础行算出的编号一样）
    if let (Some(source),Some(think))=(p.get(7),p.get(8)) {
        assert!(spec.extended,"Only extended pool rows may name a source row");
        let source:i32=source.parse().unwrap();assert_eq!(source/10000,spec.model,"Variant source must belong to the model");
        spec.npc=900000000+source;spec.think=think.parse().unwrap();
        // AI 行原则上取同模型的；同模型没有 AI 行的少数变体（大白狼、两种白金之子）取同系列（编号前三位相同）的
        assert_eq!(spec.think/100000,source as u32/100000,"Variant AI must belong to the model family");
    }
    // 按具体 NPC 行退出抽取，保留其他变体、预览编号与联机预置实体。
    spec.retired|=matches!(spec.npc,
        930101651|942410150|950110091|935500000|
        930101172|922700000| // 一幕：重装双剑、巨蟹
        955400000|931810000|956300000| // 二幕：幽影地狼、红狼、大龙虾
        938100000|959800000|962510000|963100000|945610068|958720091); // 三幕重复变体
    spec
}).collect());
pub const POOL_NAME_FIRST:i32=9610000;
pub const BOSS_NAME_FIRST:i32=9600000;
static POOL_NAMES:LazyLock<Vec<&'static str>>=LazyLock::new(||{let mut names=Vec::new();for e in POOLS.iter(){if !names.contains(&e.name){names.push(e.name);}}names});
pub fn pool_name_count()->usize {POOL_NAMES.len()}
pub fn boss_name_count()->usize {BOSSES.len()}
include!("roster.rs");
pub const ERTE_NAME_FIRST:i32=9670000;
pub static ERTE:LazyLock<Vec<Enemy>>=LazyLock::new(||include_str!("erte-debug.txt").lines().map(|line|{
    let v:Vec<_>=line.split('|').collect();
    let act=v[3].parse().unwrap();
    let kind=if act==3 {NodeKind::Boss}else{NodeKind::Elite};
    Enemy{npc:v[1].parse().unwrap(),think:v[2].parse().unwrap(),solo:true,bar:u32::from(kind==NodeKind::Boss),
        ..enemy(v[4],v[0].parse().unwrap(),act,kind)}
}).collect());
/// 爬塔会刷出的全部敌人（含褪色者 NPC）
pub fn tower_npc(npc:i32)->bool {
    static ALL:LazyLock<std::collections::HashSet<i32>>=LazyLock::new(||
        ERTE.iter().chain(ROSTER.iter().map(|x|&x.spec)).chain(POOLS.iter()).chain(BOSSES.iter().map(|(_,e)|e))
            .map(|e|e.npc).chain(crate::tarnished_foes::TARNISHED.iter().map(|t|t.npc)).collect());
    ALL.contains(&npc)
}
pub fn erte_matches(e:&Enemy,query:&str)->bool {
    let q=query.trim().to_ascii_lowercase();
    q=="erte"||format!("c{}",e.model).contains(&q)||e.npc.to_string().contains(&q)||crate::i18n::matches(e.name,&q)
}
pub fn erte_text(id:i32)->bool {
    (ERTE_NAME_FIRST..ERTE_NAME_FIRST+10000).contains(&id)&&(ERTE.iter().any(|e|ERTE_NAME_FIRST+e.model==id)||ROSTER.iter().any(|x|ERTE_NAME_FIRST+x.spec.model==id))
}
pub fn erte_bar_label(id:i32)->Option<&'static str> {
    if !(ERTE_NAME_FIRST..ERTE_NAME_FIRST+10000).contains(&id) {return None;}
    let model=id-ERTE_NAME_FIRST;
    if let Some(e)=ERTE.iter().find(|e|e.model==model) {return Some(e.name);}
    if let Some(x)=ROSTER.iter().find(|x|x.spec.model==model) {return Some(x.spec.name);}
    None
}
pub fn bar_text(spec:&Enemy)->Option<i32> {
    if spec.model==0 && let Some(id)=crate::tarnished_foes::bar_id(spec) {return Some(id);}
    if spec.npc==988008500{return Some(ERTE_NAME_FIRST+8500);}
    if roster_extra(spec).is_some()||ERTE.iter().any(|e|e.npc==spec.npc && e.model==spec.model) {return Some(ERTE_NAME_FIRST+spec.model);}
    if spec.bar>0 {return Some(BOSS_NAME_FIRST+spec.bar as i32-1);}
    if boss_npc(spec.npc) {return Some(BOSS_NAME_FIRST+boss_index(spec));}
    POOL_NAMES.iter().position(|n|*n==spec.name).map(|i|POOL_NAME_FIRST+i as i32)
}
pub fn bar_rank(spec:&Enemy)->u8 {if spec.bar>0 {0}else if boss_npc(spec.npc)||spec.kind==NodeKind::Boss {1}else if spec.kind==NodeKind::Elite {2}else{3}}
/// 回归检查：这些高压敌人不能进入普通房强怪池。
#[cfg(test)]
const NOT_IN_ORDINARY_ROOMS:[i32;4]=[4290,5040,4460,5513];
// 保留原参数及联机槽位；这里只拆分普通房强怪与精英房的抽取资格。
const ORDINARY_STRONG_MODELS:[i32;19]=[
    4340,3970,4351,3300,4352,4353,4354,4355,4120,4490,
    3451,3170,4164,4550,5080,5270,
    3704,3901,4356,
];
fn ordinary_strong(e:&Enemy)->bool {
    if let Some(x)=roster_extra(e){return matches!(x.tier,"strong"|"variant");}
    ORDINARY_STRONG_MODELS.contains(&e.model)||matches!((e.act,e.model),
        (1,4240|3010|3020|5271)|(2,3810|5550|5421)|(3,5081|5840|3900|5931|3061|5320|5061))
}
fn field_pool()->impl Iterator<Item=Enemy> {
    POOLS.iter().copied().filter(|e|!e.retired)
    .filter(|e|e.kind!=NodeKind::Elite||!matches!((e.act,e.model),(2,3400|3600|4130)|(3,4260))).map(|mut e|{
        match (e.act,e.model) {
            (2,5251)=>e.kind=NodeKind::Monster,
            (1,5271)|(2,5513|5640|5550|5421|5081)|(3,3900|5931)=>e.kind=NodeKind::Elite,
            _=>{}
        }
        if e.kind==NodeKind::Elite {e.act=match e.model {2140=>1,3910|4220|5040|5960=>2,5250|5081=>3,_=>e.act};}
        e
    }).chain(ROSTER.iter().filter(|x|!x.spec.retired&&matches!(x.tier,"weak"|"strong"|"elite")).map(|x|x.spec))
}
pub fn elite_combatant(e:&Enemy)->bool {e.kind==NodeKind::Elite&&!ordinary_strong(e)}
pub fn act1_elite_npc(npc:i32)->bool {
    boss_npc(npc)
        ||super::tarnished_foes::TARNISHED.iter().any(|t|t.npc==npc&&t.kind!=NodeKind::Monster)
        ||field_pool().any(|e|e.act==1&&e.npc==npc&&elite_combatant(&e))
}
pub fn paced_combatant(e:&Enemy)->bool {e.kind==NodeKind::Elite}
#[test]
fn revenant_stays_in_act_three_elites_and_act_one_bosses_exclude_cleanrot_and_revenant() {
    assert!(POOLS.iter().any(|e|e.act==3&&e.model==4020&&e.kind==NodeKind::Elite&&!e.retired));
    for &(id,e) in BOSSES.iter().filter(|(_,e)|e.act==1&&matches!(e.model,3800|4020)) {
        assert!(!encounter_allowed(NodeKind::Boss,id),"{}",e.name);
    }
    assert!(POOLS.iter().any(|e|e.act==1&&e.model==3800&&e.kind==NodeKind::Elite&&!e.retired));
}
#[test]
fn expanded_early_enemies_work_in_solo_and_party_without_leaking_chariots() {
    for (act,model,kind) in [(1,4070,NodeKind::Monster),(1,3510,NodeKind::Monster),(2,4381,NodeKind::Monster),(3,3610,NodeKind::Monster),(1,4000,NodeKind::Monster),(1,4491,NodeKind::Monster),(2,3850,NodeKind::Monster),(2,4210,NodeKind::Monster),(2,4460,NodeKind::Elite)] {
        let spec=POOLS.iter().find(|e|e.act==act&&e.model==model).unwrap();
        assert_eq!(spec.kind,kind);assert!(!spec.retired&&!spec.solo&&!spec.dlc);
        assert!(map_entities(&[*spec;3]).is_ok());
        for party in [false,true] {
            assert!((0..1000).any(|seed|roster_in(kind,seed,seed as usize%24,0,act,party).iter().any(|e|e.model==model)));
            for layer in 0..12 {for seed in 0..100 {
                assert!(roster_in(NodeKind::Monster,seed,0,layer,2,party).iter().all(|e|e.model!=4460));
            }}
        }
    }
}
/// 无尽模式第 4 幕起：按本幕种子、幕数与节点序号确定性地从 1、2、3 幕怪物池中随机抽取一幕
pub fn pool_act(seed:u64,act:u8,kind:NodeKind,ordinal:usize)->u8 {
    if act<=3 {act.max(1)} else {
        let tag=match kind {NodeKind::Boss=>3u64,NodeKind::Elite=>2,NodeKind::Monster=>1,_=>0};
        (mix(seed^(u64::from(act)<<40)^(ordinal as u64).wrapping_mul(0x9e3779b97f4a7c15)^tag^0x656e646c657373)%3) as u8+1
    }
}
pub fn event_roster(seed:u64,node:usize,layer:usize,act:u8,altar:bool,slot:u8)->Vec<Enemy> {
    let ordinal=if altar {node} else {node*3+usize::from(slot)};
    event_roster_in(seed,ordinal,layer,act,altar,party())
}
pub(super) fn event_roster_in(seed:u64,ordinal:usize,layer:usize,act:u8,altar:bool,party:bool)->Vec<Enemy> {
    let act=pool_act(seed,act,NodeKind::Event,ordinal);
    let stage=layer.min(11)/3;
    let count=if altar {stage+1}else{[2,3,3,4][stage]};
    (0..count).map(|i|choose_guard(NodeKind::Monster,seed,ordinal*count+i,act,party)).collect()
}
/// 事件守卫与「坚持 30 秒」：扩展怪池没有守卫替身，不参与
fn choose_guard(kind:NodeKind,seed:u64,ordinal:usize,act:u8,party:bool)->Enemy {
    select(field_pool().filter(|e|!e.extended&&e.act==act&&e.kind==kind&&(kind!=NodeKind::Elite||!ordinary_strong(e))).collect(),seed,ordinal,party)
}
/// 「坚持 30 秒」大混战名单：2 名精英 + 6 名普通怪（共 8 名），确保联机 map_entities 全部可映射且槽位充足。
pub fn survival_roster(seed:u64,ordinal:usize,layer:usize,act:u8)->Vec<Enemy> {
    survival_roster_in(seed,ordinal,layer,act,party())
}
fn survival_roster_in(seed:u64,ordinal:usize,_layer:usize,act:u8,party:bool)->Vec<Enemy> {
    let act=pool_act(seed,act,NodeKind::Event,ordinal);
    let mut group=Vec::with_capacity(erdtree_tower::new_events::SURVIVAL_COUNT);
    for i in 0..2 {
        let mut candidate=choose_guard(NodeKind::Elite,seed^0x5017_e117,ordinal*8+i,act,party);
        if party&&map_entities(&[candidate]).is_err() {
            candidate=choose_guard(NodeKind::Monster,seed^0x5017_e117,ordinal*8+i,act,party);
        }
        group.push(candidate);
    }
    for i in 0..6 {
        group.push(choose_guard(NodeKind::Monster,seed^0x5017_0006,ordinal*8+2+i,act,party));
    }
    if party&&map_entities(&group).is_err() {
        // 极端情况下（同一模板超过预置槽位数）逐只筛选可用模板，保证联机永不失败
        group.clear();
        let mut attempt=0usize;
        while group.len()<erdtree_tower::new_events::SURVIVAL_COUNT&&attempt<64 {
            let candidate=choose_guard(NodeKind::Monster,seed^0x5017_fa11_u64.wrapping_add(attempt as u64*131),ordinal*16+attempt,act,true);
            attempt+=1;
            let mut trial=group.clone();
            trial.push(candidate);
            if map_entities(&trial).is_ok() {group=trial;}
        }
    }
    group
}
/// 斗兽场开盘排除模型：虾/蟹、火焰战车、固定花/船、巨龙/飞鸟/卡墙巨兽及远程风筝/杂兵
const ARENA_EXCLUDED_MODELS:[i32;29]=[
    4420,5630,2270,2272,5640, // 巨型螯虾、大龙虾、巨蟹、黑蟹、大螃蟹
    4460,4480,4481,4950,      // 火焰战车、米兰达之花、唤声船
    4220,4240,4241,5061,5550, // 陆生章鱼、指虫/吸盘怪
    4560,4561,5192,4164,4550, // 巨鸦、蜘蛛蝎、野狗/巨犬
    4620,4511,5120,4910,4911, // 艾斯缇、死龙、狂龙贝勒、土龙
    5200,4640,4670,4980,4660, // 梅蒂尔、腐烂树灵、祖灵之王、死之鸟、魔像守卫
];
const ARENA_EXCLUDED_EXTRA:[i32;4]=[3630,2031,4730,3170]; // 巨大神谕众使者、满月女王、碎星拉塔恩、白金弓箭手

fn arena_candidate_allowed(e:&Enemy,party:bool)->bool {
    if e.retired || e.extended || !selectable(e,party) {return false;}
    if ARENA_EXCLUDED_MODELS.contains(&e.model) || ARENA_EXCLUDED_EXTRA.contains(&e.model) || e.model==4311 {return false;}
    if e.name.contains('双') || e.name.contains('三') || e.name.contains('＋') || e.name.contains('虾') || e.name.contains('蟹') {return false;}
    if party && map_entities(&[*e]).ok().is_none_or(|ids|super::map_guards::entity(ids[0]).is_err()) {return false;}
    true
}

/// 「斗兽场开盘」跨幕大混搭对决名单：汇总全 1~3 幕精英、强怪与单人经典 Boss（不含虾/蟹等怪），确定性抽出 2 只不同模型的斗士。
pub fn arena_bet_pair(seed:u64,ordinal:usize,act:u8)->[Enemy;2] {
    arena_bet_pair_in(seed,ordinal,act,party())
}
fn arena_bet_pair_in(seed:u64,ordinal:usize,act:u8,party:bool)->[Enemy;2] {
    let mut pool:Vec<Enemy>=Vec::new();
    let mut seen=std::collections::HashSet::new();
    // 1. 全幕精英与强怪骑士团（含 1/2/3 幕跨幕混搭）
    for e in field_pool().filter(|e|e.kind==NodeKind::Elite) {
        if arena_candidate_allowed(&e,party) && seen.insert((e.model,e.npc)) {
            pool.push(Enemy{bar:0,..e});
        }
    }
    // 2. 全幕单人经典 Boss / 小 Boss（清零 Boss 血条编号，支持精英 vs Boss、Boss vs Boss 混搭）
    for &(_,e) in BOSSES.iter() {
        let candidate=Enemy{bar:0,..e};
        if arena_candidate_allowed(&candidate,party) && seen.insert((candidate.model,candidate.npc)) {
            pool.push(candidate);
        }
    }
    let mixed_seed=seed^(u64::from(act)<<32);
    let red=select(pool.clone(),mixed_seed^0xa8e2_0001,ordinal*2,party);
    let blue_pool:Vec<Enemy>=pool.into_iter().filter(|e|e.model!=red.model&&(!party||map_entities(&[red,*e]).is_ok())).collect();
    let blue=select(blue_pool,mixed_seed^0xa8e2_0002,ordinal*2+1,party);
    [red,blue]
}
#[test]
fn arena_bet_pair_picks_two_distinct_elites_deterministically() {
    for party in [false,true] {
        let mut saw_boss=false;
        let mut saw_elite=false;
        for act in 1..=4u8 {
            for seed in 0..48u64 {
                let pair=arena_bet_pair_in(seed,7,act,party);
                assert_eq!(pair,arena_bet_pair_in(seed,7,act,party));
                assert_ne!(pair[0].model,pair[1].model,"act={act} seed={seed} party={party}");
                for e in pair {
                    assert!(!e.extended&&!e.retired&&selectable(&e,party));
                    assert!(!ARENA_EXCLUDED_MODELS.contains(&e.model)&&!e.name.contains('虾')&&!e.name.contains('蟹'));
                    if e.kind==NodeKind::Boss {saw_boss=true;}
                    if e.kind==NodeKind::Elite {saw_elite=true;}
                }
                if party {
                    assert!(super::map_guards::Guards::new(pair.to_vec()).is_ok(),"act={act} seed={seed} pair={:?}",pair.map(|e|e.name));
                }
            }
        }
        assert!(saw_boss&&saw_elite,"mixed pool should include both bosses and elites (party={party})");
    }
}
#[test]
fn three_chests_draw_different_guard_groups_and_disjoint_entities() {
    for act in 1..=3 {for layer in 0..12 {for seed in 0..32 {
        let mut earlier=vec![];
        let mut seen=std::collections::HashSet::new();
        let mut groups=std::collections::HashSet::new();
        for slot in 0..3 {
            let group=event_roster_in(seed,9*3+slot,layer,act,false,true);
            let mut models=group.iter().map(|e|e.model).collect::<Vec<_>>();models.sort_unstable();
            assert!(groups.insert(models));
            let all=[&earlier[..],&group[..]].concat();
            let ids=map_entities(&all).unwrap();
            for &id in &ids[earlier.len()..] {assert!(seen.insert(id));}
            earlier=all;
        }
    }}}
}
#[test]
fn event_guards_only_use_regular_enemies() {
    for party in [false,true] {for act in 1..=3 {for altar in [false,true] {for layer in 0..12 {for seed in 0..100 {
        let group=event_roster_in(seed,7,layer,act,altar,party);
        let expected=if altar {layer/3+1}else{[2,3,3,4][layer/3]};
        assert_eq!(group.len(),expected);
        assert_eq!(group,event_roster_in(seed,7,layer,act,altar,party));
        assert!(group.iter().all(|e|e.kind==NodeKind::Monster&&!boss_npc(e.npc)&&selectable(e,party)));
        if party {assert!(map_entities(&group).is_ok());}
    }}}}}
}
#[test]
fn endless_guard_waves_from_different_acts_share_one_room() {
    // 联机事件房按波次累加分配实体（Guards::after）：无尽模式里每波可能来自不同幕的怪池
    let mut mixed=0;
    for act in 4..=12u8 {for node in [7usize,24,42,63] {for seed in 0..40u64 {for layer in [0usize,5,11] {
        let mut all=Vec::new();
        for slot in 0..3usize {
            let wave=event_roster_in(seed,node*3+slot,layer,act,false,true);
            all.extend(wave);
            let ids=map_entities(&all).unwrap_or_else(|e|panic!("act={act} node={node} seed={seed} slot={slot}: {e}"));
            assert_eq!(ids.iter().collect::<std::collections::HashSet<_>>().len(),ids.len(),"entity reused");
        }
        if all.iter().any(|e|e.act!=all[0].act) {mixed+=1;}
    }}}}
    assert!(mixed>0,"test should cover rooms whose waves come from different acts");
}
pub fn roster(kind: NodeKind, seed: u64, ordinal: usize, layer: usize,act:u8) -> Vec<Enemy> {expand(roster_in(kind,seed,ordinal,layer,act,party()))}
#[cfg(test)]
pub(super) fn party_roster_for_test(kind:NodeKind,seed:u64,ordinal:usize,layer:usize,act:u8)->Vec<Enemy>{roster_in(kind,seed,ordinal,layer,act,true)}
fn roster_in(kind: NodeKind, seed: u64, ordinal: usize, layer: usize,act:u8,party:bool) -> Vec<Enemy> {
    let mut group=roster_group(kind,seed,ordinal,layer,act,party);
    if kind==NodeKind::Monster {
        let strong:Vec<_>=group.iter().copied().filter(|e|e.kind==NodeKind::Elite).collect();
        let weak:Vec<_>=group.iter().copied().filter(|e|e.kind==NodeKind::Monster).collect();
        if strong.len()==2&&weak.len()==2 {return vec![strong[0],weak[0],strong[1],weak[1]];}
        group.sort_by_key(|e|e.kind!=NodeKind::Monster);
    }
    group
}
fn roster_group(kind: NodeKind, seed: u64, ordinal: usize, layer: usize,act:u8,party:bool) -> Vec<Enemy> {
    let act=pool_act(seed,act,kind,ordinal);
    if kind == NodeKind::Boss { return boss_roster(kind,seed,ordinal,act,party); }
    let stage = layer.min(11) / 3;
    if kind==NodeKind::Elite {
        let first=choose_elite(seed,ordinal,act,party);
        if stage==0 {return vec![first];}
        if stage<3 {return vec![first,choose_strong(seed,ordinal,act,party)];}
        for offset in 1..=(POOLS.len()+BOSSES.len())*4 {
            let second=choose_elite(seed,ordinal+offset,act,party);
            if second.npc!=first.npc&&second.model!=first.model {return vec![first,second];}
        }
        unreachable!("Every act must have two distinct eligible elites");
    }
    let (strong, weak) = match (kind, stage) {
        (_, 0) => (0, 2),
        (_, 1) => (0, 3),
        (_, 2) => (1, 2),
        _ => (2, 2),
    };
    (0..strong).map(|i|choose_strong(seed,ordinal*strong+i,act,party))
        .chain((0..weak).map(|i| choose_in(NodeKind::Monster, seed, ordinal * weak + i,act,party))).collect()
}
fn choose_strong(seed:u64,ordinal:usize,act:u8,party:bool)->Enemy {
    let pests=BOSSES.iter().filter(|(_,e)|act==2&&e.npc==950000202).map(|(_,e)|Enemy{kind:NodeKind::Elite,npc:e.npc+1,bar:0,..*e});
    let pool:Vec<_>=field_pool().filter(|e|e.act==act&&e.kind==NodeKind::Elite&&ordinary_strong(e)).chain(pests).collect();
    let size=pool.iter().filter(|e|selectable(e,party)).count().max(1);
    strong_variant(select(pool,seed,ordinal,party),seed,ordinal/size)
}
fn choose_elite(seed:u64,ordinal:usize,act:u8,party:bool)->Enemy {
    let draw=ordinal.wrapping_add((seed%4) as usize);
    if act!=1&&draw%4!=0 {
        let boss_ordinal=(draw/4)*3+draw%4-1;
        let group=boss_roster(NodeKind::Elite,seed/4,boss_ordinal,act,party);
        return group[mix(seed^(ordinal as u64).wrapping_mul(0x9e3779b97f4a7c15)) as usize%group.len()];
    }
    if act==1 {
        select(field_pool().filter(|e|e.act==1&&e.kind==NodeKind::Elite&&!ordinary_strong(e))
            .chain(BOSSES.iter().filter(|(_,e)|encounter_act(e)==1&&elite_only(e)&&!ordinary_strong(e)).map(|(_,e)|Enemy{act,npc:e.npc+1,kind:NodeKind::Elite,bar:0,..*e})).collect(),seed/4,ordinal,party)
    } else if !party && cfg!(not(test)) {
        let mut pool:Vec<Enemy>=field_pool().filter(|e|e.act==act&&e.kind==NodeKind::Elite&&!ordinary_strong(e)).collect();
        if act==2&&erte_extra_ready() {
            for &e in ERTE.iter().filter(|e|e.act==act&&ERTE_EXTRA_ELITE_MODELS.contains(&e.model)) {
                pool.push(Enemy{kind:NodeKind::Elite,bar:0,solo:false,extended:true,..e});
            }
        }
        pool.extend(crate::tarnished_foes::elites_for(act,erdtree_tower::dlc::enemies_allowed()));
        select(pool,seed/4,draw/4,party)
    } else if act==2&&(!party||extended_flags_ready())&&erte_extra_ready() {
        let mut pool:Vec<Enemy>=field_pool().filter(|e|e.act==act&&e.kind==NodeKind::Elite&&!ordinary_strong(e)).collect();
        for &e in ERTE.iter().filter(|e|e.act==act&&ERTE_EXTRA_ELITE_MODELS.contains(&e.model)) {
            pool.push(Enemy{kind:NodeKind::Elite,bar:0,solo:false,extended:true,..e});
        }
        select(pool,seed/4,draw/4,party)
    } else {choose_in(NodeKind::Elite,seed/4,draw/4,act,party)}
}

#[test]
fn crystalians_leave_all_draws_without_shifting_party_slots() {
    for party in [false,true] {
        for ordinal in 0..64 {
            let pick=choose_elite(0,ordinal,1,party);
            assert_ne!(pick.model,3350,"party={party} seed=0 ordinal={ordinal} npc={}",pick.npc);
        }
        for act in 1..=3 {for dlc in [false,true] {for kind in [NodeKind::Elite,NodeKind::Boss] {
            for ids in boss_options(kind,act,party,dlc) {
                let group=boss_group(kind,act,&ids);
                assert!(!group.is_empty()&&group.iter().all(|e|e.model!=3350));
            }
        }}}
    }
    assert!(debug_pool().iter().all(|e|e.model!=3350));
    assert!(POOLS.iter().chain(BOSSES.iter().map(|(_,e)|e)).filter(|e|e.model==3350).all(|e|e.retired));
    for npc in [933500000,950000098,950000099] {
        assert!(MAP_ENTITIES.iter().any(|(e,ids)|e.npc==npc&&e.model==3350&&!ids.is_empty()));
    }
}
#[test]
fn duplicate_variants_leave_draws_but_keep_party_slots() {
    let retired=[930101172,922700000,955400000,931810000,956300000,938100000,
        959800000,962510000,963100000,945610068,958720091,950000123,950000148];
    for npc in retired {
        assert!(MAP_ENTITIES.iter().any(|(e,ids)|e.npc==npc&&!ids.is_empty()),"missing slot {npc}");
        assert!(!debug_pool().iter().any(|e|e.npc==npc),"still in field pool: {npc}");
    }
    for (act,tier,npc) in [(1,2,930102172),(2,2,950000203),(2,3,950000075),(2,3,944200000),(3,3,945600000),(3,3,950000339)] {
        assert!(debug_pool().iter().any(|e|e.npc==npc&&e.act==act&&debug_tier(e)==tier),"missing {npc}");
    }
    for i in [61,74] {
        assert!(![NodeKind::Elite,NodeKind::Boss].into_iter().any(|k|boss_eligible(k,&BOSSES[i].1)));
    }
    for i in [55,98,114] {assert!(boss_eligible(NodeKind::Boss,&BOSSES[i].1));}
}
#[test]
fn revised_field_tiers_keep_original_map_entities() {
    for (act,tier,models) in [
        (1,2,&[3020,5271][..]),(2,1,&[5251][..]),(2,2,&[5550,5421][..]),
        (2,3,&[4220,5040,5960,4420,5640,5513][..]),
        (3,2,&[5081,5840,3900,5931,3061,5320,5061][..]),(3,3,&[4560][..]),
    ] {
        for &model in models {
            let entries:Vec<_>=field_pool().filter(|e|e.model==model).collect();
            assert!(!entries.is_empty(),"{model}");
            for e in entries {
                assert_eq!((e.act,debug_tier(&e)),(act,tier),"{}",e.name);
                map_entities(&[e]).unwrap();
            }
        }
    }
    assert!(!field_pool().any(|e|matches!(e.npc,930101651|942410150|950110091|935500000)));
}
#[test]
fn shadow_realm_cemetery_shade_is_act_two_elite() {
    let shade=field_pool().find(|e|e.model==5513).unwrap();
    assert!(shade.act==2&&elite_combatant(&shade)&&shade.dlc&&!shade.retired);
    assert_eq!(map_entities(&[shade]).unwrap(),[48040117]);
}
#[test]
fn ordinary_rosters_follow_wave_order_with_valid_party_entities() {
    use erdtree_tower::encounter::{Role::*,Outcome,may_spawn};
    for party in [false,true] {for act in 1..=3 {for seed in 0..80 {for (layer,expected) in [
        (0,vec![Weak,Weak]),(3,vec![Weak,Weak,Weak]),
        (6,vec![Weak,Weak,Strong]),(9,vec![Strong,Weak,Strong,Weak])
    ] {
        let group=roster_in(NodeKind::Monster,seed,7,layer,act,party);
        let roles:Vec<_>=group.iter().map(role).collect();
        assert_eq!(roles,expected);
        if party {assert!(map_entities(&group).is_ok());}
        for i in 0..group.len() {
            let first_wave=roles.iter().all(|r|*r==Weak)||i<2;
            assert_eq!(may_spawn(party,true,&roles,i,&vec![Outcome::Waiting;i]),first_wave);
            assert!(may_spawn(party,true,&roles,i,&vec![Outcome::Victory;i]));
        }
    }}}}
}

#[test]
fn ordinary_strong_and_elite_room_models_never_overlap() {
    for party in [false,true] {for act in 1..=3 {
        let mut strong=std::collections::HashSet::new();
        let mut elites=std::collections::HashSet::new();
        for seed in 0..160 {for ordinal in 0..24 {
            strong.extend(roster_in(NodeKind::Monster,seed,ordinal,11,act,party).iter().filter(|e|e.kind==NodeKind::Elite).map(|e|e.model));
            elites.extend(roster_in(NodeKind::Elite,seed,ordinal,11,act,party).iter().filter(|e|elite_combatant(e)).map(|e|e.model));
        }}
        assert!(!strong.is_empty()&&!elites.is_empty());
        assert!(strong.is_disjoint(&elites),"act={act} party={party} overlap={:?}",strong.intersection(&elites).collect::<Vec<_>>());
    }}
}

#[test]
fn split_pools_remain_nonempty_without_dlc_and_keep_existing_party_slots() {
    for model in ORDINARY_STRONG_MODELS {
        assert!(POOLS.iter().any(|e|e.model==model&&e.kind==NodeKind::Elite&&!e.retired));
        assert!(!NOT_IN_ORDINARY_ROOMS.contains(&model));
    }
    for act in 1..=3 {for dlc in [false,true] {for party in [false,true] {
        let available:Vec<_>=POOLS.iter().filter(|e|e.act==act&&e.kind==NodeKind::Elite&&!e.retired&&(dlc||!e.dlc)&&(!party||!e.solo)).collect();
        let strong:Vec<_>=available.iter().filter(|e|ordinary_strong(e)).collect();
        let elites:Vec<_>=available.iter().filter(|e|!ordinary_strong(e)).collect();
        assert!(strong.len()>=3&&elites.len()>=3,"act={act} dlc={dlc} party={party}");
        for e in strong {assert!(map_entities(&[**e;2]).is_ok());}
        for enemy in boss_roster_with_dlc(NodeKind::Elite,17,0,act,party,dlc) {assert!(!ordinary_strong(&enemy));}
    }}}
}

#[test]
fn elite_room_composition_matches_progress_in_solo_and_party() {
    for party in [false,true] {for act in 1..=3 {for seed in 0..100 {for (layer,expected) in [(0,(0,1)),(3,(1,1)),(6,(1,1)),(9,(0,2))] {
        let group=roster_in(NodeKind::Elite,seed,seed as usize%24,layer,act,party);
        let strong=group.iter().filter(|e|ordinary_strong(e)).count();
        assert_eq!((strong,group.len()-strong),expected,"act={act} party={party} layer={layer} {group:?}");
        assert!(group.iter().all(|e|e.kind==NodeKind::Elite));
        assert_eq!(group.iter().filter(|e|elite_combatant(e)).count(),expected.1);
        assert_eq!(group,roster_in(NodeKind::Elite,seed,seed as usize%24,layer,act,party));
        if group.len()==2 {assert_ne!(group[0].npc,group[1].npc);}
        if party {assert_eq!(map_entities(&group).unwrap().len(),group.len());}
    }}}}
}

#[test]
fn elite_support_and_late_elites_obey_law_pacing() {
    use erdtree_tower::encounter::{Outcome,Pacing,may_spawn_paced};
    for party in [false,true] {for act in 1..=3 {for layer in [3,9] {
        let group=roster_in(NodeKind::Elite,17,3,layer,act,party);
        let roles:Vec<_>=group.iter().map(role).collect();
        for pacing in [Pacing::Apart,Pacing::HalfHealth,Pacing::Together] {
            for (outcome,health,expected) in [
                (Outcome::Waiting,None,pacing==Pacing::Together),
                (Outcome::Waiting,Some((100,100)),pacing==Pacing::Together),
                (Outcome::Waiting,Some((51,100)),pacing==Pacing::Together),
                (Outcome::Waiting,Some((50,100)),pacing!=Pacing::Apart),
                (Outcome::Victory,None,true),
            ] {
                let earlier:Vec<_>=group[..1].iter().filter(|e|paced_combatant(e)).map(|_|(outcome,health)).collect();
                let held=paced_combatant(&group[1])&&pacing.waits(&earlier);
                assert_eq!(may_spawn_paced(party,false,held,&roles,1,&[outcome]),expected,
                    "party={party} act={act} layer={layer} pacing={pacing:?} health={health:?}");
            }
        }
    }}}
}
/// Boss 第 11 列：party 为追加的多人 Boss；solo 仅单人；trial 仅调试；pool 为拓展包追加 Boss。
static BOSSES:LazyLock<Vec<(usize,Enemy)>>=LazyLock::new(||boss_pool_text().lines().filter(|l|!l.trim().is_empty()).map(|line| {
    let p:Vec<_>=line.split('|').collect();let index=p[2].parse::<u32>().unwrap();
    let flag=p.get(10).copied().unwrap_or("");
    assert!(matches!(flag,""|"solo"|"trial"|"party"|"pool"),"Invalid boss pool flag");
    let extended=flag=="pool";
    let model=p[3].parse().unwrap();
    (p[1].parse().unwrap(),Enemy{name:p[7],model,npc:950000000+(index as i32+i32::from(extended))*2,think:p[5].parse().unwrap(),act:p[0].parse().unwrap(),kind:NodeKind::Boss,
        retired:model==CRYSTALIAN_MODEL||flag=="trial"||matches!(index,117|161|163),dlc:p[8].ends_with("_dlc"),solo:matches!(flag,"solo"|"trial"),appended:!flag.is_empty(),extended,bar:if p[9]=="1" {index+1}else{0}})
}).collect());
static MAP_ENTITIES:LazyLock<Vec<(Enemy,Vec<u32>)>>=LazyLock::new(||{
    let mut variants=std::collections::BTreeMap::new();
    for &spec in POOLS.iter().filter(|e|!e.dlc&&!e.appended) {variants.insert((spec.act,spec.npc),(spec,4));}
    for &(_,spec) in BOSSES.iter().filter(|(_,e)|!e.appended) {
        variants.insert((spec.act,spec.npc),(spec,1));
        let elite=Enemy{npc:spec.npc+1,kind:NodeKind::Elite,bar:0,..spec};
        variants.insert((elite.act,elite.npc),(elite,1));
    }
    let mut offsets=[0u32;4];
    let mut entries:Vec<(Enemy,Vec<u32>)>=variants.into_values().map(|(spec,copies)|{
        let offset=&mut offsets[usize::from(spec.act)];
        let ids=(0..copies).map(|_|{let id=48000000+u32::from(spec.act)*10000+*offset;*offset+=1;id}).collect();
        (spec,ids)
    }).collect();
    for line in include_str!("../../scene-assets/party-dlc-slots.tsv").lines().chain(include_str!("../../scene-assets/party-extra-slots.tsv").lines()).chain(party_pool_slots_text().lines()).filter(|l|!l.trim().is_empty()) {
        let p:Vec<u32>=line.split('|').map(|v|v.parse().unwrap()).collect();
        let spec=if let Some(found)=POOLS.iter().find(|e|e.act as u32==p[0]&&e.npc as u32==p[1]).copied().or_else(||POOLS.iter().find(|e|e.npc as u32==p[1]).map(|e|Enemy{act:p[0] as u8,..*e})) {
            found
        } else if let Some(&(_,source))=BOSSES.iter().find(|(_,e)|e.npc as u32==p[1]||e.npc as u32+1==p[1]) {
            let elite=p[1]==source.npc as u32+1;
            Enemy{act:p[0] as u8,npc:p[1] as i32,kind:if elite{NodeKind::Elite}else{NodeKind::Boss},bar:if elite{0}else{source.bar},..source}
        } else {
            // 若旧版拓展包 scene-assets 里的 boss-pool/enemy-pools 尚未同步新槽位，记录日志并跳过而非崩溃
            crate::log(format!("MAP_ENTITIES skipped unknown party slot: {line}"));
            continue;
        };
        if (spec.model as u32,spec.think)!=(p[2],p[3]) {
            crate::log(format!("MAP_ENTITIES skipped mismatched party slot: {line} (expected {}|{})",spec.model,spec.think));
            continue;
        }
        if let Some((_,ids))=entries.iter_mut().find(|(e,_)|e.act==spec.act&&e.npc==spec.npc) {
            if ids.len()==p[4] as usize {ids.push(p[5]);}
        } else if p[4]==0 {
            entries.push((spec,vec![p[5]]));
        }
    }
    entries
});
pub fn map_entities(group:&[Enemy])->Result<Vec<u32>,String> {
    let mut used=std::collections::HashMap::new();
    group.iter().map(|spec|{
        let source_act=map_source_act(spec);
        let slot=used.entry((source_act,spec.npc)).or_insert(0usize);
        if let Some(id)=extra_party_entity(spec,*slot) {
            *slot+=1;
            return Ok(id);
        }
        let (_,ids)=MAP_ENTITIES.iter().find(|(candidate,_)|
            (candidate.act,candidate.npc,candidate.model,candidate.think)==(source_act,spec.npc,spec.model,spec.think))
            .ok_or_else(||format!("缺少战斗实体配置：{}",spec.name))?;
        // 无尽模式里同一个事件房的几波守卫可能分别来自不同幕的怪池：槽位按「来源幕 + 怪物」分开计数
        let id=*ids.get(*slot).ok_or_else(||format!("战斗实体数量超限：{}",spec.name))?;
        *slot+=1;Ok(id)
    }).collect()
}
/// 额外多人实体槽位（48040599..=48040617）：全部 11 位夜王 + 巨型污秽尸体 + 女武神二阶段 + 初始之王一阶段。
fn extra_party_entity(spec:&Enemy,slot:usize)->Option<u32> {
    if spec.npc==988008500&&slot==0{return Some(48040720);}
    if let Some(x)=roster_extra(spec){return (slot==0&&x.slot!=0).then_some(48040000+x.slot);}
    match (spec.model,spec.npc,slot) {
        (4901,49010010,0)=>Some(if spec.act==3 {48040615} else {48040599}),
        (7511,75110010,0)=>Some(if spec.act==3 {48040616} else {48040600}),
        (7521,75210000,0)=>Some(if spec.act==3 {48040617} else {48040601}),
        (7660,76600000,0..=2)=>Some(48040602+slot as u32),
        (7500,75000084,0)=>Some(48040605),
        (7520,75200020,0)=>Some(48040606),
        (7530,75300010,0)=>Some(48040607),
        (7620,76200000,0)=>Some(48040608),
        (2120,21202056,0)=>Some(48040609),
        (4720,47200070,0)=>Some(48040610),
        (7580,75802010,0)=>Some(48040611),
        (7561,75610000,0)=>Some(48040612),
        (7600,76000010,0)=>Some(48040613),
        (7610,76100010,0)=>Some(48040614),
        _=>None,
    }
}
/// 扩展联机实体：48040000 + e（e < 700）。旗标放在已有旗标组 45018/45019/45027/45028/45029：
/// e < 500：请求 45018000+e、就绪 45018500+e；站位 4 位，e < 250 在 45028000+e×4，250–449 在 45019000+(e-250)×4，450–499 在 45029000+(e-450)×4。
/// 500–599：请求 45027000+(e-500)、就绪 45027100+(e-500)、站位 45027200+(e-500)×4。
/// 600–699：请求 45029200+(e-600)、就绪 45029300+(e-600)、站位 45029400+(e-600)×4。
/// 与 scene-builder/PartyEnemyEvents 和 extensions/partysync 一致
pub const EXTENDED_FIRST:u32=48040000;
pub const EXTENDED_SLOTS:u32=779;
pub fn extended_slot(entity:u32)->Option<u32> {entity.checked_sub(EXTENDED_FIRST).filter(|e|*e<EXTENDED_SLOTS)}
fn extended_position(e:u32)->u32 {match e {0..250=>45028000+e*4,250..450=>45019000+(e-250)*4,450..500=>45029000+(e-450)*4,500..600=>45027200+(e-500)*4,600..700=>45029400+(e-600)*4,700..750=>45027700+(e-700)*4,750..758=>45027916+(e-750)*4,_=>45029892+(e-758)*4}}
pub fn map_controls(entity:u32)->Option<(u32,u32)> {
    if let Some(e)=extended_slot(entity) {
        return Some(if e<500 {(45018000+e,45018500+e)}else if e<600 {(45027000+e-500,45027100+e-500)}else if e<700 {(45029200+e-600,45029300+e-600)}else if e<750 {(45027600+e-700,45027650+e-700)}else if e<758 {(45027900+e-750,45027908+e-750)}else{(45029850+e-758,45029871+e-758)});
    }
    let relative=entity.checked_sub(48000000)?;
    let act=relative/10000;let slot=relative%10000;
    if !(1..=3).contains(&act)||slot>=300{return None;}
    let offset=(act-1)*300+slot;
    Some((45008000+offset,45009000+offset))
}
pub const MAP_COMBAT_FLAG:u32=45007998;
fn map_position_flags(entity:u32,slot:usize)->Option<[(u32,bool);4]> {
    map_controls(entity)?;if slot>=12{return None;}
    if let Some(e)=extended_slot(entity) {let base=extended_position(e);return Some(std::array::from_fn(|bit|(base+bit as u32,slot&(1<<bit)!=0)));}
    let base=45004000+((entity-48000000)/10000-1)*10000+(entity%10000)*4;
    Some(std::array::from_fn(|bit|(base+bit as u32,slot&(1<<bit)!=0)))
}
pub fn position_map_entity(entity:u32,slot:usize)->Result<(),String> {
    use fromsoftware_shared::FromStatic;
    let bits=map_position_flags(entity,slot).ok_or("战斗站位编号无效")?;
    let flags=&mut unsafe {eldenring::cs::CSEventFlagMan::instance_mut()}.map_err(|_|"事件系统未就绪")?.virtual_memory_flag;
    if bits.iter().any(|(flag,_)|flags.flag_block_descriptors.find(&(flag/1000)).is_none()){return Err("战斗站位旗标组缺失".into());}
    for (flag,value) in bits {if flags.get_flag(flag)==value {continue;} flags.set_flag(flag,value);if flags.get_flag(flag)!=value{return Err("战斗站位写入失败".into());}}
    Ok(())
}
pub fn request_map_entity(entity:u32,enabled:bool)->Result<bool,String> {
    use fromsoftware_shared::FromStatic;
    let (request,ready)=map_controls(entity).ok_or("战斗实体编号无效")?;
    let flags=&mut unsafe {eldenring::cs::CSEventFlagMan::instance_mut()}.map_err(|_|"事件系统未就绪")?.virtual_memory_flag;
    for flag in [request,ready] {
        if flags.flag_block_descriptors.find(&(flag/1000)).is_none(){return Err(format!("战斗旗标组缺失：{flag}"));}
    }
    if flags.get_flag(request)!=enabled {
        flags.set_flag(request,enabled);
        if flags.get_flag(request)!=enabled{return Err(format!("战斗激活请求写入失败：{entity}"));}
    }
    Ok(flags.get_flag(ready))
}
const LEGACY_GARGOYLE_PREVIEW:&str="英雄石像鬼";
/// 测试用：扩充怪池之前的预览名（扩充的名字都追加在末尾）
#[cfg(test)]
fn legacy_previews()->&'static [&'static str] {
    let extended=PREVIEW_NAMES.iter().filter(|n|POOLS.iter().any(|e|e.extended&&e.name==**n)).count();
    &PREVIEW_NAMES[..PREVIEW_NAMES.len()-extended]
}
#[test]
fn extended_pool_has_party_slots_new_flags_and_stays_out_of_guard_waves() {
    let extended:Vec<_>=POOLS.iter().filter(|e|e.extended).copied().collect();
    assert_eq!(extended.len(),145);
    // 扩充的名字整组在预览名与血条名末尾，旧编号不变；超出 312 的预览名落在 9516000 段
    let tail=&PREVIEW_NAMES[PREVIEW_NAMES.len()-extended.len()..];
    assert_eq!(tail,&extended.iter().map(|e|e.name).collect::<Vec<_>>()[..]);
    assert!(PREVIEW_NAMES.len()-PREVIEW_FIRST_LIMIT<=187);
    assert_eq!(preview_text(PREVIEW_FIRST_LIMIT-1,15),9510000+311*16+15);
    assert_eq!(preview_text(PREVIEW_FIRST_LIMIT,1),PREVIEW_OVERFLOW_FIRST+1);
    assert!(POOL_NAMES.len()<=erdtree_tower::boss_affixes::POOL_NAME_LIMIT as usize);
    let mut flags=std::collections::HashSet::new();
    for (spec,ids) in MAP_ENTITIES.iter() {for &id in ids {
        let (request,ready)=map_controls(id).unwrap();
        assert!(flags.insert(request)&&flags.insert(ready),"control flag reused: {id}");
        for (flag,_) in map_position_flags(id,11).unwrap() {assert!(flags.insert(flag),"position flag reused: {id}");}
        assert_eq!(spec.extended,extended_slot(id).is_some(),"{} {id}",spec.name);
    }}
    for (spec,ids) in MAP_ENTITIES.iter().filter(|(e,_)|e.extended) {
        assert_eq!(ids.len(),if spec.kind==NodeKind::Monster {4}else{3},"{}",spec.name);
        for &id in ids {
            let (request,ready)=map_controls(id).unwrap();
            assert!([request,ready].iter().all(|f|(45018000..45019000).contains(f)||(45027000..45027200).contains(f)));
            assert!(map_position_flags(id,0).unwrap().iter().all(|(f,_)|(45028000..45029000).contains(f)||(45019000..45019800).contains(f)||(45029000..45029200).contains(f)||(45027200..45027600).contains(f)));
            assert!(super::map_guards::entity(id).is_err(),"extended enemies have no guard twin");
        }
    }
    assert!(extended.iter().all(|e|map_entities(&vec![*e;if e.kind==NodeKind::Monster {4}else{3}]).is_ok()));
    // 单人与联机都能抽到现役扩充敌人；退役实体只保留槽位。
    for party in [false,true] {
        let seen:std::collections::HashSet<_>=(1..=3).flat_map(|act|(0..2000u64).flat_map(move|seed|[NodeKind::Monster,NodeKind::Elite].into_iter().flat_map(move|kind|roster_in(kind,seed,seed as usize%24,seed as usize%12,act,party)))).filter(|e|e.extended).map(|e|e.npc).collect();
        assert!(!seen.contains(&949600050),"giant skeleton rolled in party={party}");
        assert!(extended.iter().filter(|e|e.model==4191).all(|e|!seen.contains(&e.npc)),"scarab rolled in party={party}");
        let reachable:std::collections::HashSet<_>=extended.iter().filter(|e|!e.retired).map(|e|e.npc).collect();
        assert_eq!(reachable,seen,"party={party}");
    }
    for party in [false,true] {for act in 1..=3 {for layer in 0..12 {for seed in 0..200 {
        assert!(event_roster_in(seed,7,layer,act,false,party).iter().all(|e|!e.extended));
        assert!(survival_roster_in(seed,3,layer,act,party).iter().all(|e|!e.extended));
    }}}}
}
const SECOND_ACT_ELITES:[i32;5]=[950000056,950000060,950000064,950000074,950000102];
// 法魂单包和组合包的 NPC 序号不同。保留原表的幕与槽位，只重排常规 Boss。
fn convergence_boss_act(e:&Enemy)->Option<u8> {
    if !e.extended || e.kind!=NodeKind::Boss || !boss_npc(e.npc) || e.think!=e.model as u32*10000 {return None;}
    match e.model {
        3155|3920=>Some(1),      // 里斯、艾纳尔
        2501|4051|3911=>Some(2), // 斯卡德、达克、恶兵长官
        3401=>Some(3),           // 西古尔
        _=>None,
    }
}
pub(super) fn convergence_boss_moves()->impl Iterator<Item=(u32,u8,u8)> {
    BOSSES.iter().filter_map(|(_,e)|{
        let act=convergence_boss_act(e)?;
        (act!=e.act).then_some((e.npc as u32,e.act,act))
    })
}
fn map_source_act(enemy:&Enemy)->u8 {
    if convergence_boss_act(enemy).is_some() && let Some((_,source))=BOSSES.iter().find(|(_,e)|e.npc==enemy.npc) {
        return source.act;
    }
    // 跨幕抽取仍使用原地图实体编号。
    match enemy.npc {
        942200000|950400000|959600000|950000334|950000335=>return 1,
        950810000|950000196|950000198|950000210|950000332=>return 2,
        _=>{}
    }
    if enemy.kind==NodeKind::Elite&&(enemy.act==2&&SECOND_ACT_ELITES.contains(&(enemy.npc-1))||enemy.act==3&&enemy.npc==950000109) {1}else{enemy.act}
}
fn encounter_act(e:&Enemy)->u8 {
    if let Some(act)=convergence_boss_act(e) {return act;}
    match boss_index(e) {93|94=>1,28|30|32|37|51|111|114|167=>2,54|98|144|166|171=>3,_=>e.act}
}
fn elite_only(e:&Enemy)->bool {
    static INDICES:LazyLock<std::collections::HashSet<i32>>=LazyLock::new(||include_str!("../../scene-assets/elite-only-bosses.txt").lines().map(|s|s.parse().expect("Invalid elite index")).collect());
    let idx=boss_index(e);
    matches!(idx,51|103)||INDICES.contains(&idx)
}
/// 「永夜降临」第 4 幕夜王遭遇分组（共 9 组；黑夜之智·格诺斯塔 + 坚盾·弗堤士 + 超越之光·亚尼姆斯三人同场，其余 8 位夜王单人登场）
pub const NIGHTLORD_GROUPS:&[&[i32]]=&[
    &[7580],
    &[4901],
    &[7500],
    &[7511],
    &[7520,7530,7521],
    &[7561],
    &[7600],
    &[7610],
    &[7620],
];
/// 多结局专属 Boss（不再出现在常规 1~3 幕随机 Boss 池中）：米塔恩（5220）+ 全部 11 位夜王模型
pub const ENDING_EXCLUSIVE_MODELS:[i32;12]=[5220,7580,4901,7500,7511,7520,7521,7530,7561,7600,7610,7620];

fn boss_eligible(kind:NodeKind,e:&Enemy)->bool {
    !e.retired && match kind {
        NodeKind::Elite=>elite_only(e),
        // 156（约定之王拉塔恩）与全部 11 位夜王移至隐藏结局第 4 幕终局，不再混入常规 1~3 幕 Boss 池
        NodeKind::Boss=>!ENDING_EXCLUSIVE_MODELS.contains(&e.model)&&(e.extended||matches!(boss_index(e),16|34|39|47|55|56|94|96|98|100|111|114|140|141|143..=155|157..=158|160|164..=168|171)),
        _=>false
    }
}
/// 试验中的 Boss 不会被抽到；仅单人的 Boss 联机时抽不到
fn boss_roster(kind:NodeKind,seed:u64,ordinal:usize,act:u8,party:bool)->Vec<Enemy> {
    boss_roster_with_dlc(kind,seed,ordinal,act,party,erdtree_tower::dlc::enemies_allowed())
}
fn boss_roster_with_dlc(kind:NodeKind,seed:u64,ordinal:usize,act:u8,party:bool,dlc:bool)->Vec<Enemy> {
    let mut options=boss_options(kind,act,party,dlc);
    options.sort_by_key(|o|mix(seed ^ (o.iter().fold(0u64,|k,&id|k.wrapping_mul(0x100000001b3)^id as u64)).wrapping_mul(0x9e3779b97f4a7c15)));
    boss_group(kind,act,&options[ordinal%options.len()])
}
fn boss_options(kind:NodeKind,act:u8,party:bool,dlc:bool)->Vec<Vec<usize>> {
    let mut encounters=Vec::new();
    for (id,_) in BOSSES.iter().filter(|(id,e)|!e.retired&&!(party&&(e.solo||e.extended&&!extended_flags_ready()||PARTY_UNSYNCED.contains(&e.name)))&&encounter_act(e)==act&&boss_eligible(kind,e)
        &&(dlc||!BOSSES.iter().any(|(group,part)|group==id&&part.dlc))) {if !encounters.contains(id){encounters.push(*id);}}
    // 第三幕「双王共命」：每个双王组合是第三幕 Boss 战的一个选项，与每个单只 Boss 机会相同；组合里的 Boss 不再单独出现（机制见 dual_bosses.rs）
    let mut options:Vec<Vec<usize>>=Vec::new();
    let pairs:Vec<[usize;2]>=if party&&dual(kind,act) {DUAL_PAIRS.iter().filter_map(|pair|{
        let ids=pair.map(|name|encounters.iter().copied().find(|id|BOSSES.iter().any(|(g,e)|g==id&&e.name==name)));
        Some([ids[0]?,ids[1]?])
    }).collect()}else{Vec::new()};
    for &id in &encounters {if !pairs.iter().any(|p|p.contains(&id)) {options.push(vec![id]);}}
    for pair in &pairs {options.push(pair.to_vec());}
    #[cfg(not(test))]
    if kind==NodeKind::Boss&&!party {
        for idx in crate::tarnished_foes::boss_indices_for(act,erdtree_tower::dlc::enemies_allowed()) {
            options.push(vec![TARNISHED_OPTION_BASE+idx]);
        }
    }
    if kind==NodeKind::Boss&&(!party||extended_flags_ready()) {
        options.extend(ROSTER.iter().enumerate().filter(|(_,x)|!x.spec.retired&&x.tier=="boss"&&x.spec.act==act&&(dlc||!x.spec.dlc)).map(|(i,_)|vec![ROSTER_OPTION+i]));
    }
    options
}
const ERTE_OPTION_BASE:usize=100_000;
const TARNISHED_OPTION_BASE:usize=150_000;
const ERTE_EXTRA_ELITE_MODELS:[i32;1]=[7660];
fn erte_extra_ready()->bool {
    #[cfg(test)] {false}
    #[cfg(not(test))] {
        use std::sync::atomic::{AtomicU8,Ordering};
        use fromsoftware_shared::FromStatic;
        static STATE:AtomicU8=AtomicU8::new(0);
        match STATE.load(Ordering::Relaxed) {1=>return true,2=>return false,_=>{}}
        let Ok(params)=(unsafe {eldenring::cs::SoloParamRepository::instance()}) else{return false;};
        let ready=[49010010u32,75000084,76600000].iter().all(|&id|params.get::<eldenring::cs::NpcParam>(id).is_some());
        STATE.store(if ready {1}else{2},Ordering::Relaxed);
        if ready {crate::log("ERTE extra enemies active in solo pools (7 bosses + 1 elite)");}
        ready
    }
}
fn boss_group(kind:NodeKind,act:u8,chosen:&[usize])->Vec<Enemy> {
    if chosen.len()==1&&chosen[0]>=ROSTER_OPTION {return vec![ROSTER[chosen[0]-ROSTER_OPTION].spec];}
    if chosen.len()==1&&chosen[0]>=ERTE_OPTION_BASE {
        if chosen[0]>=TARNISHED_OPTION_BASE {
            return vec![crate::tarnished_foes::enemy_at(chosen[0]-TARNISHED_OPTION_BASE,act,kind)];
        }
        let mut e=ERTE[chosen[0]-ERTE_OPTION_BASE];
        e.act=act;e.kind=kind;e.bar=u32::from(kind==NodeKind::Boss);e.solo=false;e.extended=true;
        return vec![e];
    }
    if chosen==[136] {return godskin_duo();}
    let group:Vec<Enemy>=chosen.iter().flat_map(|chosen|BOSSES.iter().filter(move |(id,e)|id==chosen&&boss_eligible(kind,e))).map(|(_,e)|*e).collect();
    group.into_iter().map(|mut enemy|{
        enemy.act=act;enemy.kind=kind;if kind==NodeKind::Elite {enemy.npc+=1;enemy.bar=0;}enemy
    }).collect()
}
/// 图鉴跨单人和联机统计。旧旅程用首个敌人的名字记录战绩，界面显示整组名称。
pub fn codex_bosses(dlc:bool)->Vec<(u8,&'static str,String)> {
    let mut seen=std::collections::HashSet::new();
    let mut entries=Vec::new();
    for act in 1..=3 {
        for party in [false,true] {
            for ids in boss_options(NodeKind::Boss,act,party,dlc) {
                let group=boss_group(NodeKind::Boss,act,&ids);
                if let Some(first)=group.first() && seen.insert(first.name) {
                    entries.push((act,first.name,debug_group_name(&group)));
                }
            }
        }
    }
    // 终幕隐藏结局专属 Boss（act = 4 标记为终幕）
    if dlc {
        let group=ending_boss_roster(erdtree_tower::ending::Ending::PromisedConsort,false);
        if let Some(first)=group.first() && seen.insert(first.name) {
            entries.push((4,first.name,debug_group_name(&group)));
        }
    }
    for group in nightlord_candidates(false) {
        if let Some(first)=group.first() && seen.insert(first.name) {
            entries.push((4,first.name,debug_group_name(&group)));
        }
    }
    entries
}
/// Windows party-boss-model-sync 已验证模型与 AI；当前无待同步的联机 Boss。
const PARTY_UNSYNCED:[&str;0]=[];
/// 第三幕双王共命的组合（Boss 名）。原来唯一的一组卡利亚双骑（“圣树骑士”罗蕾塔 + “双月骑士”蕾拉娜）随罗蕾塔移出第三幕一起停用，蕾拉娜改为单独出场；机制（dual_bosses.rs）保留
pub const DUAL_PAIRS:[[&str;2];0]=[];
/// 这一幕的 Boss 战可能是双王
pub fn dual(kind:NodeKind,act:u8)->bool {kind==NodeKind::Boss&&act==3}
#[cfg(test)]
fn encounter_allowed(kind:NodeKind,id:usize)->bool {
    BOSSES.iter().any(|(group,e)|*group==id&&boss_eligible(kind,e))
}
/// 调试菜单：所有还会抽到的怪物池敌人
pub fn debug_pool()->&'static [Enemy] {
    static LIST:LazyLock<Vec<Enemy>>=LazyLock::new(|| {
        let mut entries:Vec<_>=field_pool().chain(ROSTER.iter().filter(|x|!x.spec.retired&&x.tier=="variant").map(|x|x.spec)).collect();
        for (_,e) in BOSSES.iter().filter(|(_,e)|!e.retired) {
            let pest=e.npc==950000202;
            if elite_only(e)||pest {
                entries.push(Enemy{act:if pest{2}else{encounter_act(e)},kind:NodeKind::Elite,npc:e.npc+1,bar:0,..*e});
            }
        }
        entries.sort_by_key(|e|(e.act,debug_tier(e),e.name,e.npc));
        entries
    });
    &LIST
}
pub fn debug_tier(e:&Enemy)->usize {
    match e.kind {
        NodeKind::Monster=>1,
        NodeKind::Elite if ordinary_strong(e)=>2,
        NodeKind::Elite=>3,
        _=>4,
    }
}
/// 该 Boss 表条目是否已降级为精英（不再属于「首领」分类）
pub fn is_elite_only_boss(e:&Enemy)->bool {
    boss_npc(e.npc)&&(elite_only(e)||e.npc==950000202)
}
/// 是否为拓展包 / 夜君 / 额外导入敌人
pub fn is_expansion_enemy(e:&Enemy)->bool {
    e.extended
        ||ERTE.iter().any(|x|x.npc==e.npc&&x.model==e.model)
        ||ROSTER.iter().any(|x|x.spec.npc==e.npc&&x.spec.model==e.model)
}
/// 当前运行包的 regulation.bin 是否包含该敌人的 NpcParam 与 NpcThinkParam
pub fn enemy_params_present(e:&Enemy)->bool {
    #[cfg(test)] { let _ = e; true }
    #[cfg(not(test))] {
        use fromsoftware_shared::FromStatic;
        let Ok(params)=(unsafe {eldenring::cs::SoloParamRepository::instance()}) else{return true;};
        params.get::<eldenring::cs::NpcParam>(e.npc as u32).is_some()
            &&params.get::<eldenring::cs::NpcThinkParam>(e.think as u32).is_some()
    }
}
/// 训练场补齐用的额外对手：夜君 / ERTE（含三人组）、拓展包 ROSTER、褪色者精英与首领；运行时按当前包参数表自动过滤
pub fn training_extra_encounters()->Vec<Vec<Enemy>> {
    let mut out:Vec<Vec<Enemy>>=Vec::new();
    // 1. 永夜降临夜王（含格诺斯塔+弗堤士+亚尼姆斯三人组）及全部 ERTE 敌人
    for group in nightlord_candidates(false) {
        if group.iter().all(enemy_params_present) && !out.contains(&group) {
            out.push(group);
        }
    }
    for &e in ERTE.iter() {
        let group=vec![e];
        if enemy_params_present(&e) && !out.contains(&group) {
            out.push(group);
        }
    }
    // 2. 拓展包额外怪物与首领（ROSTER）
    for x in ROSTER.iter().filter(|x|!x.spec.retired) {
        let group=vec![x.spec];
        if enemy_params_present(&x.spec) && !out.contains(&group) {
            out.push(group);
        }
    }
    // 3. 褪色者精英与首领
    for (i,t) in crate::tarnished_foes::TARNISHED.iter().enumerate() {
        let e=crate::tarnished_foes::enemy_at(i,t.act,t.kind);
        let group=vec![e];
        if enemy_params_present(&e) && !out.contains(&group) {
            out.push(group);
        }
    }
    out
}
#[test]
fn debug_monsters_cover_field_enemies_and_promoted_elites() {
    let list=debug_pool();
    for e in field_pool() {assert!(list.contains(&e));}
    assert!(list.iter().any(|e|e.npc==950000075&&e.act==2&&debug_tier(e)==3));
    assert!(list.iter().any(|e|e.npc==950000187&&e.act==1&&debug_tier(e)==3));
    assert!(list.iter().any(|e|e.npc==950000203&&e.act==2&&debug_tier(e)==2));
    assert!(!list.iter().any(|e|e.npc==950000205));
    let counts=[1,2,3,4].map(|tier|list.iter().filter(|e|debug_tier(e)==tier).count());
    println!("Debug monster counts by tier: {counts:?}");
}
/// 调试菜单：每组 Boss 战（同一组的所有部件）
fn godskin_duo()->Vec<Enemy> {
    [105,99].into_iter().map(|i|Enemy{act:3,..BOSSES[i].1}).collect()
}
pub fn debug_encounters()->Vec<Vec<Enemy>> {
    let mut groups:Vec<(usize,Vec<Enemy>)>=Vec::new();
    for &(id,mut spec) in BOSSES.iter() {
        if let Some(act)=convergence_boss_act(&spec) {spec.act=act;}
        match groups.iter_mut().find(|(g,_)|*g==id) {Some((_,parts))=>parts.push(spec),None=>groups.push((id,vec![spec]))}
    }
    let mut result:Vec<Vec<Enemy>>=groups.into_iter().map(|(id,parts)|if id==136 {godskin_duo()}else{parts}).collect();
    for pair in DUAL_PAIRS {
        let parts:Option<Vec<_>>=pair.into_iter().map(|name|BOSSES.iter().find(|(_,e)|e.name==name&&encounter_act(e)==3).map(|(_,e)|{let mut spec=*e;spec.act=3;spec.kind=NodeKind::Boss;spec})).collect();
        if let Some(parts)=parts {if !result.contains(&parts){result.push(parts);}}
    }
    result.extend(roster_tests());
    result
}
pub fn party_only_group(group:&[Enemy])->bool {
    group.len()==2&&DUAL_PAIRS.iter().any(|pair|pair.iter().all(|name|group.iter().any(|e|e.name==*name)))
}
pub fn debug_group_name(group:&[Enemy])->String {
    if group.len()==2&&group[0].npc==950000210&&group[1].npc==950000198{return "神皮双人组".into();}
    let mut names=Vec::new();for e in group {if !names.contains(&e.name){names.push(e.name);}}
    format!("{}{}",if party_only_group(group){"卡利亚双骑·双Boss·双王共命·联机独享｜"}else{""},names.join("＋"))
}
/// 隐藏结局第 4 幕终局 Boss 阵容：
/// - 约定之世 → 约定之王拉塔恩（c5220，单人/联机均可用）
/// - 永夜降临 → 黑夜王·布德奇冥（c7580，基础包已内置；联机若当前包未配置 7580 联机槽则回退至带联机槽的黑夜野兽·格拉狄乌斯 c7500）
pub fn ending_boss_roster(ending:erdtree_tower::ending::Ending,party:bool)->Vec<Enemy> {
    match ending {
        erdtree_tower::ending::Ending::PromisedConsort => {
            if let Some((_,e))=BOSSES.iter().find(|(_,e)|e.model==5220) {
                return vec![Enemy{act:3,kind:NodeKind::Boss,..*e}];
            }
            boss_roster(NodeKind::Boss,5220,0,3,party)
        }
        erdtree_tower::ending::Ending::Nightlord => {
            if let Some(e)=resolve_nightlord_model(7580,party) {
                return vec![e];
            }
            boss_roster(NodeKind::Boss,7580,0,3,party)
        }
        erdtree_tower::ending::Ending::GoldenOrder => boss_roster(NodeKind::Boss,1,0,3,party),
    }
}

fn resolve_nightlord_model(model:i32,party:bool)->Option<Enemy> {
    // 统一从 ERTE 内置夜王表取标准 NPC/Think 并走 Act 3 联机预置槽（48040605..=48040617），基础包与全部拓展包一致
    if let Some(&e)=ERTE.iter().find(|e|e.model==model) {
        let spec=Enemy{act:3,kind:NodeKind::Boss,bar:1,solo:false,extended:true,..e};
        if !party||extra_party_entity(&spec,0).is_some() {
            return Some(spec);
        }
    }
    if let Some((_,e))=BOSSES.iter().find(|(_,e)|e.model==model&&!e.retired) {
        return Some(Enemy{act:3,kind:NodeKind::Boss,..*e});
    }
    None
}

/// 「永夜降临」第 4 幕全夜王候选池（9 组同级夜王，其中格诺斯塔+弗堤士+亚尼姆斯三人同场；联机自动过滤到全员具备联机槽的组合）
pub fn nightlord_candidates(party:bool)->Vec<Vec<Enemy>> {
    let mut out=Vec::new();
    for &models in NIGHTLORD_GROUPS {
        let group:Vec<Enemy>=models.iter().filter_map(|&m|resolve_nightlord_model(m,party)).collect();
        if group.len()==models.len() {
            out.push(group);
        }
    }
    out
}

/// 按本局种子从全部 9 组夜王中抽取 1 组作为终局 Boss；单人时优先从图鉴尚未击败过的夜王中抽取，全部击败后回到全池轮抽；联机按种子确定性抽取以防不同步
pub fn nightlord_boss_roster_with_defeated(seed:u64,party:bool,defeated:&std::collections::HashSet<String>)->Vec<Enemy> {
    let candidates=nightlord_candidates(party);
    if candidates.is_empty() {
        return ending_boss_roster(erdtree_tower::ending::Ending::Nightlord,party);
    }
    let pool:Vec<Vec<Enemy>>=if !party&&!defeated.is_empty() {
        let undefeated:Vec<Vec<Enemy>>=candidates.iter().filter(|g|!g.iter().any(|e|defeated.contains(e.name))).cloned().collect();
        if undefeated.is_empty() {candidates} else {undefeated}
    } else {
        candidates
    };
    let idx=(mix(seed^0x4E49_4748_5456_414E) as usize)%pool.len();
    pool[idx].clone()
}

pub fn nightlord_boss_roster(seed:u64,party:bool)->Vec<Enemy> {
    #[cfg(test)]
    {
        return nightlord_boss_roster_with_defeated(seed,party,&std::collections::HashSet::new());
    }
    #[cfg(not(test))]
    {
        if party {
            return nightlord_boss_roster_with_defeated(seed,true,&std::collections::HashSet::new());
        }
        static CACHE:std::sync::Mutex<Option<(u64,i32)>>=std::sync::Mutex::new(None);
        if let Ok(guard)=CACHE.lock() && let Some((cached_seed,lead_model))=*guard && cached_seed==seed {
            if let Some(found)=nightlord_candidates(false).into_iter().find(|g|g.first().is_some_and(|e|e.model==lead_model)) {
                return found;
            }
        }
        let records=crate::run_log::records();
        let codex=erdtree_tower::journal::codex(&records);
        let defeated:std::collections::HashSet<String>=codex.bosses.into_iter().filter(|(_,_,won)|*won>0).map(|(name,..)|name).collect();
        let picked=nightlord_boss_roster_with_defeated(seed,false,&defeated);
        if let Some(first)=picked.first() && let Ok(mut guard)=CACHE.lock() {
            *guard=Some((seed,first.model));
        }
        picked
    }
}

/// 10 枚真实结局信物 1 对 1 对应的终局 Boss 阵容（单人/联机均可用）
pub fn ending_relic_roster(relic:erdtree_tower::ending::EndingRelic,party:bool)->Vec<Enemy> {
    if relic==erdtree_tower::ending::EndingRelic::GateSeal {
        return ending_boss_roster(erdtree_tower::ending::Ending::PromisedConsort,party);
    }
    if let Some(lead)=relic.nightlord_lead_model() {
        if let Some(group)=nightlord_candidates(party).into_iter().find(|g|g.first().is_some_and(|e|e.model==lead)) {
            return group;
        }
        if let Some(e)=resolve_nightlord_model(lead,party) {
            return vec![e];
        }
    }
    ending_boss_roster(erdtree_tower::ending::Ending::Nightlord,party)
}

pub fn node_roster(run:&erdtree_tower::Run,id:usize)->Vec<Enemy> {
    let node=&run.nodes[id];
    #[cfg(feature="live-test")]
    if !party() && ((run.in_finale() && node.kind==NodeKind::Boss)
        || (run.act==2 && node.kind==NodeKind::Monster && super::live_test::fx_model()==Some(3709)))
        && let Some(model)=super::live_test::fx_model()
        {
        if matches!(model,2500|4911) {
            let npc=if model==4911 {950000228}else{950000074};
            return vec![BOSSES.iter().find(|(_,e)|e.model==model && e.npc==npc).unwrap().1];
        }
        if let Some(entry)=ROSTER.iter().find(|x|x.spec.model==model && x.pack=="erte") {
            return if super::live_test::ds3_encounter() { expand(vec![entry.spec]) } else { vec![entry.spec] };
        }
    }
    if run.debug&&node.kind==NodeKind::Boss&&let Some(test)=run.boss_test.filter(|t|t.act==run.act) {
        let group=debug_encounters().get(usize::from(test.encounter)).cloned().unwrap_or_default();
        if party()||!party_only_group(&group){return expand(group);}
    }
    if run.in_finale()&&let Some(ending)=run.ending_route {
        if node.kind==NodeKind::Boss {
            if let Some(relic)=run.ending_target {
                return ending_relic_roster(relic,party());
            }
            return if ending==erdtree_tower::ending::Ending::Nightlord {
                nightlord_boss_roster(run.seed,party())
            } else {
                ending_boss_roster(ending,party())
            };
        }
        // 兼容旧版 4 层 schema=10 暂退存档的精英夜王节点
        if node.kind==NodeKind::Elite&&ending==erdtree_tower::ending::Ending::Nightlord {
            return nightlord_boss_roster(run.seed^1,party());
        }
    }
    roster(node.kind,run.seed,node_ordinal(run,id),node.layer*11/(run.floors()-1),run.act)
}
#[derive(Default)]
pub(crate) struct SpawnRetry {
    key: Option<(u64,u8,usize)>,
    group: Vec<Enemy>,
    failed: Vec<i32>,
}

impl SpawnRetry {
    pub fn roster(&self, run:&erdtree_tower::Run, id:usize, networked:bool) -> Vec<Enemy> {
        if !networked && !run.training && self.key==Some((run.seed,run.act,id)) {
            return self.group.clone();
        }
        node_roster(run,id)
    }

    pub fn replace(&mut self, run:&erdtree_tower::Run, id:usize, current:&[Enemy], slot:usize,
        available:impl Fn(&Enemy)->bool) -> Option<Enemy> {
        if run.training || !matches!(run.nodes.get(id)?.kind, NodeKind::Monster|NodeKind::Elite)
            || self.roster(run,id,false)!=current {return None;}
        let old=*current.get(slot)?;
        if old.bar!=0 || !(old.kind==NodeKind::Monster || old.kind==NodeKind::Elite && ordinary_strong(&old)) {return None;}
        let key=Some((run.seed,run.act,id));
        let candidate=field_pool().filter(|e| e.act==old.act && e.kind==old.kind && e.bar==0
            && !e.dlc && roster_extra(e).is_none() && (e.kind==NodeKind::Monster || ordinary_strong(e))
            && !current.iter().any(|other|other.model==e.model) && (self.key!=key || !self.failed.contains(&e.model))
            && available(e))
            .min_by_key(|e|(e.extended,mix(run.seed ^ e.npc as u64)))?;
        if self.key!=key {self.failed.clear();}
        self.key=key;
        self.failed.push(old.model);
        self.group=current.to_vec();
        self.group[slot]=candidate;
        Some(candidate)
    }
}

#[test]
fn spawn_retry_changes_only_the_failed_slot_and_preserves_the_original_draw() {
    let run=erdtree_tower::Run::new(91,erdtree_tower::Class::Samurai);
    let id=run.nodes.iter().position(|n|n.kind==NodeKind::Monster).unwrap();
    let group=expand(node_roster(&run,id));
    let mut retry=SpawnRetry::default();
    assert_eq!(retry.roster(&run,id,false),group);
    assert!(retry.replace(&run,id,&group,1,|_|false).is_none());
    assert!(retry.replace(&run,id,&group[..1],0,|_|true).is_none());
    let first=retry.replace(&run,id,&group,1,|_|true).unwrap();
    let mut expected=group.clone();
    expected[1]=first;
    assert_eq!(retry.roster(&run,id,false),expected);
    assert_eq!(retry.roster(&run,id,true),group);
    assert!(retry.replace(&run,id,&group,1,|_|true).is_none());
    let second=retry.replace(&run,id,&expected,1,|_|true).unwrap();
    assert_ne!(first.model,second.model);
    assert!(!group.iter().any(|e|e.model==second.model));
    assert_eq!(node_roster(&run,id),group);
    let other=run.nodes.iter().position(|n|n.kind==NodeKind::Boss).unwrap();
    assert_eq!(retry.roster(&run,other,false),node_roster(&run,other));
    assert!(retry.replace(&run,other,&node_roster(&run,other),0,|_|true).is_none());
}

#[test]
fn spawn_retry_preserves_field_tiers_for_reported_models() {
    let mut run=erdtree_tower::Run::new(91,erdtree_tower::Class::Samurai);
    let id=run.nodes.iter().position(|n|n.kind==NodeKind::Monster).unwrap();
    for model in [5110,5241,5271] {
        let old=field_pool().find(|e|e.model==model).unwrap();
        let first=field_pool().find(|e|e.act==old.act&&e.kind==NodeKind::Monster&&!e.dlc).unwrap();
        let group=expand(vec![first,old]);
        let mut retry=SpawnRetry{key:Some((run.seed,run.act,id)),group:group.clone(),..Default::default()};
        run.training=true;
        assert!(retry.replace(&run,id,&group,1,|_|true).is_none());
        run.training=false;
        let next=retry.replace(&run,id,&group,1,|_|true).unwrap();
        assert_eq!(expand(retry.roster(&run,id,false)),vec![first,next]);
        assert_eq!((next.act,next.kind),(old.act,old.kind));
        assert_eq!(ordinary_strong(&next),model==5271);
        assert!(!next.dlc && roster_extra(&next).is_none() && next.model!=model);
    }
}

pub(crate) fn node_ordinal(run:&erdtree_tower::Run,id:usize)->usize {
    run.visited.iter().take_while(|&&visited|visited!=id)
        .filter(|&&visited|run.nodes[visited].kind==run.nodes[id].kind).count()
}
pub fn boss_test_roster(encounter:u16,party:bool,dlc:bool)->Result<Vec<Enemy>,String> {
    let group=debug_encounters().get(usize::from(encounter)).cloned().ok_or("Boss 测试编号不存在")?;
    boss_test_allowed(&group,party,dlc)?;Ok(group)
}
pub fn boss_test_allowed(group:&[Enemy],party:bool,dlc:bool)->Result<(),String> {
    if group.is_empty(){return Err("Boss 组合为空".into());}
    if !party&&party_only_group(group){return Err("该双 Boss 组合仅限联机".into());}
    if group.iter().any(|e|e.dlc&&!dlc){return Err("需要启用 DLC 敌人资源".into());}
    if party&&(group.iter().any(|e|e.solo||e.extended&&!extended_flags_ready()||matches!(e.npc,950000152|950000154))||map_entities(&group).is_err()) {
        return Err("该组合缺少联机预置槽位，仅限单人测试".into());
    }
    Ok(())
}
pub fn placement(index: usize, count: usize) -> [f32; 3] {
    if count == 1 { return [0.0, 0.05, 0.0]; }
    let angle = std::f32::consts::TAU * index as f32 / count as f32;
    let radius=if count>4 {6.0}else{2.8};
    [angle.cos() * radius, 0.05, angle.sin() * radius]
}
/// 双王：左右各 8 米
pub fn dual_placement(index:usize)->[f32;3] {[if index==0 {-8.0}else{8.0},0.05,0.0]}
pub fn facing(from:[f32;3],target:[f32;3])->f32 {
    (from[0]-target[0]).atan2(from[2]-target[2])
}
pub fn group_outcome(outcomes: &[erdtree_tower::encounter::Outcome], dead: bool) -> erdtree_tower::encounter::Outcome {
    use erdtree_tower::encounter::Outcome::*;
    if dead { return PlayerDied; }
    if outcomes.contains(&LostEntity) { return LostEntity; }
    if outcomes.contains(&SpawnTimedOut) { return SpawnTimedOut; }
    if !outcomes.is_empty() && outcomes.iter().all(|o| *o == Victory) { Victory } else { Waiting }
}
pub fn role(spec:&Enemy)->erdtree_tower::encounter::Role {
    use erdtree_tower::encounter::Role;
    if spec.kind==NodeKind::Elite {Role::Strong}else if spec.kind==NodeKind::Boss||boss_npc(spec.npc) {Role::Boss}else{Role::Weak}
}
#[cfg(test)]
pub fn choose(kind: NodeKind, seed: u64, ordinal: usize,act:u8) -> Enemy {choose_in(kind,seed,ordinal,act,party())}
fn choose_in(kind: NodeKind, seed: u64, ordinal: usize,act:u8,party:bool) -> Enemy {
    select(field_pool().filter(|e|e.act==act&&e.kind==kind&&(kind!=NodeKind::Elite||!ordinary_strong(e))).collect(),seed,ordinal,party)
}
fn select(mut pool:Vec<Enemy>,seed:u64,ordinal:usize,party:bool)->Enemy {
    pool.retain(|e|selectable(e,party));
    // 按参数行打乱（同一模型的变体各自独立排序；旧怪池的参数行由模型号决定，效果与按模型相同）
    pool.sort_by_key(|e|mix(seed ^ (e.npc as u64).wrapping_mul(0x9e3779b97f4a7c15)));
    pool[ordinal % pool.len()]
}

/// 发狂南瓜头士兵（c4340 / c4341）甩旗/插旗时通过 Bullet.assetNo_Hit 在地面生成 300 秒且无敌（hp=-1）的旗帜摆件
/// （AssetEnvironmentGeometryParam 300001 / 300010..300013）；塔内竞技场跨层复用不重载地图，会导致旗子长期留在场地上。
/// 仅在本机内存清空这 6 条弹体的 assetNo_Hit（保留原有攻击判定与伤害），并将对应摆件寿命压短兜底，不改 regulation.bin。
const PUMPKIN_BANNER_BULLETS:[u32;6]=[4340192,4340602,4340612,4340622,4340632,4341192];
const PUMPKIN_BANNER_ASSETS:[u32;5]=[300001,300010,300011,300012,300013];
const PUMPKIN_BANNER_MAX_LIFE:f32=5.0;
fn strip_banner_bullet(row:&mut eldenring::param::BULLET_PARAM_ST)->bool {
    if row.asset_no_hit()>=0 {row.set_asset_no_hit(-1);true}else{false}
}
fn cap_banner_asset(row:&mut eldenring::param::ASSET_GEOMETORY_PARAM_ST)->bool {
    if row.life_time_for_runtime_create()>PUMPKIN_BANNER_MAX_LIFE {
        row.set_life_time_for_runtime_create(PUMPKIN_BANNER_MAX_LIFE);true
    }else{false}
}
pub fn disable_lingering_props() {
    use eldenring::cs::{AssetEnvironmentGeometryParam,Bullet,SoloParamRepository};
    use fromsoftware_shared::FromStatic;
    static DONE:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
    if DONE.load(std::sync::atomic::Ordering::Relaxed) {return;}
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return};
    let (mut found,mut bullets,mut assets)=(0usize,0usize,0usize);
    for id in PUMPKIN_BANNER_BULLETS {
        if let Some(row)=params.get_mut::<Bullet>(id) {found+=1;if strip_banner_bullet(row){bullets+=1;}}
    }
    if found==0 {return;}
    for id in PUMPKIN_BANNER_ASSETS {
        if let Some(row)=params.get_mut::<AssetEnvironmentGeometryParam>(id)&&cap_banner_asset(row) {assets+=1;}
    }
    if found==PUMPKIN_BANNER_BULLETS.len() {DONE.store(true,std::sync::atomic::Ordering::Relaxed);}
    if bullets>0||assets>0 {
        super::log(format!("Pumpkin Head lingering banner props disabled: bullets={bullets}/{found} assets={assets}/{}",PUMPKIN_BANNER_ASSETS.len()));
    }
}

/// 龙王圆形平台（m13_00_00_00 / 0x0d000000）的 MSB 里保留了原版龙王普拉顿桑克斯（c4520_9000，仅靠 EMEVD Event 0 一次性关闭）。
/// 联机无缝同步、死亡复活、客机后进或流式加载竞态时，原版龙王可能被引擎重新启用并在平台正中刷出。
/// 爬塔怪池、Boss 池与骨灰均不包含 c4520；在龙王平台每帧兜底禁用任意游离的 c4520（不写死/不扣血，避免触发原版击杀奖励）。
const DRAGONLORD_BLOCK:i32=0x0d000000;
const DRAGONLORD_MODEL:i32=4520;
fn is_stray_dragonlord(block:i32,npc_id:i32,is_party_slot:bool)->bool {
    block==DRAGONLORD_BLOCK&&npc_id==DRAGONLORD_MODEL&&!is_party_slot
}
/// 只禁用、不强制卸载：守卫在读图时就会碰到这只龙（加载状态还是 Unloaded），这时强制卸载会让游戏释放还在读取中的资源。
/// 用 YAFSML（patch_mem=1，游戏堆换成 mimalloc）时，两次在龙王平台落地的闪退都在守卫出手后 0.2～0.5 秒，
/// 崩在 mimalloc 检查空闲链表时发现链表被写坏（释放后又被写入），所以不再动它的加载状态。
fn suppress_dragonlord_flags(flags:&mut eldenring::cs::ChrDebugFlags)->bool {
    let active=!flags.character_disabled()||!flags.disabled_updates()||!flags.disabled_hit();
    if active {
        flags.set_disabled_hit(true);
        flags.set_disabled_updates(true);
        flags.set_character_disabled(true);
    }
    active
}
pub fn is_tower_slot(entity:u32)->bool {
    (48000000..48100000).contains(&entity)||(51000000..51100000).contains(&entity)
}
#[derive(Default)]
pub struct DragonlordGuard {
    handles:Vec<eldenring::cs::FieldInsHandle>,
    remaining:u8,
}
impl DragonlordGuard {
    pub fn tick(&mut self,world:&mut eldenring::cs::WorldChrMan) {
        let block=world.main_player.as_ref().map_or(-1,|p|i32::from(p.current_block_id));
        if block!=DRAGONLORD_BLOCK {
            self.handles.clear();
            self.remaining=0;
            return;
        }
        let matches=|c:&eldenring::cs::ChrIns|is_stray_dragonlord(block,c.npc_id,is_tower_slot(c.event_entity_id));
        if self.remaining>0 && self.handles.iter().all(|h|{
            let Some(c)=world.chr_ins_by_handle_mut(h).filter(|c|c.field_ins_handle==*h&&matches(c)) else {return false};
            Self::suppress(c);
            true
        }) {
            self.remaining-=1;
            return;
        }
        self.handles.clear();
        #[cfg(feature="live-test")]
        super::perf::GUARD_SCANS.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        for chr in world.chr_sets.iter().flatten().flat_map(|set|set.characters()).filter(|c|matches(c)) {
            self.handles.push(chr.field_ins_handle);
            Self::suppress(chr);
        }
        self.remaining=if self.handles.is_empty(){0}else{29};
    }
    fn suppress(chr:&mut eldenring::cs::ChrIns) {
        let was_disabled=chr.debug_flags.character_disabled();
        if suppress_dragonlord_flags(&mut chr.debug_flags) {
            let status=unsafe {chr.chr_set_entry.as_ref()}.chr_load_status;
            super::log_repeating(format!(
                "DRAGONLORD_GUARD suppressed stray vanilla c4520 entity={} npc_param={} hp={}/{} was_disabled={was_disabled} load={status:?}",
                chr.event_entity_id,chr.npc_param_id,chr.modules.data.hp,chr.modules.data.max_hp
            ));
        }
    }
}

fn mix(mut value:u64)->u64 {
    value=(value^(value>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    value=(value^(value>>27)).wrapping_mul(0x94d049bb133111eb);
    value^(value>>31)
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "run in isolation with TOWER_CONVERGENCE_ROOT set to the converted pack"]
    fn convergence_installed_roster() {
        use super::*;
        let root=std::path::PathBuf::from(std::env::var_os("TOWER_CONVERGENCE_ROOT").unwrap());
        erdtree_tower::assets::init(root.join("scene-assets"),root);
        let debug=debug_encounters();
        let codex=codex_bosses(true);
        assert!(ROSTER.iter().all(|x|x.spec.model!=2151&&x.slot!=779));
        assert!(!debug.iter().flatten().any(|e|e.npc==987002151));
        for (model,target,linked) in [(2195,1,0),(4740,1,0),(3301,2,0),(4271,2,0),(4850,2,4072),
                                      (2035,3,0),(4135,3,4400),(4390,3,4391)] {
            let (index,x)=ROSTER.iter().enumerate().find(|(_,x)|x.pack=="convergence"&&x.spec.model==model).unwrap();
            let id=ROSTER_OPTION+index;
            assert!(debug.iter().flatten().any(|e|e.npc==x.spec.npc&&e.act==target));
            assert!(codex.iter().any(|(a,name,_)|*a==target&&*name==x.spec.name));
            for party in [false,true] {for dlc in [false,true] {for act in 1..=3 {
                let options=boss_options(NodeKind::Boss,act,party,dlc);
                assert_eq!(options.iter().filter(|ids|ids.contains(&id)).count(),usize::from(act==target));
                for ids in options {
                    assert!(!boss_group(NodeKind::Boss,act,&ids).iter().any(|e|matches!(e.npc,987004072|987004391|987004400)));
                }
            }}}
            let group=boss_group(NodeKind::Boss,target,&[id]);
            let team=expand(group.clone());
            let ids=encounter_ids(&team).unwrap();
            assert_eq!(ids[0],48040000+x.slot);
            assert_eq!(ids.len(),1+usize::from(linked!=0));
            if linked==0 {continue;}
            let other=if linked==4072 {
                assert!(!wave_ready(&group[0],76,100)&&wave_ready(&group[0],75,100));
                team[1]
            } else {
                assert_eq!(next_form(&group[0]).unwrap().model,linked);
                use crate::boss_phases::{setup,TransitionAction,TRANSITION_DELAY};
                let mut lead=group[0];
                let mut stage=setup(&mut lead,true);
                let now=std::time::Instant::now();
                let pos=[1.,2.,3.];
                assert!(matches!(stage.poll(true,Some(pos),now),TransitionAction::HoldWaiting));
                assert!(matches!(stage.poll(true,None,now+TRANSITION_DELAY),
                    TransitionAction::SpawnPhase2{at,next_spec} if at==pos&&next_spec.model==linked));
                assert!(matches!(stage.poll(true,None,now+TRANSITION_DELAY),TransitionAction::Keep));
                replica(group,Some(linked))[0]
            };
            assert_eq!((other.model,other.act),(linked,target));
            assert_eq!(ids[1],48040000+roster_extra(&other).unwrap().slot);
            assert!(!field_pool().any(|e|e.npc==other.npc));
        }
    }
    #[test]
    #[ignore = "run in isolation with TOWER_CONVERGENCE_ROOT set to the converted pack"]
    fn convergence_installed_pool() {
        use super::*;
        let root=std::path::PathBuf::from(std::env::var_os("TOWER_CONVERGENCE_ROOT").unwrap());
        erdtree_tower::assets::init(root.join("scene-assets"),root);
        assert_eq!(convergence_boss_moves().count(),6);
        let debug=debug_encounters();
        let codex=codex_bosses(true);
        for (model,target) in [(2501,2),(3902,1),(4051,2),(3401,3),(3155,1),(3920,1),(5165,2),(3911,2),(2105,3),(3480,3)] {
            let &(id,e)=BOSSES.iter().find(|(_,e)|e.extended&&e.model==model).unwrap();
            assert!(debug.iter().flatten().any(|x|x.npc==e.npc&&x.act==target));
            assert!(codex.iter().any(|(a,name,_)|*a==target&&*name==e.name));
            for party in [true,false] {for dlc in [true,false] {for act in 1..=3 {
                let count=boss_options(NodeKind::Boss,act,party,dlc).iter().filter(|ids|ids.contains(&id)).count();
                assert_eq!(count,usize::from(act==target&&(dlc||!e.dlc)),"{model} act={act} party={party} dlc={dlc}");
            }}}
            let group=boss_group(NodeKind::Boss,target,&[id]);
            assert_eq!(group.len(),1);
            assert_eq!(map_source_act(&group[0]),e.act);
            let slots=map_entities(&group).unwrap();
            assert_eq!(slots,map_entities(&[e]).unwrap());
            println!("{model}: {} -> {target} {slots:?}",e.act);
        }
    }
    #[test]
    fn convergence_boss_acts_follow_model_not_pack_index() {
        use super::*;
        for (model,from,to) in [(2501,1,2),(3902,1,1),(4051,1,2),(3401,2,3),(3155,2,1),
                               (3920,2,1),(5165,2,2),(3911,3,2),(2105,3,3),(3480,3,3)] {
            for npc in [950000346,950000360] {
                let e=Enemy{extended:true,npc,..enemy("test",model,from,NodeKind::Boss)};
                assert_eq!(encounter_act(&e),to);
                assert_eq!(convergence_boss_act(&Enemy{extended:false,..e}),None);
                assert_eq!(convergence_boss_act(&Enemy{kind:NodeKind::Elite,..e}),None);
                assert_eq!(convergence_boss_act(&Enemy{think:0,..e}),None);
            }
        }
    }
    #[test]
    fn stray_dragonlord_guard_only_suppresses_vanilla_c4520_on_dragonlord_platform() {
        assert!(super::is_stray_dragonlord(0x0d000000,4520,false));
        assert!(!super::is_stray_dragonlord(0x2d020000,4520,false),"only active on m13_00_00_00");
        assert!(!super::is_stray_dragonlord(0x0d000000,4511,false),"other dragons unaffected");
        assert!(!super::is_stray_dragonlord(0x0d000000,4520,true),"never touches tower party slots");
        assert!(super::POOLS.iter().all(|e|e.model!=4520));
        assert!(super::BOSSES.iter().all(|(_,e)|e.model!=4520));
        let mut flags=eldenring::cs::ChrDebugFlags(0);
        flags.set_force_loaded(true);
        assert!(super::suppress_dragonlord_flags(&mut flags));
        assert!(flags.character_disabled()&&flags.disabled_updates()&&flags.disabled_hit());
        assert!(!flags.force_unloaded()&&flags.force_loaded(),"load state is left to the game");
        assert!(!super::suppress_dragonlord_flags(&mut flags),"idempotent once suppressed");
    }
    #[test]
    fn pumpkin_banner_props_are_stripped_without_affecting_attack_data() {
        let mut bullet:eldenring::param::BULLET_PARAM_ST=unsafe {std::mem::zeroed()};
        bullet.set_asset_no_hit(300001);
        bullet.set_atk_id_bullet(4340190);
        bullet.set_life(10.0);
        assert!(super::strip_banner_bullet(&mut bullet));
        assert_eq!(bullet.asset_no_hit(),-1);
        assert_eq!(bullet.atk_id_bullet(),4340190);
        assert_eq!(bullet.life(),10.0);
        assert!(!super::strip_banner_bullet(&mut bullet),"idempotent on second pass");

        let mut asset:eldenring::param::ASSET_GEOMETORY_PARAM_ST=unsafe {std::mem::zeroed()};
        asset.set_life_time_for_runtime_create(300.0);
        assert!(super::cap_banner_asset(&mut asset));
        assert_eq!(asset.life_time_for_runtime_create(),super::PUMPKIN_BANNER_MAX_LIFE);
        assert!(!super::cap_banner_asset(&mut asset));
    }
    #[test]
    fn reassigned_field_enemies_are_drawn_only_in_their_new_slots() {
        for party in [false,true] {
            for (act,models) in [(1,&[4240,3010,3020,5271][..]),(2,&[3810,5550,5421][..]),(3,&[5081,3900,5840,5931,3061,5320,5061][..])] {
                let strong:std::collections::HashSet<_>=(0..100).map(|n|choose_strong(3,n,act,party).model).collect();
                assert!(models.iter().all(|m|strong.contains(m)));
                for i in 0..600 {assert!(!models.contains(&choose_elite(19,i,act,party).model));}
            }
            for (act,model) in [(1,2140),(2,3910),(2,4220),(2,5040),(2,5960),(2,4420),(2,5640),(3,5250),(3,4560)] {
                let e=(0..600).map(|i|choose_elite(42,i,act,party)).find(|e|e.model==model).unwrap();
                assert_eq!(e.act,act);assert!(map_entities(&[e]).is_ok());
            }
        }
    }
    #[test]
    fn act_three_has_castle_sol_knight_and_act_one_keeps_ordinary_knights() {
        let elite=(0..640).map(|i|choose_elite(42,i,3,true)).find(|e|e.model==3010).unwrap();
        let strong=(0..100).map(|i|choose_strong(42,i,1,true)).find(|e|e.model==3010).unwrap();
        assert_ne!(elite.npc,strong.npc);
        assert!(elite_combatant(&elite)&&!elite_combatant(&strong));
        assert!(map_entities(&[elite]).is_ok()&&map_entities(&[strong]).is_ok());
    }
    #[test]
    fn retired_field_bosses_and_rotten_duelist_never_roll() {
        for party in [false,true] {for act in 1..=3 {for kind in [NodeKind::Monster,NodeKind::Elite,NodeKind::Boss] {for ordinal in 0..180 {
            let group=roster_in(kind,91,ordinal,11,act,party);
            assert!(!group.is_empty());
            assert!(group.iter().all(|e|!matches!(e.name,"黑夜骑兵"|"提比亚的唤声船"|"腐败守墓斗士")));
            if party {map_entities(&group).unwrap();}
        }}}}
    }
    #[test]
    fn no_dlc_boss_draws_exclude_promised_radahn_but_keep_starscourge() {
        use super::*;
        for model in [5020,5010,5120,5220,5130] {assert!(BOSSES.iter().any(|(_,e)|e.model==model&&e.dlc));}
        assert!(BOSSES.iter().any(|(_,e)|e.model==4730&&!e.dlc));
        for party in [false,true] {for act in 1..=3 {for kind in [NodeKind::Boss,NodeKind::Elite] {
            for ordinal in 0..180 {
                let group=boss_roster_with_dlc(kind,42,ordinal,act,party,false);
                assert!(!group.is_empty());assert!(group.iter().all(|e|!e.dlc));
            }
        }}}
        assert!((0..180).flat_map(|i|boss_roster_with_dlc(NodeKind::Boss,42,i,2,true,false)).any(|e|e.model==4730));
        // 约定之王拉塔恩（5220）与全部 11 位夜王专属隐藏结局终局，不再混入常规 1~3 幕 Boss 池
        for act in 1..=3 {
            assert!((0..180).flat_map(|i|boss_roster_with_dlc(NodeKind::Boss,42,i,act,true,true)).all(|e|!ENDING_EXCLUSIVE_MODELS.contains(&e.model)));
        }
        assert_eq!(ending_boss_roster(erdtree_tower::ending::Ending::PromisedConsort,false)[0].model,5220);
        assert_eq!(ending_boss_roster(erdtree_tower::ending::Ending::PromisedConsort,true)[0].model,5220);
        assert_eq!(ending_boss_roster(erdtree_tower::ending::Ending::Nightlord,false)[0].model,7580);
        assert!(map_entities(&ending_boss_roster(erdtree_tower::ending::Ending::PromisedConsort,true)).is_ok());
        assert!(map_entities(&ending_boss_roster(erdtree_tower::ending::Ending::Nightlord,true)).is_ok());
        let nightlords_solo=nightlord_candidates(false);
        assert_eq!(nightlords_solo.len(),9);
        let pest=nightlords_solo.iter().find(|g|g[0].model==7520).expect("Sentient Pest trio");
        assert_eq!(pest.iter().map(|e|e.model).collect::<Vec<_>>(),vec![7520,7530,7521]);
        assert!(map_entities(pest).is_ok());
        let nightlords_party=nightlord_candidates(true);
        assert_eq!(nightlords_party.len(),9);
        for g in &nightlords_party {assert!(map_entities(g).is_ok(),"nightlord {} needs party slot",debug_group_name(g));}
        // 优先抽取图鉴未击败的夜王；全部击败后回到全池
        let all_but_one:std::collections::HashSet<String>=nightlords_solo.iter().skip(1).map(|g|g[0].name.to_owned()).collect();
        for seed in 0..30 {
            let picked=nightlord_boss_roster_with_defeated(seed,false,&all_but_one);
            assert_eq!(picked[0].model,nightlords_solo[0][0].model);
        }
        let all_done:std::collections::HashSet<String>=nightlords_solo.iter().map(|g|g[0].name.to_owned()).collect();
        let fallback=nightlord_boss_roster_with_defeated(123,false,&all_done);
        assert!(NIGHTLORD_GROUPS.iter().any(|g|g[0]==fallback[0].model));
        for (index,group) in debug_encounters().iter().enumerate() {
            if group.iter().any(|e|e.dlc){assert!(boss_test_roster(index as u16,true,false).is_err());}
        }
    }
    #[test]
    fn debug_catalog_includes_dynamic_knight_pair_with_party_slots() {
        use super::*;
        for pair in DUAL_PAIRS {
            let groups=debug_encounters();
            let index=groups.iter().position(|g|g.len()==2&&g.iter().map(|e|e.name).eq(pair)).expect("dynamic boss pair must be listed");
            let group=boss_test_roster(index as u16,true,true).unwrap();
            assert!(group.iter().all(|e|e.act==3&&e.kind==NodeKind::Boss));
            let ids=map_entities(&group).unwrap();assert_eq!(ids.len(),2);assert_ne!(ids[0],ids[1]);
            let mut run=erdtree_tower::Run::new(91,erdtree_tower::Class::Samurai);
            assert!(boss_test_roster(index as u16,false,true).is_err());
            let node=run.debug_boss_test(index as u16,3).unwrap();assert_eq!(node_roster(&run,node).len(),1,"old party test saves cannot spawn the pair in solo");
            for name in pair {assert!((0..200).any(|ordinal|boss_roster(NodeKind::Boss,91,ordinal,3,false).iter().any(|e|e.name==name)),"solo keeps {name}");}
            assert!((0..200).any(|ordinal|party_only_group(&boss_roster(NodeKind::Boss,91,ordinal,3,true))),"party keeps the pair");
        }
    }
    #[test]
    fn boss_test_catalog_preserves_every_group_and_checks_party_slots() {
        use super::*;
        let groups=debug_encounters();
        let originals=BOSSES.iter().map(|(id,_)|*id).collect::<std::collections::HashSet<_>>().len();
        assert_eq!(groups[..originals].iter().map(Vec::len).sum::<usize>(),BOSSES.len()+1);
        for (index,id) in BOSSES.iter().map(|(id,_)|*id).collect::<Vec<_>>().into_iter().fold(Vec::new(),|mut ids,id|{if !ids.contains(&id){ids.push(id);}ids}).into_iter().enumerate(){
            if id==136 {assert_eq!(groups[index].iter().map(|e|e.model).collect::<Vec<_>>(),[3560,3570]);continue;}
            assert_eq!(groups[index],BOSSES.iter().filter(|(group,_)|*group==id).map(|(_,e)|*e).collect::<Vec<_>>(),"existing debug IDs must not move");
        }
        assert!(!groups.is_empty()&&groups.len()<4096);
        for (index,group) in groups.iter().enumerate(){
            if party_only_group(group){assert!(boss_test_roster(index as u16,false,true).is_err());continue;}
            assert_eq!(boss_test_roster(index as u16,false,true).unwrap(),*group);
            let mut run=erdtree_tower::Run::new(91,erdtree_tower::Class::Samurai);
            let node=run.debug_boss_test(index as u16,group[0].act).unwrap();
            assert_eq!(node_roster(&run,node),*group);
            if group.iter().any(|e|e.dlc){assert!(boss_test_roster(index as u16,false,false).is_err());}
            if let Ok(party)=boss_test_roster(index as u16,true,true){assert!(map_entities(&party).is_ok());assert!(party.iter().all(|e|!e.solo));}
            else {println!("BOSS_TEST_SOLO_ONLY #{index}: {:?}",group.iter().map(|e|e.name).collect::<Vec<_>>());}
        }
        assert!(boss_test_roster(u16::MAX,false,true).is_err());
        println!("BOSS_TEST_CATALOG groups={} parts={} party={}",groups.len(),BOSSES.len(),(0..groups.len()).filter(|&i|boss_test_roster(i as u16,true,true).is_ok()).count());
    }
    #[test]
    fn every_enemy_gets_a_tower_bar_name_and_bosses_keep_theirs() {
        let names=include_str!("../../scene-builder/BossBarNames.cs");assert!(names.contains(&format!("PoolNameFirst={}",super::POOL_NAME_FIRST)));
        for e in super::POOLS.iter() {let text=super::bar_text(e).unwrap();assert!((super::POOL_NAME_FIRST..super::POOL_NAME_FIRST+super::pool_name_count() as i32).contains(&text));}
        for (_,boss) in super::BOSSES.iter() {
            let text=super::bar_text(boss).unwrap();assert!((super::BOSS_NAME_FIRST..super::BOSS_NAME_FIRST+super::boss_name_count() as i32).contains(&text));
            if boss.bar>0 {assert_eq!(text,super::BOSS_NAME_FIRST+boss.bar as i32-1);assert_eq!(super::bar_rank(boss),0);}
            let elite=super::Enemy{npc:boss.npc+1,kind:NodeKind::Elite,bar:0,..*boss};assert_eq!(super::bar_text(&elite),Some(super::BOSS_NAME_FIRST+(boss.npc-950000000)/2));
        }
        assert!(super::BOSS_NAME_FIRST+(super::boss_name_count() as i32)<=super::POOL_NAME_FIRST);
    }
    #[test]
    fn spawn_roles_follow_enemy_kind() {
        use erdtree_tower::encounter::{Outcome::*,Role};
        for (_,boss) in super::BOSSES.iter() {assert_eq!(super::role(boss),Role::Boss);assert_eq!(super::role(&super::Enemy{npc:boss.npc+1,kind:NodeKind::Elite,..*boss}),Role::Strong);}
        for e in super::POOLS.iter() {assert_eq!(super::role(e),match e.kind {NodeKind::Monster=>Role::Weak,NodeKind::Elite=>Role::Strong,_=>Role::Boss});}
        assert_eq!(super::group_outcome(&[Victory,Waiting,Waiting],false),Waiting);
        assert_eq!(super::group_outcome(&[Victory,Victory,Victory],false),Victory);
    }
    #[test]
    fn wormfaces_are_excluded_from_all_encounters() {
        for act in 1..=3 {for kind in [NodeKind::Monster,NodeKind::Elite,NodeKind::Boss] {for seed in 0..300 {
            assert!(roster(kind,seed,seed as usize%40,11,act).iter().all(|e|!matches!(e.model,4570|4580)));
        }}}
    }
    #[test]
    fn reported_stalling_models_keep_slots_but_are_never_selected() {
        for model in [4050,4602] {assert!(MAP_ENTITIES.iter().any(|(e,_)|e.model==model));}
        for party in [false,true] {for act in 1..=3 {for kind in [NodeKind::Monster,NodeKind::Elite,NodeKind::Boss] {for seed in 0..300 {
            assert!(roster_in(kind,seed,seed as usize%40,11,act,party).iter().all(|e|!matches!(e.model,4050|4602)));
        }}}}
    }
    #[test]
    fn ordinary_rooms_exclude_bloodhound_knights_at_every_stage() {
        for act in 1..=3 {for layer in 0..12 {for ordinal in 0..40 {
            for seed in [0,42,999] {
                let group=super::roster(NodeKind::Monster,seed,ordinal,layer,act);
                assert!(group.iter().all(|enemy|!super::NOT_IN_ORDINARY_ROOMS.contains(&enemy.model)));
                assert_eq!(group.len(),match layer/3 {0=>2,1|2=>3,_=>4});
            }
        }}}
        assert!((0..40).any(|n|super::roster(NodeKind::Elite,42,n,0,1).iter().any(|e|e.model==4290)));
        // 咒剑士移到第二幕精英房。
        assert!((0..400).any(|n|super::roster_in(NodeKind::Elite,42,n,0,2,false).iter().any(|e|e.model==5040)));
    }
    #[test]
    fn preview_groups_duplicates_and_preserves_spawn_names() {
        use super::*;
        let first=POOLS[0];let other=*POOLS.iter().find(|e|e.name!=first.name).unwrap();
        assert_eq!(preview_names(&[first,other,first]),format!("{} ×2  ·  {}",crate::i18n::t(first.name),crate::i18n::t(other.name)));
        assert!(preview_names(&[]).is_empty());
        let one=preview_texts(&[first]);
        let repeated=preview_texts(&[first,other,first]);
        assert_eq!(repeated.len(),2);
        assert_eq!(repeated[0],one[0]+1);
        assert_eq!(repeated[1],preview_texts(&[other])[0]);
        assert!(preview_texts(&[]).is_empty());
        for act in 1..=3 {for seed in 0..100 {for kind in [NodeKind::Monster,NodeKind::Elite,NodeKind::Boss] {
            let group=roster(kind,seed,0,11,act);
            assert_eq!(preview_texts(&group).len(),group.iter().map(|e|e.name).collect::<std::collections::HashSet<_>>().len());
        }}}
    }
    use super::*;
    #[test]
    fn map_control_flags_stay_in_verified_groups_and_reject_invalid_ids() {
        let mut used=std::collections::HashSet::new();
        for (_,ids) in MAP_ENTITIES.iter(){for &id in ids {
            let (request,ready)=map_controls(id).unwrap();
            let groups=match extended_slot(id){None=>(45008,45009),Some(0..500)=>(45018,45018),Some(_)=>(45027,45027)};
            assert_eq!((request/1000,ready/1000),groups);
            assert!(used.insert(request));assert!(used.insert(ready));
        }}
        for id in [0,48000000,48010300,48020300,EXTENDED_FIRST+EXTENDED_SLOTS,u32::MAX] {assert_eq!(map_controls(id),None);}
    }
    #[test]
    fn formation_flags_encode_each_slot_without_colliding_with_activation() {
        let mut bases=std::collections::HashSet::new();
        for (_,ids) in MAP_ENTITIES.iter(){for &entity in ids {
            for slot in 0..12 {
                let bits=map_position_flags(entity,slot).unwrap();
                assert_eq!(bits.iter().enumerate().filter(|(_,(_,set))|*set).map(|(i,_)|1usize<<i).sum::<usize>(),slot);
                let groups:&[u32]=if extended_slot(entity).is_some(){&[45019,45027,45028,45029]}else{&[45004,45005,45014,45015,45024,45025]};
                for (flag,_) in bits {assert!(groups.contains(&(flag/1000)));if slot==0{assert!(bases.insert(flag));}}
            }
            assert!(map_position_flags(entity,12).is_none());
        }}
    }
    #[test]
    fn map_entities_assign_distinct_copies_and_reject_unknown_or_exhausted_slots() {
        let spec=choose(NodeKind::Monster,42,0,1);
        let ids=map_entities(&[spec;4]).unwrap();
        assert_eq!(ids.iter().copied().collect::<std::collections::HashSet<_>>().len(),4);
        assert_eq!(ids,map_entities(&[spec;4]).unwrap());
        assert!(map_entities(&[spec;5]).is_err());
        assert!(map_entities(&[Enemy{npc:-1,..spec}]).is_err());
        assert!(map_entities(&[Enemy{think:0,..spec}]).is_err());
        assert!(map_entities(&[spec,Enemy{act:2,..spec}]).is_err());
    }
    #[test]
    fn sentinel_is_an_elite_and_starscourge_is_an_act_two_boss() {
        for networked in [false,true] {for (act,name,model,kind) in [(1,"大树守卫",3251,NodeKind::Elite),(2,"“碎星”拉塔恩",4730,NodeKind::Boss)] {
            let mut seen=false;
            for ordinal in 0..300 {
                let group=roster_in(kind,91,ordinal,11,act,networked);
                if let Some(enemy)=group.iter().find(|e|e.name==name) {
                    assert_eq!((enemy.act,enemy.kind,enemy.model),(act,kind,model));
                    if kind==NodeKind::Elite {assert_eq!(role(enemy),erdtree_tower::encounter::Role::Strong);}
                    if model==4730 {assert_eq!(group.len(),1);assert!(!enemy.dlc);}
                    if networked {map_entities(&group).unwrap();}
                    seen=true;
                }
                let other=if kind==NodeKind::Boss{NodeKind::Elite}else{NodeKind::Boss};
                assert!(roster_in(other,91,ordinal,11,act,networked).iter().all(|e|e.name!=name));
                assert!(roster_in(NodeKind::Monster,91,ordinal,11,act,networked).iter().all(|e|e.name!=name));
            }
            assert!(seen,"missing act {act} {kind:?} {name}, party={networked}");
        }}
    }
    #[test]
    fn crucible_knight_moves_to_act_two_and_keeps_its_party_slot() {
        for party in [false, true] {
            let mut found = false;
            for act in 1..=3 {
                for ordinal in 0..180 {
                    let group = boss_roster(NodeKind::Elite, 91, ordinal, act, party);
                    for e in group.iter().filter(|e| e.npc == 950000075) {
                        assert_eq!(act, 2);
                        assert_eq!(map_source_act(e), 1);
                        assert!(map_entities(&[*e]).is_ok());
                        found = true;
                    }
                }
            }
            assert!(found);
        }
    }
    #[test]
    fn zamor_and_runebear_join_late_act_two_pairs_with_existing_party_entities() {
        for party in [false,true] {for model in [7100,4630] {
            let mut seen=false;
            for ordinal in 0..400 {
                let seed=91+ordinal as u64/100;
                let group=roster_in(NodeKind::Elite,seed,ordinal,11,2,party);
                if let Some(enemy)=group.iter().find(|e|e.model==model) {
                    assert_eq!(group.len(),2);assert_eq!(enemy.act,2);
                    assert_eq!(enemy.kind,NodeKind::Elite);assert_eq!(map_source_act(enemy),1);
                    assert_eq!(map_entities(&group).unwrap().len(),2);
                    seen=true;
                }
                for act in 1..=3 {
                    assert!(roster_in(NodeKind::Boss,seed,ordinal,11,act,party).iter().all(|e|e.model!=model));
                    assert!(roster_in(NodeKind::Monster,seed,ordinal,11,act,party).iter().all(|e|e.model!=model));
                }
            }
            assert!(seen,"model {model} missing, party={party}");
        }}
    }
    #[test]
    fn boss_derived_elites_follow_sequential_pacing_and_wave_gap() {
        use erdtree_tower::{encounter::{Outcome,Pacing,Role,SpawnGap,may_spawn_paced},law::Law};
        use std::time::Duration as D;
        for networked in [false,true] {
            let mut groups=0;
            for act in [2,3] {for ordinal in 0..200 {
                let group=boss_roster(NodeKind::Elite,91,ordinal,act,networked);
                if act==2 {assert_eq!(group.len(),1,"fixed groups are retired from act two");}
                if group.len()<2 {continue;}
                groups+=1;
                let roles:Vec<_>=group.iter().map(role).collect();
                assert!(roles.iter().all(|r|*r==Role::Strong),"elite group bypassed pacing: {:?}",group.iter().map(|e|e.name).collect::<Vec<_>>());
                let alive=[(Outcome::Waiting,Some((100,100)))];
                let dead=[(Outcome::Victory,None)];
                let eligible=|pacing:Pacing,earlier:&[(Outcome,Option<(i32,i32)>) ]|may_spawn_paced(networked,false,pacing.waits(earlier),&roles,1,&[earlier[0].0]);
                let pacing=Law::default().elite_pacing();
                let mut gap=SpawnGap::default();
                assert!(!gap.allows(D::ZERO,eligible(pacing,&alive)));
                assert!(!gap.allows(D::from_secs(10),eligible(pacing,&dead)));
                assert!(!gap.allows(D::from_millis(12999),eligible(pacing,&dead)));
                assert!(gap.allows(D::from_secs(13),eligible(pacing,&dead)));
                let half=Law::default().toggle(32).elite_pacing();
                assert!(!eligible(half,&alive));
                assert!(eligible(half,&[(Outcome::Waiting,Some((50,100)))]));
                assert!(eligible(Law::default().toggle(33).elite_pacing(),&alive));
            }}
            assert!(groups>0,"must exercise real multi-enemy elite groups");
        }
    }
    #[test]
    fn boss_encounters_keep_simultaneous_spawning() {
        use erdtree_tower::encounter::{Outcome,Role,may_spawn_paced};
        for group in debug_encounters() {
            let roles:Vec<_>=group.iter().map(role).collect();
            assert!(roles.iter().all(|r|*r==Role::Boss));
            for i in 0..group.len() {for networked in [false,true] {
                assert!(may_spawn_paced(networked,false,true,&roles,i,&vec![Outcome::Waiting;i]));
            }}
        }
    }
    #[test]
    fn all_generated_party_combat_rosters_have_map_entity_slots() {
        for act in 1..=3 {for seed in 0..300 {for kind in [NodeKind::Monster,NodeKind::Elite,NodeKind::Boss] {
            let group=party_roster_for_test(kind,seed,seed as usize%24,seed as usize%12,act);
            assert!(group.iter().all(|e|!e.retired));
            let ids=map_entities(&group).unwrap();
            assert_eq!(ids.len(),group.len());
            assert_eq!(ids.iter().copied().collect::<std::collections::HashSet<_>>().len(),group.len());
        }}}
    }
    #[test]
    fn retired_gargoyle_never_returns_as_a_solo_or_party_elite() {
        for party in [false,true] {for ordinal in 0..64 {
            assert!(boss_roster(NodeKind::Elite,42,ordinal,3,party).iter().all(|e|!matches!(e.npc,950000153|950000155)));
        }}
    }
    #[test]
    fn act_two_casters_are_available_in_solo_and_coop_with_existing_slots() {
        for model in [3702,4110,5311] {
            let spec=*POOLS.iter().find(|e|e.model==model).unwrap();
            assert_eq!((spec.act,spec.kind),(2,NodeKind::Monster));
            assert!(!spec.retired);assert!(!spec.solo);
            assert_eq!(spec.dlc,model==5311);
            assert_eq!(map_entities(&[spec;4]).unwrap().len(),4);
            if spec.dlc&&!erdtree_tower::dlc::enemies_allowed(){continue;}
            for party in [false,true] {
                assert!((0..800).any(|seed|roster_in(NodeKind::Monster,seed,seed as usize%24,0,2,party).iter().any(|e|e.model==model)),"caster {model}, party={party}");
            }
        }
    }
    #[test]
    fn trivial_weak_enemies_leave_the_act_two_and_three_pools() {
        for act in 2..=3 {for seed in 0..600 {
            for e in roster_in(NodeKind::Monster,seed,seed as usize%24,seed as usize%12,act,false) {
                assert!(!e.retired);
                if e.kind==NodeKind::Monster {assert!(!["巨蚁"].contains(&e.name),"{}",e.name);}
            }
        }}
        assert_eq!(POOLS.iter().filter(|e|e.retired&&e.kind==NodeKind::Monster&&e.act>=2).count(),23);
    }
    #[test]
    fn slow_enemies_leave_the_act_two_and_three_pools() {
        // 机动性差（不动或移动很慢）的怪：泥人、大型腐烂尸体、腐烂尸体、大型腐烂软泥、各种米兰达花、巨大神谕众使者
        let slow=[3750,3662,3661,4171,4480,4482,5380,3630];
        for act in 2..=3 {for seed in 0..600 {for kind in [NodeKind::Monster,NodeKind::Elite] {for party in [false,true] {
                let group=roster_in(kind,seed,seed as usize%24,seed as usize%12,act,party);
                assert!(group.iter().all(|e|!slow.contains(&e.model)),"act={act} kind={kind:?} seed={seed} party={party}: {group:?}");
        }}}}
        for act in 2..=3 {assert!(POOLS.iter().filter(|e|e.act==act&&e.kind==NodeKind::Monster&&selectable(e,true)).count()>=7,"early fights still draw a varied set of weak enemies");}
        // 第二幕的巨型螯虾改为精英：普通战里不再作为小怪出现，精英战与后几层的强怪可以抽到
        assert!(POOLS.iter().any(|e|e.act==2&&e.model==4420&&e.kind==NodeKind::Elite));
    }
    #[test]
    fn appended_weak_enemies_join_solo_and_party_rosters() {
        let solo:Vec<_>=POOLS.iter().filter(|e|e.appended&&!e.extended&&!WOLF_AND_SKELETON.contains(&e.model)&&!LATEST_POOL_MODELS.contains(&e.model)&&e.model!=4210).collect();
        assert_eq!(solo.len(),9);assert!(solo.iter().all(|e|(e.kind==NodeKind::Monster||e.model==4420)&&e.act>=2&&(!e.retired||e.model==3661)&&!e.dlc&&!e.solo));
        let mut seen=std::collections::HashSet::new();
        for act in 2..=3 {for seed in 0..800 {
            let group=roster_in(NodeKind::Monster,seed,seed as usize%24,seed as usize%12,act,true);
            assert_eq!(group,roster_in(NodeKind::Monster,seed,seed as usize%24,seed as usize%12,act,false));
            map_entities(&group).unwrap();
            for e in group {if solo.iter().any(|old|old.model==e.model) {seen.insert(e.model);}}
        }}
        assert_eq!(seen.len(),7,"rotting corpse is retired; giant crayfish is now elite-room only");
        assert!(!seen.contains(&4420));
        assert!((0..800).any(|seed|roster_in(NodeKind::Elite,seed,0,0,2,true).iter().any(|e|e.model==4420)));
        // 追加的普通怪排在追加的 Boss 之后，再之后是序号 153 起的 DLC Boss
        let legacy=legacy_previews();
        assert_eq!(&legacy[legacy.len()-12..legacy.len()-9],&["幽魂随从","小壶","火焰战车"]);
        assert_eq!(&legacy[legacy.len()-18..legacy.len()-12],&["英雄石像鬼","老将尼奥","“死龙”弗尔桑克斯","黑夜骑兵","混种战士","提比亚的唤声船"]);
        let names=&legacy[..legacy.len()-18];assert_eq!(&names[names.len()-15..names.len()-6],&solo.iter().map(|e|e.name).collect::<Vec<_>>()[..]);
        assert_eq!(&names[names.len()-6..],&["融泥骑士","黄金河马","“狂龙”贝勒","约定之王拉塔恩","“穿刺者”梅瑟莫","“碎星”拉塔恩"]);
    }
    #[test]
    fn appended_bosses_have_party_slots_and_reach_boss_rosters() {
        let trial:Vec<_>=BOSSES.iter().filter(|(_,e)|e.appended).collect();
        assert_eq!(trial.len(),32);
        assert!(trial.iter().all(|(_,e)|!e.solo&&e.bar>0));
        assert_eq!(trial.iter().filter(|(_,e)|e.retired).map(|(_,e)|e.name).collect::<Vec<_>>(),["黑夜骑兵","提比亚的唤声船"]);
        let mut seen=std::collections::HashSet::new();
        for act in 1..=3 {for seed in 0..400 {for kind in [NodeKind::Elite,NodeKind::Boss] {
            assert!(roster_in(kind,seed,seed as usize%24,0,act,false).iter().all(|e|!e.retired));
            let group=roster_in(kind,seed,seed as usize%24,0,act,true);map_entities(&group).unwrap();
            for e in group {if e.appended&&boss_npc(e.npc) {let base=Enemy{npc:e.npc-if kind==NodeKind::Elite {1}else{0},..e};assert_eq!(kind,if elite_only(&base) {NodeKind::Elite}else{NodeKind::Boss});assert!(!PARTY_UNSYNCED.contains(&e.name),"unsynced bosses stay out of party fights");seen.insert(base.npc);}}
        }}}
        let eligible:std::collections::HashSet<_>=trial.iter().filter(|(id,e)|*id!=136&&[NodeKind::Boss,NodeKind::Elite].into_iter().any(|kind|boss_eligible(kind,e)&&encounter_allowed(kind,*id))).map(|(_,e)|e.npc).collect();
        assert_eq!(seen,eligible);
        // 原有 13 个追加 Boss 的名称编号保留；后加的 5 个仍位于列表末尾。
        let legacy=legacy_previews();
        let names=&legacy[..legacy.len()-18];assert_eq!(&names[names.len()-28..names.len()-15],&trial.iter().filter(|(_,e)|e.npc<950000000+LATE_BOSS_FIRST*2).map(|(_,e)|e.name).collect::<Vec<_>>()[..]);
    }
    #[test]
    fn synced_rennala_reaches_party_roster_with_second_phase_ai() {
        let queen=(0..2000).find_map(|seed|roster_in(NodeKind::Boss,seed,0,0,1,true).into_iter().find(|e|e.name=="“满月女王”蕾娜菈")).expect("synced Rennala must be available in multiplayer");
        assert_eq!((queen.model,queen.think),(2031,20310000));
        assert!(map_entities(&[queen]).is_ok());
    }
    #[test]
    fn map_entity_manifest_for_scene_crosscheck() {
        for (spec,ids) in MAP_ENTITIES.iter() {for (slot,id) in ids.iter().enumerate() {
            println!("PARTY_SLOT={}|{}|{}|{}|{}|{}",spec.act,spec.npc,spec.model,spec.think,slot,id);
        }}
        assert_eq!(MAP_ENTITIES.iter().filter(|(e,_)|!e.extended).map(|(_,ids)|ids.len()).sum::<usize>(),867);
        assert_eq!(MAP_ENTITIES.iter().filter(|(e,_)|e.extended).map(|(_,ids)|ids.len()).sum::<usize>(),540);
    }
    #[test]
    fn difficult_field_elites_follow_the_same_room_counts() {
        let names=["狮子混种","大树守卫","猎犬骑士","咒剑士","王室幽魂"];
        for party in [false,true] {
            let mut seen=std::collections::HashSet::new();
            for act in 1..=3 {for layer in [0,3,6,11] {for seed in 0..20 {for ordinal in 0..40 {
                let group=roster_in(NodeKind::Elite,seed,ordinal,layer,act,party);
                for enemy in &group {if names.contains(&enemy.name) {
                    assert_eq!(group.len(),if layer<3 {1}else{2},"{} party={party} layer={layer}",enemy.name);
                    seen.insert(enemy.name);if party {assert_eq!(map_entities(&group).unwrap().len(),group.len());}
                }}
            }}}}
            assert_eq!(seen,names.into_iter().collect());
        }
    }
    #[test]
    fn first_act_elites_use_curated_combatants_and_tree_sentinel() {
        // 狮子混种与混种战士共用模型；新增精英均有独立联机实体。
        let allowed=[3800,4290,4600,5192,3251,3460,2140,2500,3600,4820];
        let mut seen=std::collections::HashSet::new();
        for seed in 0..100 {for ordinal in 0..24 {for layer in 0..12 {
            let group=roster_in(NodeKind::Elite,seed,ordinal,layer,1,false);
            assert!(group.iter().any(|e|e.kind==NodeKind::Elite));
            for enemy in group.iter().filter(|e|elite_combatant(e)) {
                if enemy.extended {
                    assert!(POOLS.iter().any(|e|e.act==1&&e.kind==NodeKind::Elite&&e.npc==enemy.npc&&e.name==enemy.name));
                    continue;
                }
                assert!(allowed.contains(&enemy.model),"Unexpected elite: {}",enemy.name);
                let boss=BOSSES.iter().find(|(_,e)|e.npc+1==enemy.npc&&elite_only(e));
                assert_eq!(enemy.npc,boss.map_or(900000000+enemy.model*10000,|(_,e)|e.npc+1),"{}",enemy.name);
                seen.insert(enemy.model);
            }
            assert_eq!(group,roster_in(NodeKind::Elite,seed,ordinal,layer,1,false));
        }}}
        assert_eq!(seen,allowed.into_iter().collect());
    }
    #[test]
    fn act_one_elites_include_the_new_field_bosses() {
        let names=["狮子混种","石肤黑王"];
        for party in [false,true] {
            let mut seen=std::collections::HashSet::new();
            for seed in 0..200 {for ordinal in 0..24 {
                for e in roster_in(NodeKind::Elite,seed,ordinal,0,1,party).iter().filter(|e|e.kind==NodeKind::Elite) {
                    if names.contains(&e.name) {
                        seen.insert(e.name);assert_eq!(e.bar,0);
                        if party {
                            let ids=map_entities(&[*e]).unwrap();assert_eq!(ids.len(),1);
                            if e.npc>=950000322 {
                                assert_eq!(ids[0],48030294+(e.npc-950000322) as u32);
                                assert!(map_controls(ids[0]).is_some());assert_eq!(e.act,1);
                            }
                        }
                    }
                }
                assert!(roster_in(NodeKind::Boss,seed,ordinal,0,1,party).iter().all(|e|!names.contains(&e.name)),"they are elites only");
            }}
            let expected:std::collections::HashSet<_>=names.into_iter().collect();
            assert_eq!(seen,expected,"party={party}");
        }
    }
    #[test]
    fn act_three_has_no_loretta_and_crusader_is_only_an_elite() {
        let mut lerana=false;
        for party in [false,true] {for kind in [NodeKind::Monster,NodeKind::Elite,NodeKind::Boss] {for seed in 0..300 {for ordinal in 0..24 {
            let group=roster_in(kind,seed,ordinal,11,3,party);
            assert!(group.iter().all(|e|e.name!="“圣树骑士”罗蕾塔"&&(kind==NodeKind::Elite||e.name!="混种圣骑士")),"{group:?}");
            if party&&kind==NodeKind::Boss&&group.iter().any(|e|e.name=="“双月骑士”蕾拉娜") {assert_eq!(group.len(),1);map_entities(&group).unwrap();lerana=true;}
        }}}}
        assert!(lerana,"Lerana stays as a single party boss");
    }
    #[test]
    fn act_three_boss_derived_elites_join_late_pairs_in_solo_and_party() {
        for party in [false,true] {for name in ["混种圣骑士","老将尼奥","死亡仪式鸟"] {
            let mut seen=false;
            for ordinal in 0..400 {
                let group=roster_in(NodeKind::Elite,91+ordinal as u64*37,ordinal,11,3,party);
                if let Some(enemy)=group.iter().find(|e|e.name==name) {
                    assert_eq!(group.len(),2);assert_eq!((enemy.act,enemy.kind),(3,NodeKind::Elite));
                    if party {assert_eq!(map_entities(&group).unwrap().len(),2);}seen=true;
                }
                for kind in [NodeKind::Boss,NodeKind::Monster] {assert!(roster_in(kind,91,ordinal,11,3,party).iter().all(|e|e.name!=name));}
            }
            assert!(seen,"{name}, party={party}");
        }}
    }
    #[test]
    fn large_exile_soldiers_are_back_in_act_one() {
        // 大型流刑士兵改为普通房强敌。
        for party in [false,true] {
            assert!((0..600).any(|seed|(0..24).any(|ordinal|roster_in(NodeKind::Monster,seed,ordinal,11,1,party).iter().any(|e|e.model==3020))),"party={party}");
        }
    }
    #[test]
    fn first_act_ordinary_pool_excludes_passive_and_fodder_types() {
        let removed=[4090,3070,3660,3661,4230,4080,4161,4200,4250];
        let pool:Vec<_>=POOLS.iter().filter(|e|e.act==1&&e.kind==NodeKind::Monster&&!e.extended).collect();
        assert_eq!(pool.len(),22);
        assert!(pool.iter().all(|e|!removed.contains(&e.model)));
        for model in [4311,3000,3080,3450,3650,4101,4210] {
            assert!(pool.iter().any(|e|e.model==model));
        }
        assert!(pool.iter().find(|e|e.model==4210).is_some_and(|e|e.retired),"hawks stay in the name table but are no longer drawn");
    }
    #[test]
    fn expanded_pools_deal_distinct_early_groups_and_shuffle_across_runs() {
        for (act,weak,elite) in [(1,22,21),(2,26,21),(3,22,18)] {
            assert_eq!(POOLS.iter().filter(|e|e.act==act&&e.kind==NodeKind::Monster&&!e.extended).count(),weak);
            assert_eq!(POOLS.iter().filter(|e|e.act==act&&e.kind==NodeKind::Elite&&!e.extended).count(),elite);
            for seed in 0..100 {
                let groups:Vec<_>=(0..4).flat_map(|n|roster(NodeKind::Monster,seed,n,0,act)).collect();
                // 按实际弱怪池核对前四场的轮换。
                let available=field_pool().filter(|e|e.act==act&&e.kind==NodeKind::Monster&&selectable(e,false)).count();
                assert_eq!(groups.iter().map(|e|e.npc).collect::<std::collections::HashSet<_>>().len(),available.min(8));
                assert!(groups.iter().all(|e|!e.retired));
            }
            let sequences:std::collections::HashSet<_>=(0..100).map(|seed|(0..6).map(|n|choose(NodeKind::Monster,seed*100,n,act).model).collect::<Vec<_>>()).collect();
            assert!(sequences.len()>90);
        }
    }
    #[test]
    fn gaius_only_rolls_as_a_third_act_dlc_boss_with_a_valid_map_slot() {
        for party in [false,true] {for dlc in [false,true] {for act in 1..=3 {
            let found=(0..BOSSES.len()).find_map(|ordinal|
                boss_roster_with_dlc(NodeKind::Boss,17,ordinal,act,party,dlc).into_iter().find(|e|e.npc==950000332));
            assert_eq!(found.is_some(),act==3&&dlc);
            if let Some(enemy)=found {assert_eq!(map_entities(&[enemy]).unwrap().len(),1);}
        }}}
    }
    #[test]
    fn eligible_encounters_are_reachable_as_boss_and_elite() {
        assert_eq!(BOSSES.len(),172);
        assert_eq!(BOSSES.iter().map(|(id,_)|*id).collect::<std::collections::HashSet<_>>().len(),137);
        for act in 1..=3 {
            for kind in [NodeKind::Boss,NodeKind::Elite] {
                if act==1&&kind==NodeKind::Elite {continue;}
                let mut expected:std::collections::HashSet<_>=BOSSES.iter().filter(|(id,e)|encounter_act(e)==act&&boss_eligible(kind,e)&&encounter_allowed(kind,*id))
                    .filter(|(_,e)|kind!=NodeKind::Elite||e.npc!=950000154).map(|(_,e)|e.npc).collect();
                if expected.remove(&950000342){expected.extend([950000210,950000198]);}
                let actual:std::collections::HashSet<_>=(0..10000).flat_map(|seed|roster(kind,seed,0,11,act)).filter(|e|boss_npc(e.npc)).map(|e|e.npc-if kind==NodeKind::Elite {1}else{0}).collect();
                assert_eq!(actual,expected);
            }
            for seed in 0..100 {
                let group=roster(NodeKind::Boss,seed,0,11,act);
                assert!(group.iter().all(|e|!e.name.contains('\u{fffd}')));
                assert!(group.iter().enumerate().all(|(slot,e)|e.bar==0||slot<3));
                assert!(group.iter().any(|e|e.bar>0));
            }
        }
    }
    #[test]
    fn an_act_never_offers_the_same_enemy_as_boss_and_elite() {
        for act in 1..=3u8 {
            let mut bosses=std::collections::HashSet::new();let mut elites=std::collections::HashSet::new();
            for seed in 0..3000 {
                for e in roster(NodeKind::Boss,seed,0,11,act) {bosses.insert(e.name);}
                for e in roster(NodeKind::Elite,seed,0,11,act) {elites.insert(e.name);}
                for e in roster(NodeKind::Monster,seed,0,11,act) {elites.insert(e.name);}
            }
            let both:Vec<_>=bosses.intersection(&elites).collect();
            assert!(both.is_empty(),"act {act}: {both:?}");
            assert!(bosses.len()>=10,"act {act} keeps enough bosses: {}",bosses.len());
        }
    }
    #[test]
    fn only_godskins_and_configured_duals_can_spawn_two_bosses() {
        for act in 1..=3 {for seed in 0..500 {for ordinal in 0..24 {for party in [false,true] {
            let group=roster_in(NodeKind::Boss,seed,ordinal,11,act,party);
            // 第三幕可能是双王组合：两只不同的 Boss，各有自己的血条
            if group.len()==2&&group==godskin_duo() {
                assert_eq!(act,3);
                assert!(!party_only_group(&group));
                map_entities(&group).unwrap();
            }
            else if group.len()==2 {
                assert!(party,"dynamic dual bosses are multiplayer-only");
                assert_eq!(act,3);assert_ne!(group[0].npc,group[1].npc);
                assert!(DUAL_PAIRS.iter().any(|p|p.contains(&group[0].name)&&p.contains(&group[1].name)));
                if party {map_entities(&group).unwrap();}
            } else {
                assert_eq!(group.len(),1,"act={act}, seed={seed}: {group:?}");
                assert!(!party||DUAL_PAIRS.iter().all(|p|!p.contains(&group[0].name)||act!=3),"party pair members only appear together");
            }
            assert!(group.iter().all(|e|e.bar>0));
        }}}}
    }
    #[test]
    fn late_bosses_have_party_slots_and_stay_boss_fights_only() {
        let late:Vec<_>=BOSSES.iter().filter(|(_,e)|(950000306..=950000316).contains(&e.npc)).map(|(_,e)|(e.act,e.name)).collect();
        assert_eq!(late,vec![(2,"融泥骑士"),(2,"黄金河马"),(3,"“狂龙”贝勒"),(3,"约定之王拉塔恩"),(3,"“穿刺者”梅瑟莫"),(2,"“碎星”拉塔恩")]);
        for (act,name) in late {
            if name=="约定之王拉塔恩" {
                assert!(ending_boss_roster(erdtree_tower::ending::Ending::PromisedConsort,false).iter().any(|e|e.name==name));
                assert!(ending_boss_roster(erdtree_tower::ending::Ending::PromisedConsort,true).iter().any(|e|e.name==name));
                assert!((0..400).all(|seed|roster_in(NodeKind::Boss,seed,0,11,act,false).iter().all(|e|e.name!=name)));
            } else {
                assert!((0..4000).any(|seed|roster_in(NodeKind::Boss,seed,0,11,act,false).iter().any(|e|e.name==name)),"{name} is drawn as a boss");
                assert!((0..4000).any(|seed|roster_in(NodeKind::Boss,seed,0,11,act,true).iter().any(|e|e.name==name)),"{name} is drawn in multiplayer");
            }
            let enemy=BOSSES.iter().find(|(_,e)|e.name==name).unwrap().1;
            assert!(!enemy.solo);
            let ids=map_entities(&[enemy]).unwrap();assert_eq!(ids.len(),1);
            assert!(super::super::map_guards::entity(ids[0]).is_ok());
            for seed in 0..1500 {
                for kind in [NodeKind::Elite,NodeKind::Monster] {assert!(roster_in(kind,seed,seed as usize%24,11,act,false).iter().all(|e|e.name!=name),"{name} never appears as an elite");}
                map_entities(&roster_in(NodeKind::Boss,seed,0,11,act,true)).unwrap();
            }
        }
    }
    #[test]
    fn act_three_only_godskins_spawn_as_a_pair() {
        assert!(DUAL_PAIRS.is_empty());
        for party in [false,true] {
            let mut seen=std::collections::HashMap::new();
            for seed in 0..4000 {let group=roster_in(NodeKind::Boss,seed,0,11,3,party);*seen.entry(group.iter().map(|e|e.name).collect::<Vec<_>>()).or_insert(0)+=1;}
            assert!(seen.keys().all(|names|(names.len()==1||names==&["神皮使徒","神皮贵族"])&&!names.contains(&"“圣树骑士”罗蕾塔")));
            assert!(seen.contains_key(&vec!["“双月骑士”蕾拉娜"]));
            let options=seen.len() as i32;
            for count in seen.values() {assert!((*count-4000/options).abs()<4000/options/2,"boss drawn {count} times among {options} options");}
        }
    }
    #[test]
    fn great_wyrm_is_reserved_for_act_two_boss_rooms() {
        let (id,enemy)=BOSSES.iter().find(|(_,e)|e.act==3&&e.model==4911).unwrap();
        assert!(boss_eligible(NodeKind::Boss,enemy)&&encounter_allowed(NodeKind::Boss,*id));
        assert!(!encounter_allowed(NodeKind::Elite,*id));
        assert!((0..2000).any(|seed|roster(NodeKind::Boss,seed,0,11,2).iter().any(|e|e.model==4911)));
        for kind in [NodeKind::Monster,NodeKind::Elite] {for seed in 0..2000 {
            assert!(roster(kind,seed,0,11,3).iter().all(|e|e.model!=4911));
        }}
    }
    #[test]
    fn bell_bearing_hunter_is_excluded_from_boss_and_elite_encounters() {
        let astel=BOSSES.iter().find(|(_,e)|e.name=="艾斯缇").unwrap();
        for kind in [NodeKind::Boss,NodeKind::Elite] {assert!(!encounter_allowed(kind,astel.0));}
        for seed in 0..3000 {for party in [false,true] {assert!(roster_in(NodeKind::Boss,seed,0,11,2,party).iter().all(|e|e.name!="艾斯缇"));}}
        let hunters:Vec<_>=BOSSES.iter().filter(|(_,e)|e.name=="铃珠猎人").collect();
        assert!(!hunters.is_empty());
        for (id,_) in hunters {for kind in [NodeKind::Boss,NodeKind::Elite] {
            assert!(!encounter_allowed(kind,*id));
        }}
        for act in 1..=3 {for kind in [NodeKind::Monster,NodeKind::Elite,NodeKind::Boss] {
            for ordinal in 0..300 {assert!(roster(kind,42,ordinal,11,act).iter().all(|e|e.name!="铃珠猎人"));}
        }}
    }
    #[test]
    fn live_pool_counts_by_act_and_tier() {
        for act in 1..=3 {
            let counts=[1,2,3].map(|tier|debug_pool().iter().filter(|e|e.act==act&&debug_tier(e)==tier).count());
            let bosses=BOSSES.iter().filter(|(_,e)|encounter_act(e)==act&&boss_eligible(NodeKind::Boss,e)).map(|(group,_)|group).collect::<std::collections::HashSet<_>>().len();
            println!("Act {act}: {counts:?} bosses={bosses}");
            assert_eq!(counts[0],field_pool().filter(|e|e.act==act&&e.kind==NodeKind::Monster).count());
            for party in [false,true] {
                let drawn:std::collections::HashSet<_>=(0..300).flat_map(|i|[choose_strong(0,i,act,party),choose_elite(0,i,act,party)]).map(|e|e.npc).collect();
                let expected=debug_pool().iter().filter(|e|e.act==act&&e.kind==NodeKind::Elite&&selectable(e,party)).map(|e|e.npc).collect();
                assert_eq!(drawn,expected);
            }
        }
    }
    #[test]
    fn codex_matches_reachable_boss_rooms_in_both_modes() {
        for dlc in [false,true] {
            let counts=[1u8,2,3].map(|act|boss_options(NodeKind::Boss,act,false,dlc).len());
            assert!(counts.iter().all(|&c|c>0));
            let entries=codex_bosses(dlc);
            let act4_expected=nightlord_candidates(false).len()+usize::from(dlc);
            assert_eq!(entries.iter().filter(|e|e.0<=3).count(),counts.iter().sum::<usize>());
            assert_eq!(entries.iter().filter(|e|e.0==4).count(),act4_expected);
            assert_eq!(entries.len(),counts.iter().sum::<usize>()+act4_expected);
            for party in [false,true] {
                for (i,&count) in counts.iter().enumerate() {
                    let act=i as u8+1;
                    let mut actual=(0..count).map(|ordinal|{
                        let group=boss_roster_with_dlc(NodeKind::Boss,19,ordinal,act,party,dlc);
                        (group[0].name,debug_group_name(&group))
                    }).collect::<Vec<_>>();
                    let mut shown=entries.iter().filter(|e|e.0==act).map(|e|(e.1,e.2.clone())).collect::<Vec<_>>();
                    actual.sort();shown.sort();
                    assert_eq!(shown,actual);
                }
            }
        }
    }
    #[test]
    fn curated_boss_indices_match_every_draw_with_and_without_dlc() {
        let lists:[&[i32];3]=[&[16,34,39,47,55,56,94,140,141,168],
            &[96,100,111,114,143,153,154,158,164,165,167],
            &[98,144,145,146,147,148,149,150,151,152,155,157,160,166,171]];
        for (i,list) in lists.iter().enumerate(){for dlc in [false,true]{for party in [false,true]{
            let expected:std::collections::BTreeSet<_>=list.iter().copied().filter(|&n|dlc||!BOSSES[n as usize].1.dlc).collect();
            let found=(0..expected.len()).map(|n|{
                let group=boss_roster_with_dlc(NodeKind::Boss,19,n,(i+1) as u8,party,dlc);
                map_entities(&group).unwrap();if group.len()==2 {assert_eq!(group,godskin_duo());171}else{(group[0].npc-950000000)/2}
            }).collect();
            assert_eq!(expected,found);
        }}}
    }
    #[test]
    fn boss_preview_matches_spawn_and_stays_stable_after_victory() {
        for act in 1..=3 {for seed in 0..100 {
            let mut run=erdtree_tower::Run::new(seed,erdtree_tower::Class::Samurai);
            run.act=act;
            let id=run.nodes.iter().position(|n|n.kind==NodeKind::Boss).unwrap();
            let expected=roster(NodeKind::Boss,seed,0,11,act);
            assert_eq!(node_roster(&run,id),expected);
            run.visited.push(0);
            assert_eq!(node_roster(&run,id),expected);
            run.visited.push(id);
            assert_eq!(node_roster(&run,id),expected);
        }}
    }
    #[test]
    fn native_resistance_elites_are_reachable_in_each_act() {
        for (act, model) in [(1,3800),(2,4470),(3,4770)] {
            let count=POOLS.iter().filter(|e|e.act==act&&e.kind==NodeKind::Elite).count();
            assert!((0..count*100).any(|seed|roster(NodeKind::Elite,seed as u64,0,0,act)[0].model==model));
        }
    }
    #[test]
    fn first_act_boss_varies_across_runs_but_retry_is_stable() {
        let picks:std::collections::HashSet<_>=(0..100).map(|seed|{
            let first=roster(NodeKind::Boss,seed,5,11,1);
            assert_eq!(first,roster(NodeKind::Boss,seed,5,11,1));
            assert!((1..=12).contains(&first.len()));first[0].model
        }).collect();
        assert!(picks.len()>=4);
    }
    #[test]
    fn enemies_face_player_using_native_negative_z_forward() {
        for target in [[0.0,0.0,-10.0],[10.0,0.0,0.0],[-5.0,0.0,8.0]] {
            for count in 1..=4 {for i in 0..count {
                let from=placement(i,count);let yaw=facing(from,target);
                let dx=target[0]-from[0];let dz=target[2]-from[2];let length=dx.hypot(dz);
                assert!((-yaw.sin()-dx/length).abs()<0.0001);
                assert!((-yaw.cos()-dz/length).abs()<0.0001);
            }}
        }
    }
    #[test]
    fn group_requires_every_kill_and_never_rewards_missing_enemies() {
        use erdtree_tower::encounter::Outcome::*;
        assert_eq!(group_outcome(&[Victory, Waiting],false),Waiting);
        assert_eq!(group_outcome(&[Victory, LostEntity],false),LostEntity);
        assert_eq!(group_outcome(&[Victory, SpawnTimedOut],false),SpawnTimedOut);
        assert_eq!(group_outcome(&[Victory, Victory],false),Victory);
        assert_eq!(group_outcome(&[Victory, Victory],true),PlayerDied);
        assert_eq!(group_outcome(&[],false),Waiting);
    }
    #[test]
    fn late_floors_add_strong_enemies_and_groups_stay_bounded() {
        for act in 1..=3 {for seed in 0..100 {
            for kind in [NodeKind::Monster, NodeKind::Elite] {
                let mut last_budget = 0;
                for layer in 0..12 {
                    let group = roster(kind, seed, 3, layer,act);
                    assert!((1..=if kind==NodeKind::Elite {12}else{4}).contains(&group.len()));
                    let uncapped=roster_group(kind,seed,3,layer,act,party());
                    if kind==NodeKind::Monster {
                        let mut actual:Vec<_>=group.iter().map(|e|e.npc).collect();actual.sort();
                        let mut expected:Vec<_>=uncapped.iter().map(|e|e.npc).collect();expected.sort();
                        assert_eq!(actual,expected,"wave ordering must not change enemy selection");
                    } else {assert_eq!(group,uncapped);}
                    let budget: usize = uncapped.iter().map(|e| if e.kind==NodeKind::Elite {3} else {1}).sum();
                    assert!(budget >= last_budget);
                    last_budget = budget;
                    assert_eq!(group, roster(kind, seed, 3, layer,act));
                    assert!(group.iter().all(|e|e.act==act));
                }
            }
        }
        }
        assert_eq!(roster(NodeKind::Monster, 1, 0, 0,1).len(), 2);
        assert!(roster(NodeKind::Monster, 1, 0, 8,1).iter().any(|e| e.kind==NodeKind::Elite));
        for count in 1..=4 {
            let positions: Vec<_> = (0..count).map(|i| placement(i, count)).collect();
            assert!(positions.iter().all(|p| p[0].hypot(p[2]) < 3.0));
            for i in 0..count { for j in i+1..count {
                assert!((positions[i][0]-positions[j][0]).hypot(positions[i][2]-positions[j][2]) > 3.0);
            } }
        }
    }
    #[test]
    fn pool_rotates_without_adjacent_duplicates_and_is_reproducible() {
        for act in 1..=3 {for kind in [NodeKind::Monster, NodeKind::Elite,NodeKind::Boss] {
            let count = field_pool().filter(|e|e.act==act&&e.kind==kind&&selectable(e,party())&&(kind!=NodeKind::Elite||!ordinary_strong(e))).count();
            assert!(count>0);
            let picks: Vec<_> = (0..count).map(|n| choose(kind, 42, n,act)).collect();
            for (i, pick) in picks.iter().enumerate() {
                assert_eq!(*pick, choose(kind, 42, i,act));
                assert!(!picks[..i].contains(pick));
                assert_eq!(pick.npc/10000, 90000 + pick.model,"pool rows come from the model's own parameter rows");
                if !pick.extended {assert_eq!(pick.npc, 900000000 + pick.model * 10000);}
            }
        }}
        // 同一幕里一个参数行只出现一次；同一模型只有扩充怪池的变体可以有多条
        let mut rows=std::collections::HashSet::new();
        assert!(POOLS.iter().all(|e|rows.insert((e.act,e.npc))));
        let mut models=std::collections::HashSet::new();
        assert!(POOLS.iter().filter(|e|e.npc==900000000+e.model*10000).all(|e|models.insert((e.act,e.model))));
    }
    #[test]
    fn dlc_enemies_reach_multiplayer_and_keep_existing_name_and_entity_ids() {
        let dlc:Vec<_>=POOLS.iter().filter(|e|e.dlc&&!e.extended).collect();
        assert_eq!(dlc.len(),20);
        assert!(dlc.iter().all(|e|e.model>=5000&&!boss_npc(e.npc)&&bar_rank(e)>=2&&role(e)!=erdtree_tower::encounter::Role::Boss));
        // 名称编号：DLC 敌人排在已有名称之后
        let first_dlc=POOL_NAMES.iter().position(|n|dlc.iter().any(|e|e.name==*n)).unwrap();
        assert!(POOL_NAMES[first_dlc..first_dlc+dlc.len()].iter().all(|n|dlc.iter().any(|e|e.name==*n)));
        let first_preview=PREVIEW_NAMES.iter().position(|n|dlc.iter().any(|e|e.name==*n)).unwrap();
        assert_eq!(first_preview,legacy_previews().len()-dlc.len()-46);
        // 联机实体只包含地图里摆放过的敌人
        assert_eq!(MAP_ENTITIES.iter().filter(|(spec,_)|spec.dlc&&!spec.extended&&!boss_npc(spec.npc)).map(|(_,ids)|ids.len()).sum::<usize>(),81);
        for act in 1..=3 {for seed in 0..200 {for kind in [NodeKind::Monster,NodeKind::Elite] {
            assert!(roster_in(kind,seed,0,11,act,true).iter().all(|e|!e.retired));
        }}}
        let solo:std::collections::HashSet<_>=(1..=3).flat_map(|act|(0..400).flat_map(move|seed|[NodeKind::Monster,NodeKind::Elite].into_iter().flat_map(move|kind|roster_in(kind,seed,0,11,act,false)))).filter(|e|e.dlc&&!e.extended).map(|e|e.model).collect();
        assert_eq!(solo,dlc.iter().filter(|e|!e.retired).map(|e|e.model).collect(),"every active DLC enemy is reachable solo");
        let party:std::collections::HashSet<_>=(1..=3).flat_map(|act|(0..400).flat_map(move|seed|[NodeKind::Monster,NodeKind::Elite].into_iter().flat_map(move|kind|roster_in(kind,seed,0,11,act,true)))).filter(|e|e.dlc&&!e.extended).map(|e|e.model).collect();
        assert_eq!(party,solo,"every DLC enemy must also be reachable in multiplayer");
        for act in 1..=3 {
            let old:Vec<_>=MAP_ENTITIES.iter().filter(|(e,_)|e.act==act&&!e.dlc&&!e.appended&&!(e.act==3&&e.npc==950000197)).flat_map(|(_,ids)|ids).copied().filter(|id|!(48030228..=48030252).contains(id)).collect();
            assert_eq!(old,(0..old.len()).map(|n|48000000+u32::from(act)*10000+n as u32).collect::<Vec<_>>());
        }
        let lines:Vec<_>=include_str!("../../scene-assets/party-dlc-slots.tsv").lines().collect();assert_eq!(lines.len(),80);
        for line in lines {
            let p:Vec<u32>=line.split('|').map(|s|s.parse().unwrap()).collect();
            let (enemy,ids)=MAP_ENTITIES.iter().find(|(e,_)|e.act as u32==p[0]&&e.npc as u32==p[1]).unwrap();
            assert!(enemy.dlc);assert_eq!(enemy.model as u32,p[2]);assert_eq!(enemy.think,p[3]);assert_eq!(ids[p[4] as usize],p[5]);assert_eq!(super::super::map_guards::entity(p[5]).unwrap(),p[6]);
        }
    }
    #[test]
    fn act_two_excludes_fallingstar_beast() {
        let (id,beast)=BOSSES.iter().find(|(_,e)|e.name=="坠星兽物").unwrap();
        assert_eq!(beast.act,2);
        for kind in [NodeKind::Elite,NodeKind::Boss] {assert!(!encounter_allowed(kind,*id));}
        for party in [false,true] {for seed in 0..100 {for kind in [NodeKind::Monster,NodeKind::Elite,NodeKind::Boss] {
            assert!(roster_in(kind,seed,seed as usize%40,11,2,party).iter().all(|e|e.name!="坠星兽物"));
        }}}
    }
    #[test]
    fn full_grown_fallingstar_is_only_an_act_three_boss() {
        let mut seen=false;
        for party in [false,true] {for act in 1..=3 {for kind in [NodeKind::Monster,NodeKind::Elite,NodeKind::Boss] {for seed in 0..1000 {
            let group=roster_in(kind,seed,0,11,act,party);
            for e in &group {
                if e.npc==950000196||e.npc==950000197 {
                    assert_eq!((act,kind,e.act,e.npc),(3,NodeKind::Boss,3,950000196));
                    if party {assert!(map_entities(&group).is_ok());}seen=true;
                }
                assert!(!matches!(e.npc,950000146|950000147));
            }
        }}}}
        assert!(seen);
    }
    #[test]
    fn endless_acts_roll_from_acts_one_to_three_with_valid_entities() {
        let mut seen_acts=std::collections::BTreeSet::new();
        for party in [false,true] {
            for act in 4..=10u8 {
                for kind in [NodeKind::Monster,NodeKind::Elite,NodeKind::Boss] {
                    for seed in 0..24u64 {
                        let group=roster_in(kind,seed,seed as usize%8,6,act,party);
                        assert!(!group.is_empty());
                        assert!(group.iter().all(|e|(1..=3).contains(&e.act)));
                        seen_acts.insert(group[0].act);
                        if party {assert!(map_entities(&group).is_ok(),"act={act} kind={kind:?} seed={seed}");}
                    }
                }
                let ev=event_roster_in(100+u64::from(act),act as usize,5,act,false,party);
                assert!(!ev.is_empty());
                assert!(ev.iter().all(|e|(1..=3).contains(&e.act)));
                if party {assert!(map_entities(&ev).is_ok());}
            }
        }
        assert_eq!(seen_acts,[1,2,3].into_iter().collect());
    }
}

#[test]
fn erte_is_debug_only_and_preserves_all_regular_encounters() {
    let mut models=ERTE.iter().map(|e|e.model).collect::<Vec<_>>();
    models.sort_unstable();
    assert_eq!(models,[4901,7500,7511,7520,7521,7530,7561,7580,7600,7610,7620,7650,7651,7660,8132]);
    for e in ERTE.iter() {
        assert!(e.solo && e.think>1 && e.npc/10000==e.model);
        assert!(!POOLS.iter().chain(BOSSES.iter().map(|v|&v.1)).any(|o|o.model==e.model));
        assert!(!debug_encounters().iter().flatten().any(|o|o.model==e.model));
        assert!(boss_test_allowed(&[*e],true,true).is_err());
        let name=bar_text(e).unwrap();
        assert_eq!(name,ERTE_NAME_FIRST+e.model);
        assert!(!erdtree_tower::boss_affixes::bar_name_range().contains(&name));
        assert!(!erdtree_tower::boss_affixes::is_pool_bar_name(name));
        assert!(erte_matches(e,&format!("c{}",e.model)));
    }
    assert!(ERTE.iter().any(|e|erte_matches(e,"夜王")&&erte_matches(e,"heolstor")&&erte_matches(e,"75802010")));
    assert!(ERTE.iter().all(|e|e.npc!=75200099));
}

#[test]
fn erte_debug_assets_are_complete() {
    let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../scene-assets");
    for e in ERTE.iter() {
        for file in ["chr/c#.chrbnd.dcx","chr/c#.behbnd.dcx","chr/c#.anibnd.dcx",
                     "chr/c#_h.texbnd.dcx","chr/c#_l.texbnd.dcx","action/script/c#.hks"] {
            let path=root.join(file.replace('#',&e.model.to_string()));
            assert!(path.is_file(),"{}",path.display());
        }
        if e.model!=8132 {
            let family=match e.model {7521=>7520,other=>other/10*10};
            assert!(root.join(format!("script/{family}00_battle.luabnd.dcx")).is_file());
            assert!(root.join(format!("sfx/sfxbnd_c{family}.ffxbnd.dcx")).is_file());
        }
    }
}
