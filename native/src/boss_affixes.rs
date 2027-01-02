use std::time::{Duration,Instant};
use eldenring::cs::{ChrInsExt,FieldInsHandle,SoloParamRepository,SpEffectParam,WorldChrMan};
use fromsoftware_shared::FromStatic;
use erdtree_tower::boss_affixes::Affix;
mod labels;
pub(crate) use labels::label as extra_bar_label;
pub const FIRST:i32=9620000;
/// 腐败的：Boss 每次打中玩家给玩家挂一次：原版“NPC：猩红腐败”（21001，每次积累 20，积满后照常发作、持续扣血）的复制，
/// 只打开了“作用于自身”。21001 本身不能作用于自身，直接挂给玩家会被游戏忽略（腐败条不涨）；更早自建的 FIRST+41 只有积累值、积满不发作
const ROT_BUILDUP:i32=FIRST+42;const ENVY:i32=FIRST+70;const PRIDE:i32=FIRST+80;const SHIELD:i32=FIRST+90;pub(crate) const REBORN:i32=FIRST+95;
/// 迅猛、荆棘的常驻光效，吸血回血时的闪光
const SWIFT:i32=FIRST+50;const THORNED:i32=FIRST+60;const LEECH_FLASH:i32=FIRST+65;
/// 命定之死的：Boss 生命上限 -20% 与红黑火光效；弱档（29520+6850）与强档（29521+29515）
const DD_AURA:i32=FIRST+110;const DD_WEAK_CAP:i32=FIRST+111;const DD_WEAK_DOT:i32=FIRST+112;
const DD_STRONG_CAP:i32=FIRST+113;const DD_STRONG_DOT:i32=FIRST+114;
const EFFECTS:[i32;18]=[FIRST,FIRST+10,FIRST+20,FIRST+30,FIRST+40,ROT_BUILDUP,ENVY,PRIDE,SHIELD,REBORN,SWIFT,THORNED,LEECH_FLASH,DD_AURA,DD_WEAK_CAP,DD_WEAK_DOT,DD_STRONG_CAP,DD_STRONG_DOT];
/// 苦难律法「词条强化」用的强化版效果：坚毅、铁壁、狂暴、再生、嫉妒、傲慢（各自的编号 +1）
const EMPOWERED:[i32;6]=[FIRST+1,FIRST+11,FIRST+21,FIRST+31,ENVY+1,PRIDE+1];
/// 由运行时计算的词条数值；词条强化时换成 STRONG
struct Tuning {
    /// 腐败的：每次打中积累几次（每次 20）
    rot_per_hit:u8,
    /// 吸血：每次打中玩家回复最大生命的千分比；荆棘：反弹受到伤害的百分比
    leech_permille:i64,thorn_percent:i64,
    /// 迅猛：动作播放速度倍率（出招、收招、移动都更快）
    swift_speed:f32,
    /// 黄金律法：护盾间隔（秒）；不屈：回复到最大生命的百分比；傲慢：多久没挨打后触发（秒）
    shield_every:u64,reborn_percent:i64,proud_after:u64,
}
const NORMAL:Tuning=Tuning{rot_per_hit:1,leech_permille:10,thorn_percent:8,swift_speed:1.1,shield_every:25,reborn_percent:40,proud_after:5};
const STRONG:Tuning=Tuning{rot_per_hit:2,leech_permille:15,thorn_percent:12,swift_speed:1.3,shield_every:25,reborn_percent:60,proud_after:4};
/// 荆棘：一次反弹最多扣这么多生命（同一帧打出的伤害合算一次）
const THORN_CAP:i64=100;
/// 荆棘：远程（法术、祷告、弓箭、投掷物等弹体）打出的伤害按这个百分比反弹（近战的一半）
const THORN_RANGED_PERCENT:i64=50;
/// 最近这么久内落在 Boss 附近的自己的弹体，算这一下是远程打的
const THORN_BULLET_MEMORY:Duration=Duration::from_millis(700);
const THORN_BULLET_REACH:f32=10.0;
const BAR_MARKER:i32=FIRST+99;
/// text-update 为新增词条的组合也写好血条名称后加入的第二个标记
const BAR_MARKER_V2:i32=FIRST+98;
/// text-update 为之后追加的 Boss（名称序号 140 起）写好全部带词条名称后加入的第三个标记
const BAR_MARKER_V3:i32=FIRST+97;
const BAR_MARKER_V4:i32=FIRST+100;
const BAR_MARKER_V5:i32=FIRST+101;
const BAR_MARKER_V6:i32=FIRST+102;
const BAR_MARKER_V7:i32=FIRST+103;
static BAR_NAMES:std::sync::atomic::AtomicU8=std::sync::atomic::AtomicU8::new(0);
#[test]
fn destined_death_titles_require_the_same_marker_as_the_builder() {
    assert!(include_str!("../../scene-builder/BossBarNames.cs").contains(&format!("BarMarkerV7={BAR_MARKER_V7}")));
    for combo in erdtree_tower::boss_affixes::combos().iter().filter(|c|c.contains(&Affix::DestinedDeath)) {
        for i in 0..super::enemies::boss_name_count() as i32 {
            let base=super::enemies::BOSS_NAME_FIRST;
            assert!(erdtree_tower::boss_affixes::bar_name(combo,base+i,base).is_some());
        }
        for i in 0..super::enemies::pool_name_count() as i32 {
            let base=super::enemies::POOL_NAME_FIRST;
            assert!(erdtree_tower::boss_affixes::pool_bar_name(combo,base+i,base).is_some());
        }
    }
}

/// 名称资源版本：1 最早组合，2 扩展组合，3 追加 Boss，4 精英，5 适应，6 预算调整新增组合（260..），7 命定之死的
fn bar_names_version()->u8 {
    let known=BAR_NAMES.load(std::sync::atomic::Ordering::Relaxed);
    if known==7 {return 7;}
    let version=unsafe {SoloParamRepository::instance()}.map_or(0,|p|if p.get::<SpEffectParam>(BAR_MARKER_V7 as u32).is_some(){7}
        else if p.get::<SpEffectParam>(BAR_MARKER_V6 as u32).is_some(){6}
        else if p.get::<SpEffectParam>(BAR_MARKER_V5 as u32).is_some(){5}
        else if p.get::<SpEffectParam>(BAR_MARKER_V4 as u32).is_some(){4}
        else if p.get::<SpEffectParam>(BAR_MARKER_V3 as u32).is_some(){3}
        else if p.get::<SpEffectParam>(BAR_MARKER_V2 as u32).is_some(){2}else if p.get::<SpEffectParam>(BAR_MARKER as u32).is_some(){1}else{0});
    BAR_NAMES.store(version,std::sync::atomic::Ordering::Relaxed);version
}
/// 调试菜单的“血条颜色标签测试”：打开后主 Boss 血条显示 text-update 写入的测试文字（带 <font color> 标签），
/// 用来确认游戏的血条是否支持颜色标签
pub const BAR_TAG_TEST_NAME:i32=9799999;
static BAR_TAG_TEST:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
pub fn bar_tag_test()->bool {BAR_TAG_TEST.load(std::sync::atomic::Ordering::Relaxed)}
pub fn set_bar_tag_test(on:bool) {BAR_TAG_TEST.store(on,std::sync::atomic::Ordering::Relaxed);super::log(format!("Boss bar color tag test: {on}"));}
/// text-update 写入带词条的血条名称时，同时在 regulation 中加入标记行；没有标记（或新组合还没生成名称）就沿用原名，避免名称缺失
pub fn bar_name(affixes:&[Affix],name:i32)->i32 {
    if let Some(id)=super::tarnished_foes::affixed(name,affixes) {return id;}
    if bar_tag_test() {return BAR_TAG_TEST_NAME;}
    if let Some(id)=labels::affixed(name,affixes) {return id;}
    if affixes.is_empty() {return name;}
    let version=bar_names_version();
    if affixes.contains(&Affix::Adaptive)&&version<5 {return name;}
    if affixes.contains(&Affix::DestinedDeath)&&version<7 {return name;}
    let index=erdtree_tower::boss_affixes::combos().iter().position(|c|c==affixes);
    if index.is_some_and(|i|i>=erdtree_tower::boss_affixes::PRE_COST_V6_COMBOS)&&version<6 {return name;}
    let late=name-super::enemies::BOSS_NAME_FIRST>=erdtree_tower::boss_affixes::LATE_BOSS_FIRST;
    let covered=if late {version>=3}else{match version {2..=7=>true,1=>index.is_some_and(|i|i<erdtree_tower::boss_affixes::legacy_combos()),_=>false}};
    if !covered {return name;}
    erdtree_tower::boss_affixes::bar_name(affixes,name,super::enemies::BOSS_NAME_FIRST).unwrap_or(name)
}
pub fn elite_bar_name(affixes:&[Affix],name:i32)->i32 {
    if let Some(id)=super::tarnished_foes::affixed(name,affixes) {return id;}
    if let Some(id)=labels::affixed(name,affixes) {return id;}
    let version=bar_names_version();
    if affixes.is_empty()||version<4 {return name;}
    if affixes.contains(&Affix::Adaptive)&&version<5 {return name;}
    if affixes.contains(&Affix::DestinedDeath)&&version<7 {return name;}
    let index=erdtree_tower::boss_affixes::combos().iter().position(|c|c==affixes);
    if index.is_some_and(|i|i>=erdtree_tower::boss_affixes::PRE_COST_V6_COMBOS)&&version<6 {return name;}
    erdtree_tower::boss_affixes::pool_bar_name(affixes,name,super::enemies::POOL_NAME_FIRST)
        .or_else(||erdtree_tower::boss_affixes::bar_name(affixes,name,super::enemies::BOSS_NAME_FIRST)).unwrap_or(name)
}
/// 整场挂着的效果；强化版的编号是原编号 +1
fn resident(affix:Affix,empowered:bool)->Option<i32> {
    let strong=i32::from(empowered);
    match affix {Affix::Stalwart=>Some(FIRST+strong),Affix::Bulwark=>Some(FIRST+10+strong),Affix::Frenzied=>Some(FIRST+20+strong),
        Affix::Rot=>Some(FIRST+40),Affix::Swift=>Some(SWIFT),Affix::Thorned=>Some(THORNED),Affix::DestinedDeath=>Some(DD_AURA),_=>None}
}
fn regeneration_effect(empowered:bool,authority:bool,quiet:Duration)->Option<i32> {
    (authority&&quiet>=Duration::from_secs(3)).then_some(FIRST+30+i32::from(empowered))
}
#[test]
fn regeneration_waits_three_seconds_and_only_the_authority_heals() {
    for empowered in [false,true] {
        assert_eq!(resident(Affix::Regenerating,empowered),None);
        for ms in [0,1000,2999] {assert_eq!(regeneration_effect(empowered,true,Duration::from_millis(ms)),None);}
        assert_eq!(regeneration_effect(empowered,true,Duration::from_secs(3)),Some(FIRST+30+i32::from(empowered)));
        assert_eq!(regeneration_effect(empowered,false,Duration::from_secs(60)),None);
        let start=Instant::now();let next_hit=start+Duration::from_secs(2);
        assert_eq!(regeneration_effect(empowered,true,(start+Duration::from_secs(4)).duration_since(next_hit)),None);
    }
}
pub fn validate(empowered:bool)->Result<(),String> {
    let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"Boss 词条参数未加载")?;
    if EFFECTS.iter().chain(EMPOWERED.iter().filter(|_|empowered)).any(|id|params.get::<SpEffectParam>(*id as u32).is_none()){return Err("缺少 Boss 词条参数，请使用完整启动包".into());}Ok(())
}
struct Foe {handle:FieldInsHandle,hp:i32,hurt:Instant,proud:bool,reborn:bool}
/// 联机：各端记录本机玩家的实际受击，房主按新增命中结算对应 Boss 的吸血。
#[derive(Default)]
pub struct Fight {key:Option<(u64,u8,usize)>,affixes:Vec<Affix>,custom_affix:Option<erdtree_tower::plugin_api::CustomBossAffixDef>,empowered:bool,foes:Vec<Foe>,flasks:Option<u8>,shield_at:Option<Instant>,shield_until:Option<Instant>,rot_at:Option<Instant>,dd_at:Option<Instant>,missing:bool,reported_death_lock:bool,
    roll_rules:(bool,u8,u8),
    leech:super::leech::Tracker,leech_deltas:erdtree_tower::leech::Deltas,rot_deltas:erdtree_tower::leech::Deltas,dd_deltas:erdtree_tower::leech::Deltas,drinks:erdtree_tower::party_law::DrinkDeltas,
    /// 荆棘：最近的自己（与自己召唤物）弹体的位置，用来判断伤害是不是远程打的
    bullets:super::embers::BulletHistory<[f32;3],256>,adaptation:super::adaptation::Tracker}
#[test]
fn reuse_bar_roll_only_for_the_same_encounter_and_rules() {
    use erdtree_tower::{Run,Class,NodeKind,boss_affixes::roll};
    use std::borrow::Cow;
    let mut run=Run::new(42,Class::Samurai);
    run.boss_affixes=true;
    let id=run.nodes.iter().position(|n|n.kind==NodeKind::Boss).unwrap();
    let mut fight=Fight::default();
    assert!(matches!(fight.bar_affixes(&run,id),Cow::Owned(_)));
    assert!(fight.begin(&run,id,false));
    assert!(!fight.begin(&run,id,false));
    assert!(matches!(fight.bar_affixes(&run,id),Cow::Borrowed(_)));
    assert_eq!(fight.bar_affixes(&run,id).as_ref(),roll(&run,id));
    for field in 0..6 {
        let mut changed=run.clone();
        let mut node=id;
        match field {
            0=>changed.seed+=1,
            1=>changed.act+=1,
            2=>node+=1,
            3=>changed.boss_affixes=false,
            4=>changed.boss_affix_rules=0,
            _=>changed.nodes[id].kind=NodeKind::Elite,
        }
        let result=fight.bar_affixes(&changed,node);
        assert!(matches!(result,Cow::Owned(_)));
        assert_eq!(result.as_ref(),roll(&changed,node));
    }
}
/// 一次伤害的反弹量：远程减半
fn thorn_reflect(damage:i64,percent:i64,ranged:bool)->i64 {
    let full=damage*percent/100;
    if ranged {full*THORN_RANGED_PERCENT/100}else{full}
}
impl Fight {
    fn rules(run:&erdtree_tower::Run,id:usize)->(bool,u8,u8) {
        (run.boss_affixes,run.boss_affix_rules,erdtree_tower::boss_affixes::node_budget(run,id))
    }
    pub fn bar_affixes(&self,run:&erdtree_tower::Run,id:usize)->std::borrow::Cow<'_,[Affix]> {
        if self.key==Some((run.seed,run.act,id))&&self.roll_rules==Self::rules(run,id) {
            std::borrow::Cow::Borrowed(&self.affixes)
        }else{
            std::borrow::Cow::Owned(erdtree_tower::boss_affixes::roll(run,id))
        }
    }
    /// empowered：苦难律法「词条强化」
    pub fn begin(&mut self,run:&erdtree_tower::Run,id:usize,empowered:bool)->bool {
        let key=(run.seed,run.act,id);
        if self.key==Some(key){return false;}
        let affixes=erdtree_tower::boss_affixes::roll(run,id);
        let custom_affix=super::plugin_host::pick_boss_affix(key);
        if !affixes.is_empty()||custom_affix.is_some(){
            let extra=custom_affix.as_ref().map_or(String::new(),|c|format!(" +custom={}",c.id));
            super::log(format!("BOSS_AFFIX node={} act={} affixes={}{}{extra}",key.2,key.1,erdtree_tower::boss_affixes::title(&affixes),if empowered{" (empowered)"}else{""}));
        }
        *self=Self{key:Some(key),affixes,roll_rules:Self::rules(run,id),custom_affix,empowered,..Default::default()};
        true
    }
    fn tuning(&self)->&'static Tuning {if self.empowered {&STRONG}else{&NORMAL}}
    pub fn affixes(&self)->&[Affix] {&self.affixes}
    pub fn title(&self)->Option<String> {
        let base=(!self.affixes.is_empty()).then(||erdtree_tower::boss_affixes::title(&self.affixes));
        match (base,self.custom_affix.as_ref()) {
            (Some(b),Some(c))=>Some(format!("{b} · {}",c.title)),
            (Some(b),None)=>Some(b),
            (None,Some(c))=>Some(c.title.clone()),
            (None,None)=>None,
        }
    }
    /// 屏幕上方的护盾提示：(文字, 是否为预警)。展开前 2 秒预警，展开中倒计时
    pub fn alert(&self)->Option<(String,bool)> {
        if !self.affixes.contains(&Affix::Golden) {return None;}
        let now=Instant::now();
        if let Some(until)=self.shield_until.filter(|until|now<*until) {
            return Some((format!("黄金护盾展开中 · 受到的伤害 -60% · 剩 {} 秒",until.duration_since(now).as_secs()+1),false));
        }
        self.shield_at.filter(|at|*at>now&&at.duration_since(now)<=Duration::from_secs(2)).map(|_|("黄金护盾即将展开".to_owned(),true))
    }
    /// authority：房主或单人（只有它改 Boss 的状态）；party：联机（荆棘只按自己与自己召唤物的伤害反弹）；team：联机时全队的喝药次数
    pub fn tick(&mut self,world:&mut WorldChrMan,handles:&[FieldInsHandle],authority:bool,party:bool,flasks:Option<u8>,team:Option<&[(u64,u64)]>,hits:&[(u64,erdtree_tower::leech::Hits)]) {
        // Training can spawn the Dreglord without any affixes.
        for handle in handles {
            let Some(chr)=world.chr_ins_by_handle_mut(handle) else{continue};
            if chr.npc_param_id!=76100010 || chr.modules.data.hp<=0 || chr.chr_flags1c5.death_flag(){continue;}
            if chr.special_effect.entries().any(|e|e.param_id==60500)
                && unsafe {SoloParamRepository::instance()}.is_ok_and(|p|p.get::<SpEffectParam>(60500).is_some_and(|r|r.state_info()==143)) {
                chr.remove_speffect(60500);
                if !self.reported_death_lock {
                    let (hp,max)=(chr.modules.data.hp,chr.modules.data.max_hp);
                    super::log(format!("BOSS_DEATH_LOCK npc=76100010 removed=60500 hp={hp}/{max} authority={authority}"));
                    self.reported_death_lock=true;
                }
            }
        }
        if self.affixes.is_empty()&&self.custom_affix.is_none(){return;}
        if let Err(error)=validate(self.empowered){if !self.missing{super::log(error);self.missing=true;}return;}
        if self.affixes.contains(&Affix::Adaptive) {
            if !super::adaptation::ready()&&!self.missing {super::log("ADAPTATION unavailable: pre-HP interface failed to install");self.missing=true;}
            self.adaptation.sync(world,handles);
        }
        let mut leech_hits=Vec::new();
        let mut rot_hits=0u64;
        let mut dd_hits=0u64;
        if (self.affixes.contains(&Affix::Leeching)||self.affixes.contains(&Affix::Rot)||self.affixes.contains(&Affix::DestinedDeath))&&let Some(key)=self.key {
            self.leech.sync(world,key,handles);
            if self.affixes.contains(&Affix::Leeching)&&authority {
                if let Some(local)=super::leech::report() {leech_hits.extend(self.leech_deltas.take(key,0,&local));}
                for (player,report) in hits {leech_hits.extend(self.leech_deltas.take(key,*player,report));}
            }
            if self.affixes.contains(&Affix::Rot)&&let Some(local)=super::leech::report() {
                rot_hits=self.rot_deltas.take(key,0,&local).into_iter().fold(0u64,|n,(_,c)|n.saturating_add(c));
            }
            if self.affixes.contains(&Affix::DestinedDeath)&&let Some(local)=super::leech::report() {
                dd_hits=self.dd_deltas.take(key,0,&local).into_iter().fold(0u64,|n,(_,c)|n.saturating_add(c));
            }
        }
        let now=Instant::now();let tuning=self.tuning();
        let (pride,envy)=if self.empowered {(PRIDE+1,ENVY+1)}else{(PRIDE,ENVY)};
        let drank=team.map_or_else(||u64::from(matches!((self.flasks,flasks),(Some(before),Some(after)) if after<before)),|counts|self.drinks.take(counts));self.flasks=flasks;
        // 护盾：房主按时机展开；成员看到 Boss 身上出现护盾效果时开始 5 秒倒计时（提示用）
        let golden=self.affixes.contains(&Affix::Golden);
        let shield=authority&&golden&&match self.shield_at {Some(at)=>now>=at,None=>{self.shield_at=Some(now+Duration::from_secs(tuning.shield_every));false}};
        if shield {self.shield_at=Some(now+Duration::from_secs(tuning.shield_every));self.shield_until=Some(now+Duration::from_secs(5));}
        if !authority&&golden&&self.shield_until.is_none_or(|until|now>=until)
            &&handles.iter().filter_map(|h|world.chr_ins_by_handle(h)).any(|c|c.special_effect.entries().any(|e|e.param_id==SHIELD)) {
            self.shield_until=Some(now+Duration::from_secs(5));
        }
        let mut reflected=0i64;
        let thorned=self.affixes.contains(&Affix::Thorned);
        let player=world.main_player.as_ref().map(|p|p.chr_ins.field_ins_handle);
        let spirits=if thorned {super::spirits::local_handles(world)} else {Vec::new()};
        let own=|h:&FieldInsHandle|player==Some(*h)||spirits.contains(h);
        if thorned {
            self.bullets.expire(now,THORN_BULLET_MEMORY);
            if let Ok(manager)=unsafe {eldenring::cs::CSBulletManager::instance()} {
                for bullet in manager.bullets().filter(|b|own(&b.targeting_owner.owner_chr_handle)) {
                    let q=bullet.physics.position;self.bullets.push(now,[q.0,q.1,q.2]);
                }
            }
        }
        for handle in handles {
            let Some(chr)=world.chr_ins_by_handle_mut(handle) else{continue};
            if chr.modules.data.hp<=0||chr.chr_flags1c5.death_flag(){continue;}
            let index=match self.foes.iter().position(|f|f.handle==*handle) {
                Some(i)=>i,
                None=>{
                    if let Some(c)=&self.custom_affix && (c.hp_rate-1.0).abs()>0.001 && chr.modules.data.max_hp>0 {
                        let scaled=((chr.modules.data.max_hp as f64)*f64::from(c.hp_rate)).clamp(1.0,900_000.0) as i32;
                        chr.modules.data.max_hp=scaled;
                        chr.modules.data.hp=scaled;
                    }
                    self.foes.push(Foe{handle:*handle,hp:chr.modules.data.hp,hurt:now,proud:false,reborn:false});
                    self.foes.len()-1
                }
            };
            let foe=&mut self.foes[index];
            let (hp,max)=(chr.modules.data.hp,chr.modules.data.max_hp);
            // 荆棘：单人按 Boss 受到的伤害；联机只按自己与自己召唤物打的（看 last_hit_by），由各自在本机反弹给自己
            // 远程（附近刚有自己的弹体）打的反弹减半
            if hp<foe.hp&&thorned&&(!party||own(&chr.last_hit_by)) {
                let q=chr.modules.physics.position;
                let ranged=self.bullets.iter().any(|p|(p[0]-q.0).powi(2)+(p[1]-q.1).powi(2)+(p[2]-q.2).powi(2)<=THORN_BULLET_REACH*THORN_BULLET_REACH);
                reflected+=thorn_reflect(i64::from(foe.hp-hp),tuning.thorn_percent,ranged);
            }
            if hp<foe.hp {foe.hurt=now;}
            // 减伤、攻击等效果房主和成员都在本机挂上：效果不随网络同步，只有房主挂时成员那边的 Boss 更“软”，
            // 成员算出的伤害偏高，本机副本先被打到 0、卡住不倒。护盾、吸血、涅槃这些改 Boss 状态的仍只由房主做
            let present=chr.special_effect.entries().fold(0u128,|bits,e|{
                bits|1u128.checked_shl(e.param_id.wrapping_sub(FIRST) as u32).unwrap_or(0)
            });
            let has=|id:i32|present&(1u128<<(id-FIRST))!=0;
            for id in self.affixes.iter().filter_map(|a|resident(*a,self.empowered)) {if !has(id){chr.apply_speffect(id,false);}}
            let regeneration=self.affixes.contains(&Affix::Regenerating)
                .then(||regeneration_effect(self.empowered,authority,now.duration_since(foe.hurt))).flatten();
            for id in [FIRST+30,FIRST+31] {
                if regeneration==Some(id) {if !has(id){chr.apply_speffect(id,false);}}
                else if has(id){chr.remove_speffect(id);}
            }
            if !authority {foe.hp=hp;continue;}
            if hp<foe.hp&&foe.proud {chr.remove_speffect(pride);foe.proud=false;}
            let hits=leech_hits.iter().filter(|(id,_)|*id==super::leech::entity(chr)).fold(0u64,|n,(_,count)|n.saturating_add(*count));
            if hits>0&&max>0 {
                chr.modules.data.hp=(i64::from(hp)+i64::from(max)*tuning.leech_permille/1000*hits.min(1000) as i64).min(i64::from(max)) as i32;
                chr.apply_speffect(LEECH_FLASH,false);
            }
            let hp=chr.modules.data.hp;
            foe.hp=hp;
            // 迅猛：持续把动作播放速度保持在 1.1 倍（强化 1.3 倍）
            if self.affixes.contains(&Affix::Swift)&&chr.modules.behavior.animation_speed<tuning.swift_speed {chr.modules.behavior.animation_speed=tuning.swift_speed;}
            if self.affixes.contains(&Affix::Proud)&&!foe.proud&&now.duration_since(foe.hurt)>=Duration::from_secs(tuning.proud_after) {chr.apply_speffect(pride,false);foe.proud=true;}
            if self.affixes.contains(&Affix::Envious)&&drank>0 {chr.apply_speffect(envy,false);}
            if shield {chr.apply_speffect(SHIELD,false);}
            if self.affixes.contains(&Affix::Reborn)&&!foe.reborn&&max>0&&i64::from(hp)*10<=i64::from(max) {
                chr.modules.data.hp=(i64::from(max)*tuning.reborn_percent/100) as i32;foe.hp=chr.modules.data.hp;foe.reborn=true;chr.apply_speffect(REBORN,false);
                super::log(format!("BOSS_AFFIX reborn handle={handle} hp={}/{max}",foe.hp));
            }
        }
        let Some(player)=world.main_player.as_mut().filter(|p|p.chr_ins.modules.data.hp>0&&!p.chr_ins.chr_flags1c5.death_flag()) else{return};
        // 荆棘：反弹给本机玩家，一次最多 100，不会致死
        let reflected=reflected.min(THORN_CAP);
        if reflected>0 {
            let data=&mut player.chr_ins.modules.data;
            data.hp=(i64::from(data.hp)-reflected).max(1) as i32;
        }
        // 腐败的：仅由 Boss 真实命中触发（排除血狂自伤、荆棘反弹、腐败持续掉血等非受击扣血）；同一次攻击的多段伤害 0.4 秒内只算一次。每个玩家在本机给自己挂
        if self.affixes.contains(&Affix::Rot)&&rot_hits>0&&self.rot_at.is_none_or(|at|now>=at) {
            for _ in 0..tuning.rot_per_hit {player.chr_ins.apply_speffect(ROT_BUILDUP,true);}
            self.rot_at=Some(now+Duration::from_millis(400));
        }
        // 命定之死的：仅由 Boss 真实命中触发（排除自身灼烧掉血循环），常规挂弱档、词条强化挂强档；0.4 秒防多段重复
        if self.affixes.contains(&Affix::DestinedDeath)&&dd_hits>0&&self.dd_at.is_none_or(|at|now>=at) {
            let (cap,dot)=if self.empowered {(DD_STRONG_CAP,DD_STRONG_DOT)}else{(DD_WEAK_CAP,DD_WEAK_DOT)};
            player.chr_ins.apply_speffect(cap,true);
            player.chr_ins.apply_speffect(dot,true);
            self.dd_at=Some(now+Duration::from_millis(400));
        }
    }
}

#[cfg(test)]
mod thorn_tests {
    #[test]
    fn thorns_reflect_half_for_ranged_hits() {
        assert_eq!(super::thorn_reflect(1000,10,false),100);
        assert_eq!(super::thorn_reflect(1000,10,true),50);
        assert_eq!(super::thorn_reflect(1000,12,true),60);
        assert_eq!(super::THORN_CAP,100);
    }
}
