use serde::{Deserialize,Serialize};

/// 余烬：誓约三选一里的机制增益，没有代价，不能深化；选过的整局生效
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash,Serialize,Deserialize)]
pub enum Ember {Execution,Bloodlord,Frost,Deathflame,Miquella,Rise,DragonHeart,Revenge,Frenzy,Echo,Feast,Thorns,SpiritLink,SpiritBurst,SpiritFeast,SpiritCommand,SpiritTwin,SoulEater,Chain,Godslayer,SpiritKeeper,Barrier,Meditation,Glintstone,FullMoon,Footwork,SpiritResonance,Pouch,Arts,Bulwark,Breaker,Harvest,LastStand,Martyr,Mercy,Battlemage,Stride,FrostShackle,Tent,Capture,Glintblade,Mind,Phalanx,HeavyCast,HunterMark,VenomFletch,Unseen,Plague,FatalDance,Mikiri,Shatter,
    // HansFix 死瞳专属
    PhysicalArrow,CrossFletch,LightString,HawkLeap,DestinedEye,SilentEye,Seeker,Featherfall,Quiver,
    // 万法交汇（法魂特色重做：自动回蓝 + 双属性交汇爆裂 + 6 秒高速咏唱增伤）
    Convergence,
    // 灵盾弹反：举盾受击时 20% 概率触发弹反，零伤零耗精并破架势
    ShieldParry,
    FoolSleeve,FoolCurtain,FoolImpostor,FoolSolo,FoolRevenant,FoolFaceless,FoolEcho,FoolUsurper,FoolApplause,FoolJoke,FoolWorld,FoolUpright,FoolReversed,FoolScapegoat,FoolLastCard,ShadowMoon,ShadowKill,ShadowDance,ShadowVoid,ShadowMirror,OathCharge,OathShock,OathReturn,Wellspring,AshLegacy}

// 运行时数值（参数类的数值见 scene-builder/EmberAssets.cs，说明文字同步引用这些常量）
pub const EXECUTION_SECONDS:u32=10;
pub const EXECUTION_STAMINA_CUT:u32=50;
pub const BUILDUP:u32=40;
pub const FROST_SHACKLE_SECONDS:u64=3;
pub const DEATHFLAME_RADIUS:f32=4.0;
pub const DEATHFLAME_PERCENT:u32=8;
pub const DEATHFLAME_THRESHOLD:i32=30;
pub const DEATHFLAME_BONUS:i32=25;
pub fn deathflame_damage(hp:i32,max:i32,damage:i32)->i32 {
    if hp<=0||damage<=0||i64::from(hp)*100>i64::from(max)*i64::from(DEATHFLAME_THRESHOLD) {return damage;}
    damage.saturating_add(((i64::from(damage)*i64::from(DEATHFLAME_BONUS)+50)/100) as i32)
}
pub const LIFESTEAL_PERCENT:u32=6;
pub const RISE_BELOW_PERCENT:u32=10;
pub const RISE_TO_PERCENT:u32=30;
pub const DRAGON_RESTORE_PERCENT:u32=50;
pub const DRAGON_COOLDOWN_SECONDS:u64=30;
pub const REVENGE_SECONDS:u64=3;
pub const REVENGE_PERCENT:u32=30;
pub const FRENZY_STEP_PERCENT:u32=2;
pub const FRENZY_STACKS:u8=40;
/// 圣杯余响：喝圣杯瓶后的增益（秒数、造成的伤害提高、受到的伤害降低，百分比）
pub const ECHO_SECONDS:u64=20;
pub const ECHO_ATTACK_PERCENT:u32=15;
pub const ECHO_CUT_PERCENT:u32=15;
pub const FEAST_PER_FIGHT:u8=1;
pub const THORNS_PERCENT:u32=40;
// 召唤流余烬（只在身上带着骨灰时出现）
pub const SPIRIT_SHARE_PERCENT:u32=50;
pub const PARTY_SUMMON_SOFT_CAP:usize=8;
pub const SOLO_SUMMON_SOFT_CAP:usize=24;
pub const SPIRIT_REVIVE_SECONDS:u64=5;
pub const SPIRIT_FEAST_HEAL_PERCENT:u32=20;
pub const SPIRIT_FEAST_FP_PERCENT:u32=20;
pub const SPIRIT_COMMAND_PERCENT:u32=30;
pub const SPIRIT_COMMAND_CUT_PERCENT:u32=20;
/// 灵唤师的共鸣：召唤物在场时，玩家自己造成的伤害提高（召唤物的伤害不变）
pub const SPIRIT_RESONANCE_PERCENT:u32=40;
// 叠层余烬：层数由战斗中的事件累积，整局保留（Run::ember_stacks），不设上限
/// 噬魂者：击倒普通敌人、精英、Boss 分别得 1 / 3 / 10 魂，每 1 魂一层，每层攻击 +0.6%（千分比 6）
pub const SOUL_POINTS:u32=1;
pub const SOUL_KILL:[u32;3]=[1,3,10];
pub const SOUL_STEP_PERMILLE:u32=6;
pub const CHAIN_STEP_PERCENT:u32=5;
pub const CHAIN_ROOM_LIMIT:u8=3;
pub const SLAYER_HP_PERCENT:u32=5;
pub const SLAYER_ATTACK_PERCENT:u32=4;
pub const KEEPER_ATTACK_PERCENT:u32=2;
/// 灵魂收容的减伤逐层乘算（每层受到的伤害 ×0.99），层数再多也不会到 100%
pub const KEEPER_CUT_PERCENT:u32=1;
// 法师余烬（只在身上带着法杖或圣印记时出现）。“施法时”：按住施法键期间，以及松开后 CAST_LINGER_MS 毫秒内（出招动作还没放完）
pub const CAST_LINGER_MS:u64=1200;
pub const BARRIER_CUT_PERCENT:u32=50;
pub const GLINTSTONE_FP_PERCENT:u32=25;
pub const MOON_FP_PERCENT:u32=70;
pub const MOON_ATTACK_PERCENT:u32=30;
/// 战技的精粹：战技造成的伤害提高、战技消耗的专注与精力降低（百分比）
pub const ARTS_ATTACK_PERCENT:u32=20;
pub const ARTS_FP_CUT_PERCENT:u32=15;
pub const ARTS_STAMINA_CUT_PERCENT:u32=15;
/// 直接扣敌人生命的余烬对 Boss 每次最多扣最大生命的 1%
pub const BOSS_CAP_PERCENT:u32=1;
/// 处刑者的血宴：按敌人类型分别按基础最大生命线性叠加 +2%、+5%、+10%（不再指数复利）。
pub const HARVEST_POINTS:[u32;3]=[2,5,10];
/// 红狮子的不退：生命低于这个比例时，强韧度提高（受到的削韧 ×100/(100+LAST_STAND_POISE_PERCENT)，原版牛羊护符 +33% 即 ×0.75）
pub const LAST_STAND_HP_PERCENT:u32=40;
/// 殉道者的苦修：失去最大生命的 1% 回复最大专注的 MARTYR_FP_PERCENT/100 %（100 即 1:1，按两边的上限换算）
pub const MARTYR_FP_PERCENT:u32=200;
/// 黄金树的恩泽：治疗类祷告（含给队友的、持续回复的）回复量提高的百分比
pub const MERCY_HEAL_PERCENT:i32=50;
/// 战斗法师：受到的伤害按智力、信仰较高者每点降低 0.4%（千分比 4），最低保留 5%；一局最多转换 BATTLEMAGE_WEAPONS 把武器（旧存档最多保留 BATTLEMAGE_MAX_SLOTS 把）
pub const BATTLEMAGE_CUT_PERMILLE:u32=4;
pub const BATTLEMAGE_WEAPONS:usize=2;
pub const BATTLEMAGE_MAX_SLOTS:usize=8;
/// 智力 / 信仰（取高）为 points 时受到的伤害倍率
pub fn battlemage_cut(points:u32)->f32 {(1.0-(points.min(1000)*BATTLEMAGE_CUT_PERMILLE) as f32/1000.0).max(0.05)}
impl crate::Run {
    /// 战斗法师：在铁匠处给一把近战武器（武器参数行 row）附加智力（0）或信仰（1）S 补正；同一把再选一次就换成另一种
    pub fn battlemage_convert(&mut self,row:u32,stat:u8)->crate::RuleResult<()> {
        if !self.embers.contains(&Ember::Battlemage) {return Err("没有持有余烬「战斗法师」".into());}
        if stat>1 {return Err("无效的补正".into());}
        if let Some(entry)=self.battlemage.iter_mut().find(|(r,_)|*r==row) {entry.1=stat;return Ok(());}
        if self.battlemage.len()>=BATTLEMAGE_WEAPONS {return Err(format!("一局最多转换 {BATTLEMAGE_WEAPONS} 把武器"));}
        self.battlemage.push((row,stat));Ok(())
    }
}
/// 受到伤害时按比例回复的专注（taken：这一帧掉的生命）
pub fn martyr_fp(taken:i32,max_hp:i32,max_fp:i32)->i32 {
    if taken<=0||max_hp<=0||max_fp<=0 {return 0;}
    (i64::from(taken)*i64::from(max_fp)*i64::from(MARTYR_FP_PERCENT)/(i64::from(max_hp)*100)).min(i64::from(max_fp)) as i32
}
pub const LAST_STAND_POISE_PERCENT:u32=200;
pub const HARVEST_STEP_PERCENT:u32=1;
/// 捕灵壶：投掷壶命中时，敌人生命低于 CAPTURE_FROM_PERCENT% 才能捕捉，此时概率 CAPTURE_BASE_CHANCE%；
/// 生命越低概率线性升高，到 CAPTURE_SURE_PERCENT% 及以下必定捕捉
pub const CAPTURE_FROM_PERCENT:u32=30;
/// 由心及物：最大生命增加最大专注的这么多倍（游戏只能按倍率改最大生命，运行时按当前数值换算成倍率）
pub const MIND_HP_TIMES:u32=3;
/// 卡利亚剑阵：普攻命中回复最大专注的百分比（至少 PHALANX_FP_MIN 点），并有概率召唤卡利亚圆阵（内置冷却）
pub const PHALANX_FP_PERCENT:u32=5;
pub const PHALANX_FP_MIN:i32=4;
pub const PHALANX_CHANCE_PERCENT:u32=30;
pub const PHALANX_COOLDOWN_SECONDS:u64=12;
pub fn phalanx_fp(max_fp:i32)->i32 {
    if max_fp<=0 {return 0;}
    ((i64::from(max_fp)*i64::from(PHALANX_FP_PERCENT)/100) as i32).max(PHALANX_FP_MIN).min(max_fp)
}
/// 重咏之威：法术与祷告基础消耗每有 1 点专注，法术/祷告伤害提高 1.5%（千分比 15，最多计 100 点专注即 +150%）
pub const HEAVY_CAST_PERMILLE:u32=15;
pub const HEAVY_CAST_MAX_FP:u32=100;
/// 万法交汇：每秒自动回蓝、印记持续时间、交汇爆裂冷却、爆裂增伤、回蓝百分比、6 秒强化增伤
pub const CONVERGENCE_FP_PER_SEC:f32=3.0;
pub const CONVERGENCE_MARK_SECONDS:u64=10;
pub const CONVERGENCE_COOLDOWN_SECONDS:u64=3;
pub const CONVERGENCE_DETONATE_BONUS_PERCENT:u32=45;
pub const CONVERGENCE_FP_RESTORE_PERCENT:u32=15;
pub const CONVERGENCE_BUFF_SECONDS:u64=6;
pub const CONVERGENCE_BUFF_DAMAGE_PERCENT:u32=20;
pub fn heavy_cast_rate(base_fp:u32)->f32 {
    1.0+(base_fp.min(HEAVY_CAST_MAX_FP)*HEAVY_CAST_PERMILLE) as f32/1000.0
}
/// 狩猎印记：弓弩命中同一目标累计 4 次标记为猎物，持续 12 秒，期间受到伤害 +30%；击杀被标记目标回复 15% 最大生命与 20% 最大专注
pub const HUNTER_MARK_HITS:u8=4;
pub const HUNTER_MARK_SECONDS:u64=12;
pub const HUNTER_MARK_DAMAGE_PERCENT:u32=30;
pub const HUNTER_MARK_HEAL_PERCENT:u32=15;
pub const HUNTER_MARK_FP_PERCENT:u32=20;
pub fn hunter_mark_restore(max:i32,percent:u32)->i32 {
    if max<=0||percent==0 {return 0;}
    ((i64::from(max)*i64::from(percent)/100) as i32).max(1).min(max)
}
/// 百毒淬羽：弓弩命中随机附加 25 点中毒/腐败/出血/冻伤积累（短内置冷却）；目标每存在 1 种异常状态，弓弩伤害 +15%（最多计 4 种即 +60%）
pub const VENOM_BUILDUP:u32=25;
pub const VENOM_COOLDOWN_MS:u64=800;
pub const VENOM_STEP_PERCENT:u32=15;
pub const VENOM_MAX_AILMENTS:u32=4;
pub const VENOM_BURST_SECONDS:u64=10;
// HansFix 死瞳专属余烬（运行时在 native/src/deadeye_embers.rs）
/// 铁簇的重量：只带物理攻击的箭矢 / 弩箭命中，伤害 +PHYSICAL_ARROW_PERCENT%
pub const PHYSICAL_ARROW_PERCENT:u32=100;
/// 交错的箭羽：带属性攻击的箭命中时随机积累一种异常（内置冷却），带异常效果的箭命中时追加这一下伤害的百分比
pub const CROSS_BUILDUP:u32=VENOM_BUILDUP;
pub const CROSS_COOLDOWN_MS:u64=800;
pub const CROSS_ELEMENT_PERCENT:u32=30;
/// 轻弦：跳跃中、拿着弓弩时精力消耗降低的百分比
pub const LIGHT_STRING_CUT_PERCENT:u32=50;
/// 鹰隼跃射：跳射的箭伤害 +HAWK_LEAP_PERCENT%
pub const HAWK_LEAP_PERCENT:u32=40;
/// 命定之瞳：标记所需点数 ×1.5（千分比）；引爆时炸开黑剑「命定之死」的斩击球（原版效果：最大生命 ×0.9，45 秒）
pub const DESTINED_MARK_PERMILLE:u32=1500;
/// 静默之瞳：标记期间存下的伤害在引爆时 ×1.3、到期时 ×0.75 结算
pub const SILENT_DETONATE_PERCENT:u32=130;
pub const SILENT_EXPIRE_PERCENT:u32=75;
pub fn venom_fletch_rate(ailments:u32)->f32 {
    1.0+(ailments.min(VENOM_MAX_AILMENTS)*VENOM_STEP_PERCENT) as f32/100.0
}
/// 由心及物的最大生命倍率：base 为不算这枚余烬时的最大生命，按千分之一取整（倍率不变就不用换行）
pub fn mind_hp_rate(base:i32,max_fp:i32)->f32 {
    if base<=0||max_fp<=0 {return 1.0;}
    let rate=(f64::from(base)+f64::from(max_fp)*f64::from(MIND_HP_TIMES))/f64::from(base);
    ((rate*1000.0).round()/1000.0) as f32
}
pub const CAPTURE_SURE_PERCENT:u32=10;
pub const CAPTURE_BASE_CHANCE:u32=20;
/// 扔出投掷壶后这么久内的第一次命中算这只壶的（壶飞行加爆炸的时间）
pub const CAPTURE_WINDOW_MS:u64=4000;
/// 捕捉概率（千分比）：hp 为命中前的生命；None 为生命还不够低、不能捕捉
pub fn capture_chance_permille(hp:i32,max:i32)->Option<u32> {
    if hp<=0||max<=0 {return None;}
    let permille=(i64::from(hp)*1000/i64::from(max)) as u32;
    let (from,sure)=(CAPTURE_FROM_PERCENT*10,CAPTURE_SURE_PERCENT*10);
    if permille>from {return None;}
    if permille<=sure {return Some(1000);}
    // from → base，sure → 1000，中间线性
    let base=CAPTURE_BASE_CHANCE*10;
    Some(base+(from-permille)*(1000-base)/(from-sure))
}
/// 倍率计算的点数上限：只防浮点溢出（1.01^1000 约 2 万倍），正常一局远远到不了，规则上视为不设上限
pub const HARVEST_POINT_CAP:u32=1000;

/// 致命舞步：精力消耗减免与剩余负重比例的 1.5 次方成正比。
pub const FATAL_DANCE_MAX_PERCENT:u32=75;
pub fn fatal_dance_stamina_cost_rate(weight:f32,max_load:f32)->f32 {
    if !weight.is_finite()||!max_load.is_finite()||max_load<=0.0 {return 1.0;}
    let remaining=1.0-(weight/max_load).clamp(0.0,1.0);
    1.0-(FATAL_DANCE_MAX_PERCENT as f32/100.0)*remaining*remaining.sqrt()
}
#[test]
fn fatal_dance_stamina_cost_scales_with_load() {
    for (weight,max,rate) in [
        (0.0,80.0,0.25),(8.0,80.0,0.35964),(24.0,80.0,0.56075),(40.0,80.0,0.73483),
        (56.0,80.0,0.87676),(80.0,80.0,1.0),(90.0,80.0,1.0),(0.0,0.0,1.0),(f32::NAN,80.0,1.0),
    ] {
        assert!((fatal_dance_stamina_cost_rate(weight,max)-rate).abs()<0.0001);
    }
}
/// 见切·时隙：翻滚/后撤无敌帧擦过敌人攻击时，全场敌人减速 80%，持续 2 秒，内置冷却 10 秒
pub const MIKIRI_SLOW_PERCENT:u32=80;
pub const MIKIRI_DURATION_MS:u64=2000;
pub const MIKIRI_COOLDOWN_MS:u64=10_000;
/// 碎冰裂血：冻伤中的敌人触发出血时追加的最大生命伤害（百分比），Boss 有独立上限
pub const SHATTER_PERCENT:u32=25;
pub const SHATTER_BOSS_PERCENT:u32=10;
/// 灵盾弹反：举盾受击时触发弹反的概率（百分比）
pub const SHIELD_PARRY_CHANCE_PERCENT:u32=20;
pub fn shatter_damage(max_hp:i32,boss:bool)->i32 {
    let pct=if boss {SHATTER_BOSS_PERCENT} else {SHATTER_PERCENT};
    (i64::from(max_hp.max(0))*i64::from(pct)/100) as i32
}

impl Ember {
    pub const ALL:[Self;86]=[Self::Execution,Self::Bloodlord,Self::Frost,Self::Deathflame,Self::Miquella,Self::Rise,Self::DragonHeart,Self::Revenge,Self::Frenzy,Self::Echo,Self::Feast,Self::Thorns,
        Self::SpiritLink,Self::SpiritBurst,Self::SpiritFeast,Self::SpiritCommand,Self::SpiritTwin,Self::SoulEater,Self::Chain,Self::Godslayer,Self::SpiritKeeper,
        Self::Barrier,Self::Meditation,Self::Glintstone,Self::FullMoon,Self::Footwork,Self::SpiritResonance,Self::Pouch,Self::Arts,Self::Bulwark,Self::Breaker,Self::Harvest,Self::LastStand,Self::Martyr,Self::Mercy,Self::Battlemage,Self::FrostShackle,Self::Tent,Self::Capture,Self::Glintblade,Self::Mind,Self::Phalanx,Self::HeavyCast,Self::HunterMark,Self::VenomFletch,Self::Unseen,Self::Plague,Self::FatalDance,Self::Mikiri,Self::Shatter,
        Self::PhysicalArrow,Self::CrossFletch,Self::LightString,Self::HawkLeap,Self::DestinedEye,Self::SilentEye,Self::Seeker,Self::Featherfall,Self::Quiver,Self::Convergence,Self::ShieldParry,
        Self::FoolSleeve,Self::FoolCurtain,Self::FoolImpostor,Self::FoolSolo,Self::FoolRevenant,Self::FoolFaceless,Self::FoolEcho,Self::FoolUsurper,Self::FoolApplause,Self::FoolJoke,Self::FoolWorld,Self::FoolUpright,Self::FoolReversed,Self::FoolScapegoat,Self::FoolLastCard,Self::ShadowMoon,Self::ShadowKill,Self::ShadowDance,Self::ShadowVoid,Self::ShadowMirror,Self::OathCharge,Self::OathShock,Self::OathReturn,Self::Wellspring,Self::AshLegacy];
    // Retained only for old saves and archived runs.
    pub fn retired(self)->bool {matches!(self,Self::Stride)}
    pub fn index(self)->usize {match self {Self::Stride=>36,Self::FrostShackle=>37,Self::Tent=>38,Self::Capture=>39,Self::Glintblade=>40,Self::Mind=>41,Self::Phalanx=>42,Self::HeavyCast=>43,Self::HunterMark=>44,Self::VenomFletch=>45,Self::Unseen=>46,Self::Plague=>47,Self::FatalDance=>48,Self::Mikiri=>49,Self::Shatter=>50,
        Self::PhysicalArrow=>51,Self::CrossFletch=>52,Self::LightString=>53,Self::HawkLeap=>54,Self::DestinedEye=>55,Self::SilentEye=>56,Self::Seeker=>57,Self::Featherfall=>58,Self::Quiver=>59,Self::Convergence=>60,Self::ShieldParry=>61,
        Self::FoolSleeve=>62,Self::FoolCurtain=>63,Self::FoolImpostor=>64,Self::FoolSolo=>65,Self::FoolRevenant=>66,Self::FoolFaceless=>67,Self::FoolEcho=>68,Self::FoolUsurper=>69,Self::FoolApplause=>70,Self::FoolJoke=>71,Self::FoolWorld=>72,Self::FoolUpright=>73,Self::FoolReversed=>74,Self::FoolScapegoat=>75,Self::FoolLastCard=>76,
        Self::ShadowMoon=>77,Self::ShadowKill=>78,Self::ShadowDance=>79,Self::ShadowVoid=>80,Self::ShadowMirror=>81,Self::OathCharge=>82,Self::OathShock=>83,Self::OathReturn=>84,Self::Wellspring=>85,Self::AshLegacy=>86,
        _=>Self::ALL.iter().position(|e|*e==self).unwrap()}}
    /// 每枚余烬都有自己的徽记（奖励卡 990000+序号）与原生物品图标（65000+序号，由 ember-pickup-patch 打进菜单图集）。
    pub fn emblem_index(self)->usize {if self==Self::AshLegacy {Self::Arts.index()}else{self.index()}}
    pub fn icon_index(self)->usize {match self {
        // 万法交汇与灵盾弹反的原生拾取弹窗图集（65000+）暂沿用相近图标，待下次跑 ember-pickup-patch 时再合入菜单图集；卡片/构筑徽记已各自独立（990060/990061）
        Self::Convergence=>23,
        Self::ShieldParry=>29,
        e if e.fool_only()=>9,
        Self::ShadowMoon=>24,Self::ShadowKill=>0,Self::ShadowDance=>18,Self::ShadowVoid=>49,Self::ShadowMirror=>9,Self::OathCharge=>25,Self::OathShock=>18,Self::OathReturn=>11,Self::Wellspring=>23,Self::AshLegacy=>28,
        _=>self.index()}}
    pub fn name(self)->&'static str {match self {
        Self::FoolSleeve=>"袖中藏牌",
        Self::FoolCurtain=>"谢幕演出",
        Self::FoolImpostor=>"冒名顶替",
        Self::FoolSolo=>"盛大的独角戏",
        Self::FoolRevenant=>"借尸还魂",
        Self::FoolFaceless=>"无面之人",
        Self::FoolEcho=>"旧日残响",
        Self::FoolUsurper=>"僭越王权",
        Self::FoolApplause=>"掌声雷动",
        Self::FoolJoke=>"命运的玩笑",
        Self::FoolWorld=>"世界",
        Self::FoolUpright=>"愚者正位",
        Self::FoolReversed=>"愚者逆位",
        Self::FoolScapegoat=>"替罪羔羊",
        Self::FoolLastCard=>"最后一张牌",
        Self::ShadowMoon=>"残月",
        Self::OathCharge=>"蓄势",
        Self::OathShock=>"震地重击",
        Self::OathReturn=>"以牙还牙",

        Self::ShadowKill=>"瞬杀",
        Self::ShadowDance=>"双刃乱舞",
        Self::ShadowVoid=>"无间",
        Self::ShadowMirror=>"镜花水月",
        Self::Wellspring=>"灵泉涌流",
        Self::AshLegacy=>"百战遗灰",
        Self::ShieldParry=>"灵盾弹反",
        Self::Convergence=>"万法交汇",
        Self::Unseen=>"无形之幕",
        Self::Plague=>"万疫之源",
        Self::FatalDance=>"致命舞步",
        Self::Mikiri=>"见切·时隙",
        Self::Shatter=>"碎冰裂血",
        Self::FrostShackle=>"寒霜枷锁",
        Self::Tent=>"帐篷",
        Self::Capture=>"捕灵壶",
        Self::Glintblade=>"魔力辉剑",
        Self::Mind=>"由心及物",
        Self::Phalanx=>"卡利亚剑阵",
        Self::HeavyCast=>"重咏之威",
        Self::HunterMark=>"狩猎印记",
        Self::VenomFletch=>"百毒淬羽",
        Self::PhysicalArrow=>"铁簇的重量",Self::CrossFletch=>"交错的箭羽",Self::LightString=>"轻弦",Self::HawkLeap=>"鹰隼跃射",
        Self::DestinedEye=>"命定之瞳",Self::SilentEye=>"静默之瞳",Self::Seeker=>"循迹箭羽",Self::Featherfall=>"羽落之身",Self::Quiver=>"无尽箭筒",
        Self::Execution=>"无声处刑",Self::Bloodlord=>"鲜血君王的赐福",Self::Frost=>"永冻吐息",Self::Deathflame=>"死诞之焰",
        Self::Miquella=>"米凯拉之刃",Self::Rise=>"荷莱·露的再起",Self::DragonHeart=>"古龙之心",Self::Revenge=>"以血还血",
        Self::Frenzy=>"癫火狂热",Self::Echo=>"圣杯余响",Self::Feast=>"噬神之蛇的饱食",Self::Thorns=>"荆棘之躯",
        Self::SpiritLink=>"仿身泪滴的替身",Self::SpiritBurst=>"灵骸迸裂",Self::SpiritFeast=>"众灵的盛宴",Self::SpiritCommand=>"孤王的契约",
        Self::SpiritTwin=>"双生的灵唤铃",Self::SoulEater=>"噬魂者",Self::Chain=>"处刑之链",Self::Godslayer=>"屠神者",Self::SpiritKeeper=>"灵魂收容",
        Self::Barrier=>"托普斯的力场",Self::Meditation=>"亚兹勒的冥想",Self::Glintstone=>"辉石的余韵",Self::FullMoon=>"蕾娜拉的满月",
        Self::Footwork=>"黑刀刺客的身法",Self::SpiritResonance=>"灵唤师的共鸣",Self::Pouch=>"行商的无底囊",Self::Arts=>"战技的精粹",Self::Bulwark=>"坩埚骑士的铁壁",Self::Breaker=>"鲜血骑士的破势",Self::Harvest=>"处刑者的血宴",Self::LastStand=>"红狮子的不退",Self::Martyr=>"殉道者的苦修",Self::Mercy=>"黄金树的恩泽",Self::Battlemage=>"战斗法师",Self::Stride=>"已移除的余烬",
    }}
    pub fn effect(self)->String {match self {
        Self::FoolSleeve=>"唤影时有 35% 概率\n保留本次使用的影牌".into(),
        Self::FoolCurtain=>"替身自然消散时\n将其剩余生命的 30% 化为护盾\n上限为自身最大生命的 25%\n持续 10 秒".into(),
        Self::FoolImpostor=>"替身在场时大幅降低自身仇恨\n虚影潜行延长至 8 秒".into(),
        Self::FoolSolo=>"可同时维持 2 个怪影替身\n唤影冷却缩短至 3 秒\n替身持续时间延长至 20 秒".into(),
        Self::FoolRevenant=>"以首领形态击杀敌人时\n当前形态延长 4 秒\n每次变身最多延长 16 秒".into(),
        Self::FoolFaceless=>"连续切换不同形态时获得 1 层\n每层降低形态技能专注消耗 15%\n最多 3 层，重复形态时清空".into(),
        Self::FoolEcho=>"切换形态时，上一形态的残影\n留在原地战斗 5 秒\n冷却 12 秒".into(),
        Self::FoolUsurper=>"首领形态持续时间耗尽后\n每秒消耗最大专注的 2% 维持变身\n专注耗尽时强制解除".into(),
        Self::FoolApplause=>"支援招架成功后 8 秒内\n下一次形态专属技能\n不消耗精力和专注".into(),
        Self::FoolJoke=>"受到致命伤害时随机消耗 1 张影牌\n免死并恢复最大生命的 35%\n进入虚影无敌 3 秒，每场限 1 次".into(),
        Self::FoolWorld=>"依次用 4 个不同的上场形态命中敌人\n重置所有形态冷却，随后 12 秒内\n切换无冷却，形态技能不消耗专注\n冷却 45 秒".into(),
        Self::FoolUpright=>"4 个上场形态的流派各不相同时\n同时激活这 4 个流派的二件套羁绊".into(),
        Self::FoolReversed=>"仅装备 1 个形态时\n激活该流派的四件套羁绊\n形态冷却减半".into(),
        Self::FoolScapegoat=>"替身在场时，替身为你分担\n所受伤害的 35%\n多个替身不会叠加".into(),
        Self::OathCharge=>"每次格挡蓄势，最多 5 层\n下次防反每层伤害 +15%\n削韧 +20%".into(),
        Self::OathShock=>"防御反击命中时引发冲击波\n对 5 米内敌人造成该次伤害的 60%".into(),
        Self::OathReturn=>"储存格挡抵消伤害的 50%\n附加至下次防御反击".into(),
        Self::ShadowMoon=>"翻滚后 1 秒内首次近战命中\n额外造成 40% 伤害".into(),
        Self::ShadowKill=>"对生命高于 90% 的敌人\n伤害提高 60%".into(),
        Self::ShadowDance=>"双持同类近战武器时\n每次近战命中增伤 5%，最多 10 层\n3 秒未命中或解除双持时清空".into(),
        Self::ShadowVoid=>"致命一击结束后\n恢复全部精力，并获得 3 秒无敌".into(),
        Self::ShadowMirror=>"翻滚留下诱敌残影，持续 5 秒\n消失时对 4 米内敌人造成最大生命\n10%伤害（Boss 1%）冷却10秒".into(),
        Self::FoolLastCard=>"唤影消耗最后一张影牌时\n该替身的生命和攻击各提高 40%\n持续时间延长 50%".into(),
        Self::AshLegacy=>"此后获得的可换战灰武器\n随机附带一枚适配的战灰".into(),
        Self::Wellspring=>"职业自动回蓝速度翻倍\n每 0.5 秒回复一次专注".into(),
        Self::ShieldParry=>format!("举盾受到攻击时\n有 {SHIELD_PARRY_CHANCE_PERCENT}% 概率触发弹反\n抵消本次伤害与精力消耗\n并击破攻击者架势"),
        Self::Convergence=>format!("每秒自动回复 {} 点专注\n魔/火/雷/圣命中挂印记（{}秒）\n双属性引爆：伤+{}%，回{}%专注\n冷却{}秒，{}秒速咏且属性伤+{}%",
            CONVERGENCE_FP_PER_SEC as u32,CONVERGENCE_MARK_SECONDS,
            CONVERGENCE_DETONATE_BONUS_PERCENT,CONVERGENCE_FP_RESTORE_PERCENT,
            CONVERGENCE_COOLDOWN_SECONDS,CONVERGENCE_BUFF_SECONDS,CONVERGENCE_BUFF_DAMAGE_PERCENT),
        Self::Unseen=>"魔法、祷告、箭矢与投掷道具\n不再触发敌人读指令闪避".into(),
        Self::Plague=>"破除敌人与 Boss 的异常免疫\n异常反复发作时抗性不再上涨".into(),
        Self::FatalDance=>format!("装备负重越轻，精力消耗越少\n空载时精力消耗减少 {FATAL_DANCE_MAX_PERCENT}%"),
        Self::Mikiri=>format!("翻滚或后撤擦过攻击时，无敌 2 秒\n全场敌人减速 {MIKIRI_SLOW_PERCENT}%（2 秒）\n冷却 10 秒"),
        Self::Shatter=>format!("冻伤中的敌人触发出血时\n追加最大生命 {SHATTER_PERCENT}% 的伤害\n对 Boss 则为 {SHATTER_BOSS_PERCENT}%\n随后解除冻伤，可再次积累"),
        Self::PhysicalArrow=>"物理箭矢与弩箭\n造成的伤害翻倍".into(),
        Self::CrossFletch=>format!("属性箭矢命中时随机附加 {CROSS_BUILDUP} 点异常\n异常箭矢命中时追加 {CROSS_ELEMENT_PERCENT}% 随机属性伤害"),
        Self::LightString=>format!("跳跃与射箭消耗的精力\n降低 {LIGHT_STRING_CUT_PERCENT}%"),
        Self::HawkLeap=>format!("跳跃中射出的箭矢与弩箭\n造成的伤害提高 {HAWK_LEAP_PERCENT}%"),
        Self::DestinedEye=>format!("死瞳标记更难引爆（所需点数 ×{}）\n引爆时炸开命定之死斩击球\n范围伤害并附加命定之死\n最大生命降低 10%，持续 45 秒",DESTINED_MARK_PERMILLE as f32/1000.0),
        Self::SilentEye=>format!("死瞳标记存在期间敌人不受伤害\n伤害累积到引爆时 ×{} 结算\n到期未引爆则 ×{} 结算",SILENT_DETONATE_PERCENT as f32/100.0,SILENT_EXPIRE_PERCENT as f32/100.0),
        Self::Seeker=>"射出的箭矢与弩箭\n追踪锁定的目标".into(),
        Self::Featherfall=>"翻滚动作永远轻一档\n（中→轻、重→中、过重→重）".into(),
        Self::Quiver=>"大箭不再消耗".into(),
        Self::VenomFletch=>format!("弓弩命中随机附加 {VENOM_BUILDUP} 点异常\n目标每存在 1 种异常状态\n弓弩伤害 +{VENOM_STEP_PERCENT}%"),
        Self::HunterMark=>format!("弓弩命中同一目标 {HUNTER_MARK_HITS} 次标记猎物\n持续 {HUNTER_MARK_SECONDS} 秒，猎物受伤 +{HUNTER_MARK_DAMAGE_PERCENT}%\n击杀被标记目标回复 {HUNTER_MARK_HEAL_PERCENT}% 生命\n与 {HUNTER_MARK_FP_PERCENT}% 专注"),
        Self::HeavyCast=>format!("施放魔法或祷告时\n基础消耗每有 1 点专注\n伤害提高 {}%",HEAVY_CAST_PERMILLE as f32/10.0),
        Self::Phalanx=>format!("普攻命中敌人时回复 {PHALANX_FP_PERCENT}% 最大专注\n概率召唤卡利亚剑阵"),
        Self::Mind=>format!("最大生命增加\n相当于最大专注的 {MIND_HP_TIMES} 倍"),
        Self::Glintblade=>"魔法命中敌人时\n召唤一把魔力辉剑追击它\n每次施法最多一把".into(),
        Self::Capture=>"投掷壶命中残血敌人可捕捉\n视为击杀，并获得其骨灰".into(),
        Self::Tent=>"每个篝火可以免费使用一次\n圣杯瓶补给，不占营地服务次数".into(),
        Self::FrostShackle=>format!("敌人触发冻伤后，持续 {FROST_SHACKLE_SECONDS} 秒\n行动速度 -100%，造成伤害 -20%"),
        Self::Execution=>format!("致命一击后 {EXECUTION_SECONDS} 秒内\n精力消耗 -{EXECUTION_STAMINA_CUT}%"),
        Self::Bloodlord=>format!("每次命中积累\n{BUILDUP} 点出血"),
        Self::Frost=>format!("每次命中积累\n{BUILDUP} 点冻伤"),
        Self::Deathflame=>format!("对生命≤{DEATHFLAME_THRESHOLD}%的敌人增伤{DEATHFLAME_BONUS}%\n击杀时对{DEATHFLAME_RADIUS}米内其他敌人造成\n最大生命{DEATHFLAME_PERCENT}%伤害（Boss {BOSS_CAP_PERCENT}%）"),
        Self::Miquella=>format!("造成伤害的 {LIFESTEAL_PERCENT}%\n转为生命"),
        Self::Rise=>format!("每场战斗一次：生命低于 {RISE_BELOW_PERCENT}% 时\n回复到 {RISE_TO_PERCENT}%"),
        Self::DragonHeart=>format!("精力耗尽时回复 {DRAGON_RESTORE_PERCENT}%\n冷却 {DRAGON_COOLDOWN_SECONDS} 秒"),
        Self::Revenge=>format!("受伤后 {REVENGE_SECONDS} 秒内\n下一次命中伤害 +{REVENGE_PERCENT}%"),
        Self::Frenzy=>format!("每次命中攻击 +{FRENZY_STEP_PERCENT}%，最多 +{}%\n受伤时清零",FRENZY_STEP_PERCENT*u32::from(FRENZY_STACKS)),
        Self::Echo=>format!("喝圣杯瓶后 {ECHO_SECONDS} 秒内\n造成的伤害提高 {ECHO_ATTACK_PERCENT}%\n受到的伤害降低 {ECHO_CUT_PERCENT}%"),
        Self::Feast=>format!("敌人倒下时补回 1 次红圣杯瓶\n每场战斗最多 {FEAST_PER_FIGHT} 次"),
        Self::Thorns=>format!("受到伤害的 {THORNS_PERCENT}%\n反弹给最近的敌人\n对 Boss 每次最多 {BOSS_CAP_PERCENT}%"),
        Self::SpiritLink=>format!("召唤物在场时\n你受到伤害的 {SPIRIT_SHARE_PERCENT}%\n改由召唤物承受"),
        Self::SpiritBurst=>format!("召唤物濒死时停止行动\n{SPIRIT_REVIVE_SECONDS} 秒内未再受伤则满血复活\n可重复触发"),
        Self::SpiritFeast=>format!("敌人倒下时\n召唤物回复 {SPIRIT_FEAST_HEAL_PERCENT}% 生命\n你回复 {SPIRIT_FEAST_FP_PERCENT}% 专注"),
        Self::SpiritCommand=>format!("场上仅有 1 组召唤物时\n召唤物伤害 +{SPIRIT_COMMAND_PERCENT}%，减伤 {SPIRIT_COMMAND_CUT_PERCENT}%"),
        Self::SpiritTwin=>format!("可同时召唤多组骨灰，受游戏本体限制\n单人最多{SOLO_SUMMON_SOFT_CAP}只，联机全队最多{PARTY_SUMMON_SOFT_CAP}只\n群体骨灰请预留整组空位\n空位不足时可能消耗骨灰却召唤失败"),
        Self::SoulEater=>format!("击倒得魂：小怪{} 精英{} Boss{}\n每层攻击 +{}%",SOUL_KILL[0],SOUL_KILL[1],SOUL_KILL[2],SOUL_STEP_PERMILLE as f32/10.0),
        Self::Chain=>format!("每次致命一击使致命一击伤害 +{CHAIN_STEP_PERCENT}%\n每房间最多 {CHAIN_ROOM_LIMIT} 层"),
        Self::Godslayer=>format!("每赢一场精英战或 Boss 战叠一层\n每层最大生命 +{SLAYER_HP_PERCENT}%、攻击 +{SLAYER_ATTACK_PERCENT}%\n层数不设上限，整局保留"),
        Self::SpiritKeeper=>format!("召唤物击倒敌人叠一层\n每层召唤物伤害 +{KEEPER_ATTACK_PERCENT}%\n受到的伤害 -{KEEPER_CUT_PERCENT}%（逐层乘算）\n层数不设上限，整局保留"),
        Self::Barrier=>format!("施放法术或祷告时\n受到的伤害降低 {BARRIER_CUT_PERCENT}%"),
        Self::Meditation=>"施放法术或祷告时霸体\n不会被打断".into(),
        Self::Glintstone=>format!("法术与祷告消耗的专注\n降低 {GLINTSTONE_FP_PERCENT}%"),
        Self::Footwork=>"翻滚、后撤步与致命一击\n不消耗精力".into(),
        Self::Pouch=>"飞刀、投掷壶等投掷道具\n使用后不再消耗".into(),
        Self::Arts=>format!("战技伤害 +{ARTS_ATTACK_PERCENT}%\n战技消耗的专注与精力 -{ARTS_FP_CUT_PERCENT}%"),
        Self::Bulwark=>"大盾举盾时不再消耗精力".into(),
        Self::Stride=>"已移除，不再提供效果".into(),
        Self::Battlemage=>format!("可在铁匠处免费让 {BATTLEMAGE_WEAPONS} 把近战武器\n获得智力或信仰补正\n普通+25／失色+10 时达 S 补正\n受到的伤害根据智力或信仰等级降低"),
        Self::Mercy=>format!("治疗类祷告的回复量\n提高 {MERCY_HEAL_PERCENT}%"),
        Self::Martyr=>format!("受到伤害时回复专注\n失去最大生命的 1%\n回复最大专注的 {}%",MARTYR_FP_PERCENT as f32/100.0),
        Self::LastStand=>format!("生命低于 {LAST_STAND_HP_PERCENT}% 时\n韧性（强韧度）提高 {LAST_STAND_POISE_PERCENT}%"),
        Self::Harvest=>format!("致命一击击杀敌人时最大生命提高\n小怪 {}%、精英 {}%、Boss {}%",HARVEST_POINTS[0],HARVEST_POINTS[1],HARVEST_POINTS[2]),
        Self::Breaker=>"敌人触发异常时\n下一次攻击可以使敌人失衡".into(),
        Self::FullMoon=>format!("专注不低于 {MOON_FP_PERCENT}% 时\n造成的伤害提高 {MOON_ATTACK_PERCENT}%"),
        Self::SpiritResonance=>format!("召唤物在场时\n你造成的伤害 +{SPIRIT_RESONANCE_PERCENT}%"),
    }}
    /// 品质：余烬只有史诗（2）与传说（3），按强度定，决定抽到的概率与奖励卡的颜色
    pub fn quality(self)->u8 {match self {
        Self::ShadowVoid|Self::ShadowMirror|Self::FoolSolo|Self::FoolUsurper|Self::FoolJoke|Self::FoolWorld|Self::FoolUpright|Self::FoolReversed=>3,
        Self::PhysicalArrow|Self::DestinedEye|Self::SilentEye|Self::Rise|Self::SpiritTwin|Self::SpiritKeeper|Self::Miquella|Self::Feast|Self::Chain|Self::Godslayer|Self::Meditation|Self::SpiritResonance|Self::Bulwark|Self::Breaker|Self::Harvest|Self::Battlemage|Self::Tent|Self::Capture|Self::Mind|Self::Unseen|Self::Plague|Self::Mikiri|Self::Convergence|Self::ShieldParry=>3,
        _=>2,
    }}
    /// 只影响敌人的余烬：联机客机上不生效（敌人由房主计算）
    /// 叠层余烬（层数由战斗中的事件累积，不设上限）
    pub fn stacking(self)->bool {matches!(self,Self::SoulEater|Self::Chain|Self::Godslayer|Self::SpiritKeeper|Self::Harvest)}
    /// 当前层数的效果，显示在构筑面板里
    pub fn stack_bonus(self,stacks:u32)->Option<String> {
        let r=stack_rates(self,stacks)?;
        let percent=|rate:f32|((rate-1.0)*100.0).round() as i64;
        Some(match self {
            Self::SoulEater=>{
                let tenths=u64::from(stacks)*u64::from(SOUL_STEP_PERMILLE);
                if tenths%10==0 {format!("攻击 +{}%",tenths/10)} else {format!("攻击 +{}.{}%",tenths/10,tenths%10)}
            },
            Self::Chain=>format!("致命一击伤害 +{}%",percent(r.attack)),
            Self::Godslayer=>format!("最大生命 +{}%、攻击 +{}%",percent(r.hp),percent(r.attack)),
            Self::Harvest=>format!("最大生命 +{}%",percent(r.hp)),
            Self::SpiritKeeper=>format!("召唤物伤害 +{}%、受到的伤害 -{}%",percent(r.attack),-percent(r.cut)),
            _=>return None,
        })
    }
    pub fn affects_enemies(self)->bool {matches!(self,Self::Bloodlord|Self::Frost|Self::Deathflame|Self::Thorns|Self::OathShock|Self::HunterMark|Self::VenomFletch)}
    /// 召唤流余烬：只有身上带着骨灰时才会出现在奖励里
    pub fn needs_spirit(self)->bool {matches!(self,Self::SpiritLink|Self::SpiritBurst|Self::SpiritFeast|Self::SpiritCommand|Self::SpiritTwin|Self::SpiritKeeper|Self::SpiritResonance)}
    /// 法师余烬：只有身上带着法杖或圣印记时才会出现在奖励里
    pub fn needs_casting(self)->bool {matches!(self,Self::Barrier|Self::Meditation|Self::Glintstone|Self::FullMoon|Self::HeavyCast|Self::Convergence|Self::Wellspring)}
    /// 这局的构筑能不能抽到它
    /// 职业专属余烬（余烬规则 3 起）：只有这些职业抽得到；None 为通用余烬，所有职业都能抽到
    pub fn classes(self)->Option<&'static [crate::Class]> {
        use crate::Class::*;
        match self {
            Self::FoolSleeve|Self::FoolCurtain|Self::FoolImpostor|Self::FoolSolo|Self::FoolRevenant|Self::FoolFaceless|Self::FoolEcho|Self::FoolUsurper|Self::FoolApplause|Self::FoolJoke|Self::FoolWorld|Self::FoolUpright|Self::FoolReversed|Self::FoolScapegoat|Self::FoolLastCard=>Some(&[Fool]),
            Self::ShadowMoon|Self::ShadowKill|Self::ShadowDance|Self::ShadowVoid|Self::ShadowMirror=>Some(&[Samurai]),
            Self::OathCharge|Self::OathShock|Self::OathReturn|Self::Bulwark=>Some(&[Vagabond]),
            Self::Thorns|Self::LastStand=>Some(&[Vagabond,Hero]),
            Self::Chain=>Some(&[Vagabond,Hero,Samurai]),
            Self::Mercy=>Some(&[Prophet,Confessor]),
            Self::Stride=>Some(&[Astrologer,Prophet,Confessor]),
            Self::Frost|Self::Breaker=>Some(&[Samurai]),
            Self::Bloodlord|Self::Footwork=>Some(&[Samurai,DeadEye,Fool]),
            Self::HunterMark|Self::VenomFletch|Self::PhysicalArrow|Self::CrossFletch|Self::LightString|Self::HawkLeap|Self::DestinedEye|Self::SilentEye|Self::Seeker|Self::Featherfall|Self::Quiver=>Some(&[DeadEye]),
            Self::Barrier|Self::Meditation|Self::Glintstone|Self::FullMoon|Self::Battlemage|Self::HeavyCast|Self::Convergence|Self::Wellspring=>Some(&[Astrologer,Prophet]),
            Self::ShieldParry=>Some(&[Vagabond,Samurai]),
            Self::Glintblade|Self::Phalanx=>Some(&[Astrologer]),
            Self::SpiritLink|Self::SpiritBurst|Self::SpiritFeast|Self::SpiritCommand|Self::SpiritTwin|Self::SpiritKeeper|Self::SpiritResonance|Self::Capture=>Some(&[Confessor]),
            _=>None,
        }
    }
    pub fn class_ember_allowed(self,run:&crate::Run)->bool {
        match self {
            Self::ShieldParry=>matches!(run.class,crate::Class::Vagabond|crate::Class::Samurai),
            Self::AshLegacy=>run.ember_rules>=7,
            Self::Wellspring=>run.ember_rules>=6 && !run.extensions.disable_base_passive && matches!(run.class,crate::Class::Astrologer|crate::Class::Prophet),
            _=>true,
        }
    }
    pub fn oath_only(self)->bool {matches!(self,Self::OathCharge|Self::OathShock|Self::OathReturn)}
    pub fn shadow_only(self)->bool {matches!(self,Self::ShadowMoon|Self::ShadowKill|Self::ShadowDance|Self::ShadowVoid|Self::ShadowMirror)}
    pub fn fool_only(self)->bool {self.classes()==Some(&[crate::Class::Fool][..])}
    pub fn excluded_for_shadowblade(self,class:crate::Class)->bool {
        class==crate::Class::Samurai && self.classes()==Some(&[crate::Class::DeadEye][..])
    }
    /// class：余烬规则 3 起按职业限制（None 不限职业，旧存档）
    pub(crate) fn fits_build(self,spirits:bool,casting:bool,class:Option<crate::Class>)->bool {
        self.fits(spirits,casting,class)
    }
    fn fits(self,spirits:bool,casting:bool,class:Option<crate::Class>)->bool {
        (spirits||!self.needs_spirit())&&(casting||!self.needs_casting())&&class.is_none_or(|class|self.classes().is_none_or(|classes|classes.contains(&class)))
    }
}
/// 作用在敌人身上的余烬效果。联机成员在本机算出（只算自己与自己召唤物的命中、击倒），随汇报发给房主，由房主执行。
/// slot：这场战斗敌人名单（enemies::node_roster）里的位置，房主与成员一致
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub enum Strike {
    /// 命中：鲜血君王的赐福、永冻吐息的异常积累
    Buildup{slot:u8,ember:Ember},
    /// 按目标最大生命的百分比扣血（Boss 有上限）：死诞之焰
    Wound{slot:u8,ember:Ember},
    /// 荆棘之躯：按成员受到的伤害反弹
    Thorns{slot:u8,taken:i32},
    /// 捕灵壶：成员用投掷壶捕捉成功（概率在成员那边掷过），房主把这只敌人打倒
    Capture{slot:u8},
    /// 狩猎印记：弓弩命中累计 4 次后标记猎物（房主施加 12 秒 +30% 易伤）
    Mark{slot:u8},
    /// 百毒淬羽：弓弩命中随机施加 25 点异常积累（0 中毒、1 猩红腐败、2 出血、3 冻伤）
    Venom{slot:u8,kind:u8},
    Shock{slot:u8,damage:i32},
}
/// 荆棘之躯一次反弹按受到的伤害计，超过这个数视为无效请求
pub const THORNS_TAKEN_LIMIT:i32=100_000;
/// 汇报里最多带的敌人侧效果条数（最近的若干条；房主按序号执行没执行过的）
pub const STRIKE_WINDOW:usize=32;
impl Strike {
    pub fn slot(self)->u8 {match self {Self::Buildup{slot,..}|Self::Wound{slot,..}|Self::Thorns{slot,..}|Self::Capture{slot}|Self::Mark{slot}|Self::Venom{slot,..}|Self::Shock{slot,..}=>slot}}
    pub fn ember(self)->Ember {match self {Self::Buildup{ember,..}|Self::Wound{ember,..}=>ember,Self::Thorns{..}=>Ember::Thorns,Self::Capture{..}=>Ember::Capture,Self::Mark{..}=>Ember::HunterMark,Self::Shock{..}=>Ember::OathShock,Self::Venom{..}=>Ember::VenomFletch}}
    /// 成员确实带着这个余烬，且效果类型与余烬对得上
    pub fn valid(self,held:&[Ember])->bool {
        held.contains(&self.ember())&&match self {
            Self::Buildup{ember,..}=>matches!(ember,Ember::Bloodlord|Ember::Frost),
            Self::Wound{ember,..}=>wound_percent(ember).is_some(),
            Self::Thorns{taken,..}=>(1..=THORNS_TAKEN_LIMIT).contains(&taken),
            Self::Capture{..}|Self::Mark{..}=>true,
            Self::Shock{damage,..}=>(1..=THORNS_TAKEN_LIMIT).contains(&damage),
            Self::Venom{kind,..}=>kind<4,
        }
    }
}
/// 按目标最大生命百分比扣血的余烬
pub fn wound_percent(ember:Ember)->Option<u32> {match ember {
    Ember::ShadowMirror=>Some(10),Ember::Deathflame=>Some(DEATHFLAME_PERCENT),_=>None,
}}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct StrikeRequest {pub seq:u32,pub strike:Strike}
/// 战斗中让叠层余烬加层的事件
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Gain {
    /// 击倒敌人：rank 0 普通、1 精英、2 Boss；spirit 为由本机召唤物击倒
    Kill{rank:u8,spirit:bool},
    /// 联机参与击杀，仅供噬魂者获得魂值。
    Assist{rank:u8},
    Critical,
    /// 赢下一场精英战或 Boss 战
    Slain,
    /// 致命一击击杀敌人（rank 同 Kill）：处刑者的血宴
    CriticalKill{rank:u8},
}
/// 叠层余烬在某个层数下的倍率（攻击倍率、最大生命倍率、受到伤害的倍率），运行时写进效果参数
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Rates {pub attack:f32,pub hp:f32,pub cut:f32}
pub fn stack_rates(ember:Ember,stacks:u32)->Option<Rates> {
    let step=|percent:u32|1.0+(percent as f32)*(stacks as f32)/100.0;
    let plain=Rates{attack:1.0,hp:1.0,cut:1.0};
    Some(match ember {
        Ember::SoulEater=>Rates{attack:1.0+(SOUL_STEP_PERMILLE as f32)*(stacks as f32)/1000.0,..plain},
        Ember::Chain=>Rates{attack:step(CHAIN_STEP_PERCENT),..plain},
        Ember::Godslayer=>Rates{attack:step(SLAYER_ATTACK_PERCENT),hp:step(SLAYER_HP_PERCENT),..plain},
        Ember::Battlemage=>Rates{cut:battlemage_cut(stacks),..plain},
        Ember::Harvest=>Rates{hp:1.0+(HARVEST_STEP_PERCENT as f32)*(stacks.min(HARVEST_POINT_CAP) as f32)/100.0,..plain},
        Ember::SpiritKeeper=>Rates{attack:step(KEEPER_ATTACK_PERCENT),cut:(1.0-KEEPER_CUT_PERCENT as f32/100.0).powi(stacks.min(10_000) as i32),..plain},
        _=>return None,
    })
}
fn is_zero(value:&u32)->bool {*value==0}
fn no_harvest_kills(value:&[u32;3])->bool {*value==[0;3]}
/// 叠层余烬的进度，整局保留；只记拿到余烬之后的事件
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
pub struct Stacks {
    /// 噬魂者的魂点（层数 = 魂点 / SOUL_POINTS）
    #[serde(default)] pub souls:u32,
    #[serde(default)] pub chain:u32,
    #[serde(default)] pub slayer:u32,
    #[serde(default)] pub keeper:u32,
    /// 处刑者的血宴的点数（层数 = 点数）
    #[serde(default,skip_serializing_if="is_zero")] pub harvest:u32,
    /// 新规则按敌人类型分别记击杀数；旧存档的 harvest 点数保留原倍率。
    #[serde(default,skip_serializing_if="no_harvest_kills")] pub harvest_kills:[u32;3],
    #[serde(default,skip_serializing_if="Option::is_none")] chain_room:Option<(u64,u8,usize,u8)>,
}
impl Stacks {
    pub fn clear_ember(&mut self,ember:Ember) {
        match ember {
            Ember::SoulEater=>self.souls=0,
            Ember::Chain=>{self.chain=0;self.chain_room=None;},
            Ember::Godslayer=>self.slayer=0,
            Ember::SpiritKeeper=>self.keeper=0,
            Ember::Harvest=>{self.harvest=0;self.harvest_kills=[0;3];},
            _=>{},
        }
    }
    pub fn rates(&self,ember:Ember)->Option<Rates> {
        stack_rates(ember,self.level(ember))
    }
    pub fn bonus(&self,ember:Ember)->Option<String> {
        ember.stack_bonus(self.level(ember))
    }
    pub fn gain_in_room(&mut self,held:&[Ember],event:Gain,key:(u64,u8,usize))->Vec<Ember> {
        if !matches!(event,Gain::Critical)||!held.contains(&Ember::Chain) {return self.gain(held,event);}
        let (seed,act,id)=key;
        if self.chain_room.map(|(s,a,n,_)|(s,a,n))!=Some(key) {self.chain_room=Some((seed,act,id,0));}
        if self.chain_room.is_some_and(|(_,_,_,count)|count>=CHAIN_ROOM_LIMIT) {return Vec::new();}
        let raised=self.gain(held,event);
        if raised.contains(&Ember::Chain) {self.chain_room.as_mut().unwrap().3+=1;}
        raised
    }
    pub fn is_empty(&self)->bool {*self==Self::default()}
    pub fn level(&self,ember:Ember)->u32 {match ember {
        Ember::SoulEater=>self.souls/SOUL_POINTS,Ember::Chain=>self.chain,Ember::Godslayer=>self.slayer,Ember::SpiritKeeper=>self.keeper,Ember::Harvest=>self.harvest,_=>0,
    }}
    /// 记一次事件；返回因此升层的余烬（用于提示）
    pub fn gain(&mut self,held:&[Ember],event:Gain)->Vec<Ember> {
        let before=*self;
        let has=|e|held.contains(&e);
        match event {
            Gain::Assist{rank}=>if has(Ember::SoulEater) {self.souls=self.souls.saturating_add(SOUL_KILL[usize::from(rank.min(2))]);},
            Gain::Kill{rank,spirit}=>{
                if has(Ember::SoulEater) {self.souls=self.souls.saturating_add(SOUL_KILL[usize::from(rank.min(2))]);}
                if has(Ember::SpiritKeeper)&&spirit {self.keeper=self.keeper.saturating_add(1);}
            },
            Gain::Critical=>if has(Ember::Chain) {self.chain=self.chain.saturating_add(1);},
            Gain::Slain=>if has(Ember::Godslayer) {self.slayer=self.slayer.saturating_add(1);},
            Gain::CriticalKill{rank}=>if has(Ember::Harvest) {let i=usize::from(rank.min(2));self.harvest=self.harvest.saturating_add(HARVEST_POINTS[i]);self.harvest_kills[i]=self.harvest_kills[i].saturating_add(1);},
        }
        held.iter().copied().filter(|e|self.level(*e)>before.level(*e)).collect()
    }
}
/// 按种子抽一张没拿过的余烬；spirits 为 false 时不出召唤流余烬，casting 为 false 时不出法师余烬
pub fn offer(seed:u64,held:&[Ember],spirits:bool,casting:bool,class:Option<crate::Class>)->Option<Ember> {
    pick(seed,&pool(held,spirits,casting,class,false))
}
fn pool(held:&[Ember],spirits:bool,casting:bool,class:Option<crate::Class>,legacy:bool)->Vec<Ember> {
    Ember::ALL.into_iter().chain(legacy.then_some(Ember::Stride)).filter(|e|(legacy||!e.retired())&&!held.contains(e)&&e.fits(spirits,casting,class)).collect()
}
fn pick(seed:u64,pool:&[Ember])->Option<Ember> {
    (!pool.is_empty()).then(||pool[(crate::mix(seed^0xe3be_12a5) % pool.len() as u64) as usize])
}
/// 余烬规则 1 起按品质抽：先按 odds（普通、稀有、史诗、传说，合计 100）掷品质，再在这个品质里挑没拿过的；
/// 这个品质已经没有可抽的，就依次往低一档、再往高一档找
pub fn offer_by_quality(seed:u64,held:&[Ember],spirits:bool,casting:bool,class:Option<crate::Class>,odds:[u32;4])->Option<Ember> {
    pick_quality(seed,&pool(held,spirits,casting,class,false),odds)
}
fn pick_quality(seed:u64,pool:&[Ember],odds:[u32;4])->Option<Ember> {
    if pool.is_empty() {return None;}
    let roll=(crate::mix(seed^0x51a1_17e5)%100) as u32;
    let mut below=0;let rolled=odds.iter().position(|chance|{below+=chance;roll<below}).unwrap_or(3) as u8;
    let order=(0..=rolled).rev().chain(rolled+1..4);
    for tier in order {
        let candidates:Vec<_>=pool.iter().copied().filter(|e|e.quality()==tier).collect();
        if !candidates.is_empty() {return Some(candidates[(crate::mix(seed^0xe3be_12a5) % candidates.len() as u64) as usize]);}
    }
    None
}
/// 余烬的品质概率：只有史诗与传说，传说的机会按装备品质概率里“传说 : 史诗”的比例换算（第一幕开头约 15%，第三幕末约 28%）
pub fn odds(items:[u32;4])->[u32;4] {
    let legendary=(items[3]*100+(items[2]+items[3])/2)/(items[2]+items[3]).max(1);
    [0,0,100-legendary,legendary]
}
/// 普通战奖励有 1/4 的概率把最后一个奖励换成余烬，精英战必定有一张；Boss 与宝箱不出余烬
pub const MONSTER_CHANCE:u64=4;

#[derive(Clone,Copy,PartialEq)]
enum RewardPool {Current,SharedBows,BeforeStride}

fn run_pool(run:&crate::Run,version:RewardPool)->Vec<Ember> {
    let class=class_pool(run);
    let previous=version!=RewardPool::Current&&class==Some(crate::Class::Samurai);
    let mut options=pool(&run.embers,carries_spirit(run),carries_catalyst(run),
        if previous {None}else{class},version==RewardPool::BeforeStride);
    if version!=RewardPool::Current||run.class!=crate::Class::Fool {
        options.retain(|e|!e.fool_only());
    }
    options.retain(|e|e.class_ember_allowed(run)&&(!matches!(e,Ember::Wellspring|Ember::AshLegacy)||version==RewardPool::Current));
    if version!=RewardPool::Current||run.ember_rules<5||run.class!=crate::Class::Vagabond {options.retain(|e|!e.oath_only());}
    if version!=RewardPool::Current||run.ember_rules<4||run.class!=crate::Class::Samurai {options.retain(|e|!e.shadow_only());}
    if previous {
        // Preserve the old order so unrelated pending cards keep their original roll.
        options.retain(|e|matches!(e,Ember::HunterMark|Ember::VenomFletch)||e.fits(true,true,class));
    }else if version==RewardPool::Current&&class.is_none(){
        options.retain(|e|!e.excluded_for_shadowblade(run.class));
    }
    options
}
pub fn reward(run:&crate::Run,node:usize)->Option<Ember> {
    if run.class==crate::Class::Samurai&&run.ember_rules<4 {
        let original=before_bow_removal(run,node)?;
        if !original.excluded_for_shadowblade(run.class) {return Some(original);}
    }
    reward_in(run,node,RewardPool::Current)
}
pub(crate) fn before_stride_removal(run:&crate::Run,node:usize)->Option<Ember> {
    reward_in(run,node,RewardPool::BeforeStride)
}
pub(crate) fn before_bow_removal(run:&crate::Run,node:usize)->Option<Ember> {
    reward_in(run,node,RewardPool::SharedBows)
}
fn reward_in(run:&crate::Run,node:usize,version:RewardPool)->Option<Ember> {
    if !run.ember_rewards {return None;}
    let roll=crate::mix(run.reward_seed()^(node as u64).wrapping_mul(7919)^0xe3be_12a5);
    match run.nodes.get(node)?.kind {
        crate::NodeKind::Elite=>{},
        crate::NodeKind::Monster if roll%MONSTER_CHANCE==0=>{},
        _=>return None,
    }
    // 规则 0（旧存档）不分品质，等概率
    let options=run_pool(run,version);
    let seed=if version==RewardPool::Current&&run.class==crate::Class::Samurai {crate::mix(roll)}else{roll>>8};
    if run.ember_rules>=1 {pick_quality(seed,&options,odds(crate::affixes::quality_odds(run)))}
    else {pick(seed,&options)}
}
/// 宝箱房（余烬规则 2 起）：打开宝箱直接得到一枚随机余烬（按品质概率，没拿过的，召唤流、法师余烬照常看构筑）；
/// 能抽的都拿完了返回 None，宝箱照旧给物品
pub fn chest_ember(run:&crate::Run,node:usize)->Option<Ember> {
    if !run.ember_rewards||run.ember_rules<2||run.nodes.get(node).is_none_or(|n|n.kind!=crate::NodeKind::Chest) {return None;}
    let seed=crate::mix(run.reward_seed()^(node as u64).wrapping_mul(7919)^0xc4e5_e3be);
    pick_quality(seed,&run_pool(run,RewardPool::Current),odds(crate::affixes::quality_odds(run)))
}
/// 余烬规则 3 起：只抽通用余烬与本职业的专属余烬
fn class_pool(run:&crate::Run)->Option<crate::Class> {(run.ember_rules>=3).then_some(run.class)}
/// 身上带着骨灰：召唤师（开局就有骨灰），或拿到过任何骨灰奖励
pub fn carries_spirit(run:&crate::Run)->bool {
    run.summoner()||run.claimed_items.iter().any(|id|crate::rewards::lookup(*id).is_some_and(|i|i.kind==crate::rewards::ItemKind::Spirit))
}
/// 身上带着法杖或圣印记：星辉术士、祷誓者（开局就有），或上一场胜利时背包里有法杖、圣印记
pub fn carries_catalyst(run:&crate::Run)->bool {
    matches!(run.class,crate::Class::Astrologer|crate::Class::Prophet)||run.casting_tools.is_some_and(|tools|tools[0]||tools[1])
}
/// 借用原版护符的图标
pub fn icon_talisman(ember:Ember)->u32 {match ember {
    Ember::Unseen=>5050,
    Ember::Plague=>2160,
    Ember::FatalDance=>5050,
    Ember::Mikiri=>5050,
    Ember::Shatter=>1140,
    Ember::FrostShackle=>1140,
    Ember::Tent=>5000,
    Ember::Capture=>3060,
    Ember::Glintblade=>1010,
    Ember::Mind=>1010,
    Ember::Phalanx=>1010,
    Ember::HeavyCast=>1010,
    Ember::Wellspring|Ember::Convergence=>1010,
    Ember::FoolSleeve|Ember::FoolCurtain|Ember::FoolImpostor|Ember::FoolSolo|Ember::FoolRevenant|Ember::FoolFaceless|Ember::FoolEcho|Ember::FoolUsurper|Ember::FoolApplause|Ember::FoolJoke|Ember::FoolWorld|Ember::FoolUpright|Ember::FoolReversed|Ember::FoolScapegoat|Ember::FoolLastCard=>5000,
    Ember::ShadowMoon|Ember::ShadowKill|Ember::ShadowDance|Ember::ShadowVoid|Ember::ShadowMirror|Ember::OathCharge|Ember::OathShock|Ember::OathReturn=>5050,
    Ember::ShieldParry=>4100,
    Ember::HunterMark=>2130,
    Ember::VenomFletch=>2160,
    Ember::PhysicalArrow|Ember::HawkLeap|Ember::Seeker|Ember::Quiver=>2130,Ember::CrossFletch=>2160,Ember::LightString|Ember::Featherfall=>5050,Ember::DestinedEye|Ember::SilentEye=>1190,
    Ember::Execution=>5050,Ember::Bloodlord=>2160,Ember::Frost=>1140,Ember::Deathflame=>1190,Ember::Miquella=>1250,Ember::Rise=>3090,
    Ember::DragonHeart=>4020,Ember::Revenge=>2060,Ember::Frenzy=>2080,Ember::Echo=>5000,Ember::Feast=>5030,Ember::Thorns=>1210,
    Ember::SpiritLink=>6090,Ember::SpiritBurst=>6020,Ember::SpiritFeast=>2210,Ember::SpiritCommand=>3060,Ember::SpiritTwin=>6090,
    Ember::SoulEater=>2050,Ember::Chain=>2090,Ember::Godslayer=>1001,Ember::SpiritKeeper=>2210,
    Ember::Barrier=>3000,Ember::Meditation=>6020,Ember::Glintstone=>1010,Ember::FullMoon=>2110,Ember::Footwork=>5050,Ember::SpiritResonance=>3060,Ember::Pouch=>5000,Ember::Arts|Ember::AshLegacy=>6020,Ember::Bulwark=>4100,Ember::Breaker=>2160,Ember::Harvest=>2090,Ember::LastStand=>1210,Ember::Martyr=>2010,Ember::Mercy=>2190,Ember::Battlemage=>1010,Ember::Stride=>1170,
}}
/// 扣敌人生命的量：按目标最大生命的百分比，Boss 另有上限
pub fn enemy_damage(max_hp:i32,percent:u32,boss:bool)->i32 {
    let percent=if boss {percent.min(BOSS_CAP_PERCENT)}else{percent};
    (i64::from(max_hp.max(0))*i64::from(percent)/100) as i32
}
/// 荆棘：按受到的伤害反弹，对 Boss 不超过其最大生命的 1%
pub fn thorns_damage(taken:i32,target_max:i32,boss:bool)->i32 {
    let damage=(i64::from(taken.max(0))*i64::from(THORNS_PERCENT)/100) as i32;
    if boss {damage.min(enemy_damage(target_max,BOSS_CAP_PERCENT,true))}else{damage}
}

#[cfg(test)]
mod tests {
    #[test]
    fn frost_shackle_keeps_existing_ids_and_is_universal_epic() {
        use super::*;
        assert_eq!(Ember::Battlemage.index(),35);assert_eq!(Ember::Stride.index(),36);
        assert_eq!(Ember::FrostShackle.index(),37);assert_eq!(Ember::FrostShackle.icon_index(),37);
        assert_eq!(Ember::FrostShackle.quality(),2);assert!(Ember::FrostShackle.classes().is_none());
        assert_eq!(Ember::ALL.iter().map(|e|e.index()).collect::<std::collections::HashSet<_>>().len(),Ember::ALL.len());
        let held:Vec<_>=Ember::ALL.into_iter().filter(|e|*e!=Ember::FrostShackle).collect();
        assert_eq!(offer(1,&held,false,false,None),Some(Ember::FrostShackle));
    }
    #[test]
    fn late_embers_share_their_own_emblems_with_native_icons() {
        use super::*;
        for e in [Ember::FrostShackle,Ember::Tent,Ember::Capture,Ember::Glintblade,Ember::Mind] {assert_eq!(e.emblem_index(),e.index());assert_eq!(e.icon_index(),e.index());}assert_eq!(Ember::Chain.emblem_index(),Ember::Chain.index());
    }
    #[test]
    fn mind_adds_three_times_max_fp_as_a_rate_of_base_hp() {
        use super::*;
        assert_eq!(mind_hp_rate(1000,100),1.3);
        assert_eq!(mind_hp_rate(500,200),2.2);
        assert_eq!(mind_hp_rate(1000,0),1.0);assert_eq!(mind_hp_rate(0,100),1.0);
        assert!(Ember::Mind.classes().is_none()&&Ember::Mind.quality()==3&&Ember::Mind.index()==41);
    }
    #[test]
    fn glintblade_is_an_astrologer_epic_with_a_new_id() {
        use super::*;
        assert_eq!(Ember::Glintblade.index(),40);assert_eq!(Ember::Glintblade.icon_index(),40);
        assert_eq!(Ember::Glintblade.quality(),2);assert_eq!(Ember::Glintblade.classes(),Some(&[crate::Class::Astrologer][..]));
        assert_eq!(Ember::ALL.iter().map(|e|e.index()).collect::<std::collections::HashSet<_>>().len(),Ember::ALL.len());
    }
    #[test]
    fn phalanx_is_an_astrologer_epic_with_fp_floor_and_stable_ids() {
        use super::*;
        assert_eq!(Ember::Phalanx.index(),42);
        assert_eq!(Ember::Phalanx.emblem_index(),42);
        assert_eq!(Ember::Phalanx.icon_index(),42);
        assert_eq!(Ember::Phalanx.quality(),2);
        assert_eq!(Ember::Phalanx.classes(),Some(&[crate::Class::Astrologer][..]));
        assert!(!Ember::Phalanx.needs_casting());
        assert_eq!((phalanx_fp(0),phalanx_fp(3),phalanx_fp(50),phalanx_fp(100),phalanx_fp(240)),(0,3,4,5,12));
        assert_eq!(Ember::ALL.iter().map(|e|e.index()).collect::<std::collections::HashSet<_>>().len(),Ember::ALL.len());
    }
    #[test]
    fn heavy_cast_scales_spell_damage_by_base_fp_for_casters() {
        use super::*;
        assert_eq!(Ember::HeavyCast.index(),43);
        assert_eq!(Ember::HeavyCast.emblem_index(),43);
        assert_eq!(Ember::HeavyCast.icon_index(),43);
        assert_eq!(Ember::HeavyCast.quality(),2);
        assert!(Ember::HeavyCast.needs_casting());
        assert_eq!(Ember::HeavyCast.classes(),Some(&[crate::Class::Astrologer,crate::Class::Prophet][..]));
        assert!((heavy_cast_rate(0)-1.0).abs()<1e-5);
        assert!((heavy_cast_rate(20)-1.3).abs()<1e-5);
        assert!((heavy_cast_rate(48)-1.72).abs()<1e-5);
        assert!((heavy_cast_rate(62)-1.93).abs()<1e-5);
        assert!((heavy_cast_rate(200)-2.5).abs()<1e-5);
    }
    #[test]
    fn bow_embers_have_stable_ids_math_and_deadeye_class_pool() {
        use super::*;
        assert_eq!(Ember::HunterMark.index(),44);
        assert_eq!(Ember::HunterMark.emblem_index(),44);
        assert_eq!(Ember::HunterMark.icon_index(),44);
        assert_eq!(Ember::HunterMark.quality(),2);
        assert_eq!(Ember::HunterMark.classes(),Some(&[crate::Class::DeadEye][..]));
        assert!(Ember::HunterMark.affects_enemies()&&!Ember::HunterMark.needs_casting()&&!Ember::HunterMark.needs_spirit());
        assert_eq!(hunter_mark_restore(1000,HUNTER_MARK_HEAL_PERCENT),150);
        assert_eq!(hunter_mark_restore(200,HUNTER_MARK_FP_PERCENT),40);
        assert_eq!(hunter_mark_restore(0,HUNTER_MARK_HEAL_PERCENT),0);
        assert_eq!(Ember::VenomFletch.index(),45);
        assert_eq!(Ember::VenomFletch.emblem_index(),45);
        assert_eq!(Ember::VenomFletch.icon_index(),45);
        assert_eq!(Ember::VenomFletch.quality(),2);
        assert_eq!(Ember::VenomFletch.classes(),Some(&[crate::Class::DeadEye][..]));
        assert!(Ember::VenomFletch.affects_enemies()&&!Ember::VenomFletch.needs_casting()&&!Ember::VenomFletch.needs_spirit());
        assert!((venom_fletch_rate(0)-1.0).abs()<1e-5);
        assert!((venom_fletch_rate(1)-1.15).abs()<1e-5);
        assert!((venom_fletch_rate(4)-1.60).abs()<1e-5);
        assert!((venom_fletch_rate(9)-1.60).abs()<1e-5);
        assert_eq!(Ember::ALL.iter().map(|e|e.index()).collect::<std::collections::HashSet<_>>().len(),Ember::ALL.len());
    }
    #[test]
    fn capture_chance_starts_at_thirty_percent_and_is_certain_at_ten() {
        use super::*;
        assert_eq!(capture_chance_permille(301,1000),None);
        assert_eq!(capture_chance_permille(300,1000),Some(200));
        assert_eq!(capture_chance_permille(200,1000),Some(600));
        assert_eq!(capture_chance_permille(150,1000),Some(800));
        assert_eq!(capture_chance_permille(100,1000),Some(1000));
        assert_eq!(capture_chance_permille(1,1000),Some(1000));
        assert_eq!(capture_chance_permille(0,1000),None);
        assert_eq!(Ember::Capture.index(),39);assert_eq!(Ember::Capture.classes(),Some(&[crate::Class::Confessor][..]));
        assert_eq!(Ember::Capture.quality(),3);
    }
    #[test]
    fn tent_appends_a_new_id_and_is_universal_epic() {
        use super::*;
        assert_eq!(Ember::FrostShackle.index(),37);assert_eq!(Ember::Tent.index(),38);
        assert_eq!(Ember::Tent.icon_index(),38);
        assert_eq!(Ember::Tent.quality(),3);assert!(Ember::Tent.classes().is_none());
        assert_eq!(Ember::ALL.iter().map(|e|e.index()).collect::<std::collections::HashSet<_>>().len(),Ember::ALL.len());
    }
    #[test]
    fn twin_is_active_for_summoners_and_keeps_its_stable_index() {
        use super::*;
        assert_eq!(Ember::SpiritTwin.index(),16);assert_eq!(Ember::SoulEater.index(),17);
        assert!(!Ember::SpiritTwin.retired());
        assert!(pool(&[],true,true,Some(crate::Class::Confessor),false).contains(&Ember::SpiritTwin));
        assert!(!pool(&[],true,true,Some(crate::Class::Samurai),false).contains(&Ember::SpiritTwin));
        let mut run=crate::Run::new(1,crate::Class::Confessor);run.embers.push(Ember::SpiritTwin);
        assert!(crate::Run::decode(&run.encode().unwrap()).unwrap().embers.contains(&Ember::SpiritTwin));
        assert_eq!(Ember::SpiritTwin.effect(),"可同时召唤多组骨灰，受游戏本体限制\n单人最多24只，联机全队最多8只\n群体骨灰请预留整组空位\n空位不足时可能消耗骨灰却召唤失败");
    }
    use super::*;
    #[test]
    fn retired_stride_is_not_offered_and_old_saves_still_load() {
        assert!(!Ember::ALL.contains(&Ember::Stride));
        let mut run=crate::Run::new(3,crate::Class::Astrologer);
        run.embers.push(Ember::Stride);
        let decoded=crate::Run::decode(&run.encode().unwrap()).unwrap();
        assert!(!decoded.embers.contains(&Ember::Stride));
        assert_eq!(decoded.class,run.class);
        let mut saw_retired=false;
        for seed in 0..100 {
            let mut run=crate::Run::new(seed,crate::Class::Astrologer);
            let Some(id)=run.nodes.iter().position(|node|node.kind==crate::NodeKind::Elite) else{continue};
            run.debug_jump(id).unwrap();run.enter(id).unwrap();run.win_combat().unwrap();
            let previous=before_stride_removal(&run,id).unwrap();saw_retired|=previous.retired();
            if let crate::Phase::Reward{offers,..}=&mut run.phase {*offers.last_mut().unwrap()=crate::Reward::Ember(previous);}
            let decoded=crate::Run::decode(&run.encode().unwrap()).unwrap();
            let crate::Phase::Reward{ref offers,..}=decoded.phase else{panic!("expected rewards");};
            assert_eq!(*offers,decoded.offers_for_test(id));
            assert!(!offers.iter().any(|r|matches!(r,crate::Reward::Ember(e) if e.retired())));
        }
        assert!(saw_retired);
    }
    #[test]
    fn every_quality_has_embers_and_rolls_follow_the_odds() {
        assert!(Ember::ALL.iter().all(|e|matches!(e.quality(),2|3)),"embers are only epic or legendary");
        assert_eq!(Ember::SpiritKeeper.quality(),3);
        assert_eq!(Ember::ALL.iter().filter(|e|e.quality()==3).count(),32);
        assert_eq!(odds(crate::affixes::QUALITY_START),[0,0,85,15]);assert_eq!(odds(crate::affixes::QUALITY_END),[0,0,72,28]);
        let mut counts=[0u32;4];
        for seed in 0..20000u64 {counts[usize::from(offer_by_quality(seed,&[],true,true,None,[0,0,50,50]).unwrap().quality())]+=1;}
        assert!(counts[0]==0&&counts[1]==0&&(9000..11000).contains(&counts[2])&&(9000..11000).contains(&counts[3]),"{counts:?}");
        let mut late=[0u32;4];
        for seed in 0..20000u64 {late[usize::from(offer_by_quality(seed,&[],true,true,None,[0,0,0,100]).unwrap().quality())]+=1;}
        assert_eq!(late[3],20000,"legendary odds give legendary embers while any are left");
        // 这一档拿完了：先往低一档找
        let held:Vec<_>=Ember::ALL.into_iter().filter(|e|e.quality()==3).collect();
        assert!((0..500).all(|seed|offer_by_quality(seed,&held,true,true,None,[0,0,0,100]).unwrap().quality()==2));
        let mut all=vec![];while let Some(e)=offer_by_quality(all.len() as u64*13,&all,true,true,None,[0,0,85,15]) {all.push(e);}
        assert_eq!(all.len(),Ember::ALL.iter().filter(|e|!e.retired()).count());
    }
    #[test]
    fn battlemage_cuts_damage_by_the_higher_mind_stat_and_records_weapons() {
        assert_eq!(Ember::Battlemage.effect(),"可在铁匠处免费让 2 把近战武器\n获得智力或信仰补正\n普通+25／失色+10 时达 S 补正\n受到的伤害根据智力或信仰等级降低");
        assert!((battlemage_cut(40)-0.84).abs()<1e-6&&(battlemage_cut(80)-0.68).abs()<1e-6&&(battlemage_cut(0)-1.0).abs()<1e-6&&(battlemage_cut(500)-0.05).abs()<1e-6);
        let mut run=crate::Run::new(3,crate::Class::Astrologer);
        assert!(run.battlemage_convert(2000000,0).is_err(),"needs the ember");
        run.embers.push(Ember::Battlemage);
        run.battlemage_convert(2000000,0).unwrap();run.battlemage_convert(2000000,1).unwrap();assert_eq!(run.battlemage,vec![(2000000,1)],"switches the stat");
        assert!(run.battlemage_convert(3000000,2).is_err());
        for i in 1..BATTLEMAGE_WEAPONS as u32 {run.battlemage_convert(3000000+i*100,0).unwrap();}
        assert!(run.battlemage_convert(9000000,0).is_err(),"at most two weapons");
        assert_eq!(crate::Run::decode(&run.encode().unwrap()).unwrap().battlemage,run.battlemage);
        assert_eq!(run.battlemage.len(),2);
        for i in 2..BATTLEMAGE_MAX_SLOTS {run.battlemage.push((4000000+i as u32*100,0));}
        let mut old=crate::Run::decode(&run.encode().unwrap()).unwrap();
        assert_eq!(old.battlemage,run.battlemage);
        assert!(old.battlemage_convert(9000000,0).is_err());
        assert!(old.battlemage_convert(2000000,0).is_ok());
        assert!(Ember::Battlemage.quality()==3&&Ember::Battlemage.classes()==Some(&[crate::Class::Astrologer,crate::Class::Prophet][..]));
    }
    #[test]
    fn mercy_boosts_healing_incantations_for_clerics() {
        assert_eq!(Ember::Mercy.effect(),"治疗类祷告的回复量\n提高 50%");
        assert!(Ember::Mercy.quality()==2&&Ember::Mercy.classes()==Some(&[crate::Class::Prophet,crate::Class::Confessor][..]));
    }
    #[test]
    fn martyr_restores_fp_in_proportion_to_the_health_lost() {
        assert_eq!(Ember::Martyr.effect(),"受到伤害时回复专注\n失去最大生命的 1%\n回复最大专注的 2%");
        assert_eq!(martyr_fp(200,1000,150),60,"20% of health lost restores 40% of focus");
        assert_eq!(martyr_fp(5000,1000,150),150,"never more than the whole pool");
        assert_eq!((martyr_fp(0,1000,150),martyr_fp(100,0,150),martyr_fp(100,1000,0)),(0,0,0));
        assert!(Ember::Martyr.quality()==2&&Ember::Martyr.classes().is_none());
    }
    #[test]
    fn last_stand_is_a_berserker_ember_with_the_tuned_text() {
        assert_eq!(Ember::LastStand.effect(),"生命低于 40% 时\n韧性（强韧度）提高 200%");
        assert!(Ember::LastStand.quality()==2&&Ember::LastStand.classes()==Some(&[crate::Class::Vagabond,crate::Class::Hero][..])&&!Ember::LastStand.stacking());
    }
    #[test]
    fn harvest_scales_linearly_on_execution_kills_by_enemy_rank() {
        let held=[Ember::Harvest];let mut stacks=Stacks::default();
        assert!(stacks.gain(&held,Gain::Kill{rank:2,spirit:false}).is_empty(),"ordinary kills do not count");
        assert!(stacks.gain(&held,Gain::Critical).is_empty());
        assert_eq!(stacks.gain(&held,Gain::CriticalKill{rank:0}),vec![Ember::Harvest]);assert_eq!(stacks.harvest,2);
        stacks.gain(&held,Gain::CriticalKill{rank:1});stacks.gain(&held,Gain::CriticalKill{rank:2});assert_eq!(stacks.harvest,17);
        let hp=stacks.rates(Ember::Harvest).unwrap().hp;assert!((hp-1.17).abs()<1e-5,"linear on base hp: {hp}");
        assert!((stack_rates(Ember::Harvest,100).unwrap().hp-2.0).abs()<1e-5,"100 points is +100% (2.0x), not exponential");
        assert!(stack_rates(Ember::Harvest,u32::MAX).unwrap().hp.is_finite());
        assert_eq!(Ember::Harvest.stack_bonus(9).unwrap(),"最大生命 +9%");
        assert_eq!(stacks.bonus(Ember::Harvest).unwrap(),"最大生命 +17%");
        let restored:Stacks=serde_json::from_str(&serde_json::to_string(&stacks).unwrap()).unwrap();
        assert_eq!(restored,stacks);assert_eq!(restored.rates(Ember::Harvest),stacks.rates(Ember::Harvest));
        let mut legacy:Stacks=serde_json::from_str(r#"{"harvest":9}"#).unwrap();
        let old_hp=legacy.rates(Ember::Harvest).unwrap().hp;
        assert!((old_hp-1.09).abs()<1e-5);
        legacy.gain(&held,Gain::CriticalKill{rank:2});
        assert!((legacy.rates(Ember::Harvest).unwrap().hp-1.19).abs()<1e-5);
        let mut other=Stacks::default();assert!(other.gain(&[Ember::Chain],Gain::CriticalKill{rank:2}).is_empty(),"needs the ember");
        assert!(Ember::Harvest.stacking()&&Ember::Harvest.quality()==3&&Ember::Harvest.classes().is_none());
        assert_eq!(serde_json::to_string(&Stacks::default()).unwrap().contains("harvest"),false,"old saves stay unchanged");
    }
    #[test]
    fn pending_fool_rewards_migrate_from_the_original_pool() {
        use crate::{Class,Run,NodeKind,Phase,Reward};
        let mut changed=0;
        for seed in 0..24 {
            let mut run=Run::new(seed,Class::Fool);
            let Some(id)=run.nodes.iter().position(|n|n.kind==NodeKind::Elite) else{continue};
            run.debug_jump(id).unwrap();run.enter(id).unwrap();run.win_combat().unwrap();
            let old=before_bow_removal(&run,id).unwrap();
            assert!(!old.fool_only());
            if reward(&run,id)!=Some(old) {changed+=1;}
            if let Phase::Reward{offers,..}=&mut run.phase {*offers.last_mut().unwrap()=Reward::Ember(old);}
            let decoded=Run::decode(&serde_json::to_string(&run).unwrap()).unwrap();
            let Phase::Reward{ref offers,..}=decoded.phase else{panic!()};
            assert_eq!(*offers,decoded.offers_for_test(id));
        }
        assert!(changed>0);
    }
    #[test]
    fn pending_shadowblade_rewards_migrate_without_losing_owned_embers() {
        use crate::{Class,Run,NodeKind,Phase,Reward};
        let mut changed=0;
        for seed in 0..100 {
            let mut run=Run::new(seed,Class::Samurai);
            run.ember_rules=3;
            run.embers.push(Ember::HunterMark);
            let Some(id)=run.nodes.iter().position(|n|n.kind==NodeKind::Elite) else{continue};
            run.debug_jump(id).unwrap();run.enter(id).unwrap();run.win_combat().unwrap();
            let old=before_bow_removal(&run,id).unwrap();
            if old.excluded_for_shadowblade(run.class) {
                assert_ne!(reward(&run,id),Some(old));
                changed+=1;
            }else{
                assert_eq!(reward(&run,id),Some(old),"unrelated pending reward changed");
            }
            if let Phase::Reward{offers,..}=&mut run.phase {*offers.last_mut().unwrap()=Reward::Ember(old);}
            let saved=serde_json::to_string(&run).unwrap();
            let decoded=Run::decode(&saved).unwrap();
            assert!(decoded.embers.contains(&Ember::HunterMark));
            let Phase::Reward{ref offers,..}=decoded.phase else{panic!()};
            assert_eq!(*offers,decoded.offers_for_test(id));
        }
        assert!(changed>0);
    }
    #[test]
    fn shadowblade_drops_chests_and_furnace_exclude_bow_embers() {
        use crate::{Class,Run,NodeKind};
        let bows=[Ember::HunterMark,Ember::VenomFletch,Ember::PhysicalArrow,Ember::CrossFletch,Ember::LightString,Ember::HawkLeap,Ember::Seeker,Ember::Quiver];
        for rules in 0..=3 {
            let mut run=Run::new(42,Class::Samurai);
            run.ember_rules=rules;
            run.embers=Ember::ALL.into_iter().filter(|e|!bows.contains(e)).collect();
            assert!(crate::new_events::ember_furnace_offers(&run,0,None,true,true).is_empty());
            for id in 0..run.nodes.len() {
                assert!(reward(&run,id).is_none()&&chest_ember(&run,id).is_none());
            }
        }
        let mut run=Run::new(42,Class::DeadEye);
        for e in bows {
            run.embers=Ember::ALL.into_iter().filter(|&v|v!=e).collect();
            assert_eq!(crate::new_events::ember_furnace_offers(&run,0,None,true,true),vec![e]);
            for (id,node) in run.nodes.iter().enumerate(){
                if node.kind==NodeKind::Elite {assert_eq!(reward(&run,id),Some(e));}
                if node.kind==NodeKind::Chest {assert_eq!(chest_ember(&run,id),Some(e));}
            }
        }
        for e in [Ember::Footwork,Ember::Bloodlord,Ember::Frost,Ember::Breaker,Ember::Unseen] {
            assert!(e.fits(true,true,Some(Class::Samurai)));
        }
    }
    #[test]
    fn shadow_cards_are_exclusive_and_versioned() {
        use crate::{Class,Run};
        for class in [Class::Samurai,Class::Hero,Class::Fool] {
            let mut r=Run::new(42,class);
            let count=|r:&Run|run_pool(r,RewardPool::Current).iter().filter(|e|e.shadow_only()).count();
            assert_eq!(count(&r),if class==Class::Samurai {5}else{0});
            r.ember_rules=3;
            assert_eq!(count(&r),0);
        }
    }
    #[test]
    fn fool_cards_have_stable_ids_and_class_gates() {
        use crate::{Class,Run,NodeKind};
        let cards=&Ember::ALL[61..76];
        assert_eq!(cards.iter().filter(|e|e.quality()==3).count(),6);
        for (i,&e) in cards.iter().enumerate() {
            assert!(e.fool_only());
            assert_eq!((e.index(),e.emblem_index(),e.icon_index()),(62+i,62+i,9));
            for class in [Class::Fool,Class::Hero,Class::Samurai] {
                let mut run=Run::new(42,class);
                run.embers=Ember::ALL.into_iter().filter(|&v|v!=e).collect();
                let expected=(class==Class::Fool).then_some(e);
                for rules in [2,3] {
                    run.ember_rules=rules;
                    assert_eq!(crate::new_events::ember_furnace_offers(&run,0,None,false,false),expected.as_slice());
                    for (id,node) in run.nodes.iter().enumerate() {
                        if node.kind==NodeKind::Elite {assert_eq!(reward(&run,id),expected);}
                        if node.kind==NodeKind::Chest {assert_eq!(chest_ember(&run,id),expected);}
                    }
                }
            }
        }
    }
    #[test]
    fn class_embers_only_reach_their_own_classes() {
        use crate::Class;
        let general=Ember::ALL.iter().filter(|e|e.classes().is_none()).count();
        assert_eq!(general,24);
        for class in Class::PLAYABLE {
            let mut r=crate::Run::new(17,class);
            assert_eq!(Ember::ShieldParry.class_ember_allowed(&r),matches!(class,Class::Vagabond|Class::Samurai));
            assert_eq!(Ember::Wellspring.class_ember_allowed(&r),matches!(class,Class::Astrologer|Class::Prophet));
            assert!(Ember::AshLegacy.class_ember_allowed(&r));
            r.ember_rules=6;
            assert!(!Ember::AshLegacy.class_ember_allowed(&r));
            r.ember_rules=3;
            assert!(!Ember::Wellspring.class_ember_allowed(&r));
        }
        assert_eq!(Ember::Thorns.classes(),Some(&[Class::Vagabond,Class::Hero][..]));
        assert_eq!(Ember::LastStand.classes(),Some(&[Class::Vagabond,Class::Hero][..]));
        assert_eq!(Ember::Chain.classes(),Some(&[Class::Vagabond,Class::Hero,Class::Samurai][..]));
        assert!(Ember::Arts.classes().is_none()&&Ember::Frenzy.classes().is_none()&&Ember::Martyr.classes().is_none());
        assert_eq!(Ember::Bulwark.classes(),Some(&[Class::Vagabond][..]));
        for class in Class::PLAYABLE {
            let mut drawn=vec![];
            while let Some(e)=offer(drawn.len() as u64*29,&drawn,true,true,Some(class)) {
                assert!(e.classes().is_none_or(|c|c.contains(&class)),"{class:?} drew {e:?}");drawn.push(e);
            }
            let own=Ember::ALL.iter().filter(|e|!e.retired()&&e.classes().is_some_and(|c|c.contains(&class))).count();
            assert_eq!(drawn.len(),general+own,"{class:?}");assert!(own>=2);
        }
        assert!(Ember::ALL.iter().all(|e|!e.needs_spirit()||e.classes()==Some(&[Class::Confessor][..])));
        assert!(Ember::ALL.iter().all(|e|!e.needs_casting()||e.classes()==Some(&[Class::Astrologer,Class::Prophet][..])));
        // 新旅程按职业限制，旧存档（余烬规则 2）不限
        let mut run=crate::Run::new(7,Class::Hero);assert_eq!(class_pool(&run),Some(Class::Hero));
        run.ember_rules=2;assert_eq!(class_pool(&run),None);
    }
    #[test]
    fn offers_skip_held_embers_and_run_out_cleanly() {
        let mut held=vec![];
        for _ in 0..Ember::ALL.iter().filter(|e|!e.retired()).count() {let e=offer(held.len() as u64*31,&held,true,true,None).unwrap();assert!(!held.contains(&e));held.push(e);}
        assert_eq!(offer(1,&held,true,true,None),None);
        assert_eq!(offer(5,&[],true,true,None),offer(5,&[],true,true,None));
        // 没有骨灰、也没有法杖圣印记时只出 72 枚（不分职业时），抽完就没有了
        let mut plain=vec![];
        while let Some(e)=offer(plain.len() as u64*17,&plain,false,false,None) {assert!(!e.needs_spirit()&&!e.needs_casting());plain.push(e);}
        assert_eq!(plain.len(),72);
    }
    #[test]
    fn deathflame_checks_health_before_the_hit() {
        assert_eq!(deathflame_damage(301,1000,300),300);
        assert_eq!(deathflame_damage(300,1000,240),300);
        assert_eq!(deathflame_damage(1,1000,100),125);
        assert_eq!(deathflame_damage(0,1000,100),100);
        assert_eq!(deathflame_damage(1,0,100),100);
        assert_eq!(deathflame_damage(1,1000,0),0);
        assert_eq!(deathflame_damage(1,i32::MAX,i32::MAX),i32::MAX);
    }
    #[test]
    fn enemy_damage_is_capped_for_bosses() {
        assert_eq!(enemy_damage(10000,DEATHFLAME_PERCENT,false),800);
        assert_eq!(enemy_damage(10000,DEATHFLAME_PERCENT,true),100);
        assert_eq!(thorns_damage(400,10000,false),160);assert_eq!(thorns_damage(4000,10000,true),100);
        assert_eq!(enemy_damage(-5,DEATHFLAME_PERCENT,false),0);
    }
    #[test]
    fn member_strikes_need_the_matching_ember() {
        let held=[Ember::Bloodlord,Ember::Deathflame,Ember::Thorns,Ember::HunterMark,Ember::VenomFletch];
        assert!(Strike::Buildup{slot:0,ember:Ember::Bloodlord}.valid(&held));
        assert!(!Strike::Buildup{slot:0,ember:Ember::Frost}.valid(&held),"frost not held");
        assert!(!Strike::Buildup{slot:0,ember:Ember::Deathflame}.valid(&held),"not a buildup ember");
        assert!(Strike::Wound{slot:1,ember:Ember::Deathflame}.valid(&held));
        assert!(!Strike::Wound{slot:1,ember:Ember::Bloodlord}.valid(&held),"bloodlord does not wound");
        assert!(!Strike::Wound{slot:1,ember:Ember::Echo}.valid(&held));
        assert!(Strike::Thorns{slot:2,taken:300}.valid(&held));
        assert!(!Strike::Thorns{slot:2,taken:0}.valid(&held)&&!Strike::Thorns{slot:2,taken:THORNS_TAKEN_LIMIT+1}.valid(&held));
        assert!(Strike::Mark{slot:3}.valid(&held)&&!Strike::Mark{slot:3}.valid(&[Ember::Bloodlord]));
        assert!(Strike::Venom{slot:4,kind:0}.valid(&held)&&Strike::Venom{slot:4,kind:3}.valid(&held)&&!Strike::Venom{slot:4,kind:4}.valid(&held)&&!Strike::Venom{slot:4,kind:1}.valid(&[Ember::Bloodlord]));
        assert!(Ember::ALL.into_iter().filter(|e|e.affects_enemies()).all(|e|wound_percent(e).is_some()||matches!(e,Ember::Bloodlord|Ember::Frost|Ember::Thorns|Ember::OathShock|Ember::HunterMark|Ember::VenomFletch)),"every enemy-side ember can be requested");
    }
    #[test]
    fn embers_show_up_in_combat_rewards_and_persist() {
        use crate::{Class,NodeKind,Phase,Reward,Run};
        let (mut elites,mut monsters,mut monster_embers)=(0,0,0);
        for seed in 0..400 {
            let mut run=Run::new(seed,Class::Samurai);
            for (id,node) in run.nodes.clone().iter().enumerate() {
                let ember=reward(&run,id);
                match node.kind {
                    NodeKind::Elite=>{elites+=1;assert!(ember.is_some());},
                    NodeKind::Monster=>{monsters+=1;if ember.is_some(){monster_embers+=1;}},
                    _=>assert!(ember.is_none()),
                }
            }
            let id=run.available()[0];run.enter(id).unwrap();run.win_combat().unwrap();
            let Phase::Reward{offers,..}=run.phase.clone() else{panic!()};
            assert_eq!(Run::decode(&run.encode().unwrap()).unwrap(),run);
            if let Some(index)=offers.iter().position(|r|matches!(r,Reward::Ember(_))) {
                let Reward::Ember(ember)=offers[index] else{unreachable!()};
                assert_eq!(index,offers.len()-1);
                run.claim_reward(index).unwrap();assert_eq!(run.embers,vec![ember]);
                assert_eq!(Run::decode(&run.encode().unwrap()).unwrap(),run);
                for later in 0..run.nodes.len() {assert_ne!(reward(&run,later),Some(ember),"held embers never repeat");}
                let mut twice=run.clone();twice.embers.push(ember);assert!(twice.validate().is_err());
            }
        }
        assert!(elites>0);
        let rate=monster_embers as f64/monsters as f64;assert!((0.18..0.32).contains(&rate),"monster ember rate {rate}");
        let mut old=Run::new(3,Class::Samurai);old.ember_rewards=false;
        assert!((0..old.nodes.len()).all(|id|reward(&old,id).is_none()));
        let mut json:serde_json::Value=serde_json::from_str(&Run::new(3,Class::Samurai).encode().unwrap()).unwrap();
        json.as_object_mut().unwrap().remove("ember_rewards");
        assert!(!Run::decode(&json.to_string()).unwrap().ember_rewards,"saves from before embers keep their reward pages");
    }
    #[test]
    fn summon_embers_need_a_spirit_ash() {
        use crate::{Class,Run};
        let (mut plain,mut summoner)=(0,0);
        for seed in 0..300 {
            let mut run=Run::new(seed,Class::Samurai);
            for id in 0..run.nodes.len() {if reward(&run,id).is_some_and(Ember::needs_spirit) {plain+=1;}}
            run.claimed_items.push(0x40000000|232000);// 离群野狼的骨灰
            assert!(carries_spirit(&run));
            // 新旅程：召唤流余烬只有召唤师抽得到，影刃捡到骨灰也没有
            for id in 0..run.nodes.len() {if reward(&run,id).is_some_and(Ember::needs_spirit) {plain+=1;}}
            let mut old=run.clone();old.ember_rules=2;
            for id in 0..old.nodes.len() {if reward(&old,id).is_some_and(Ember::needs_spirit) {summoner+=1;}}
            let confessor=Run::new(seed,Class::Confessor);
            for id in 0..confessor.nodes.len() {if reward(&confessor,id).is_some_and(Ember::needs_spirit) {summoner+=1;}}
        }
        assert_eq!(plain,0,"no summon embers without a spirit ash, nor for other classes in new runs");
        assert!(summoner>0);
    }
    #[test]
    fn chest_rooms_grant_one_random_ember() {
        use crate::{Class,NodeKind,Phase,Run};
        let mut seen=std::collections::HashSet::new();let mut checked=0;
        for seed in 0..80 {
            let run=Run::new(seed,Class::Samurai);
            for id in (0..run.nodes.len()).filter(|id|run.nodes[*id].kind==NodeKind::Chest) {
                let ember=chest_ember(&run,id).unwrap();
                assert!(!ember.needs_spirit()&&!ember.needs_casting(),"gates still apply");
                assert_eq!(chest_ember(&run,id),Some(ember),"same chest, same ember");
                seen.insert(ember);checked+=1;
            }
            assert!(run.nodes.iter().enumerate().filter(|(_,n)|n.kind!=NodeKind::Chest).all(|(id,_)|chest_ember(&run,id).is_none()));
        }
        assert!(checked>20&&seen.len()>8,"random across chests");
        // 领取：进背包、节点结束；拿完了就没有，宝箱照旧给物品；旧存档（余烬规则 1）不变
        // 照正常路线走到第一个宝箱房
        let (mut run,chest)=(0..60).find_map(|seed|{
            let mut run=Run::new(seed,Class::Samurai);
            for _ in 0..run.floors()-1 {
                let available=run.available();
                let id=available.iter().copied().find(|id|run.nodes[*id].kind==NodeKind::Chest).unwrap_or(available[0]);
                run.enter(id).unwrap();
                match run.nodes[id].kind {
                    NodeKind::Chest=>return Some((run,id)),
                    NodeKind::Monster|NodeKind::Elite=>{run.win_combat().unwrap();run.decline_reward().unwrap();},
                    NodeKind::Camp=>run.leave_camp().unwrap(),NodeKind::Shop=>run.leave_shop().unwrap(),
                    NodeKind::Event=>run.resolve_event(false).unwrap(),_=>return None,
                }
            }
            None
        }).unwrap();
        assert_eq!(run.phase,Phase::Node{id:chest});
        let expected=chest_ember(&run,chest).unwrap();
        let mut opened=run.clone();assert_eq!(opened.claim_chest_ember().unwrap(),Some(expected));
        assert_eq!(opened.embers,vec![expected]);assert!(!matches!(opened.phase,Phase::Node{..}),"the chest node is finished");
        assert_eq!(Run::decode(&opened.encode().unwrap()).unwrap(),opened);
        run.embers.clear();let mut full=run.clone();full.embers=Ember::ALL.into_iter().filter(|e|e.fits(false,false,class_pool(&run))).collect();
        assert_eq!(full.claim_chest_ember().unwrap(),None);assert_eq!(full.phase,Phase::Node{id:chest},"nothing changes without an ember");
        let mut old=run.clone();old.ember_rules=1;assert_eq!(old.claim_chest_ember().unwrap(),None);
    }
    #[test]
    fn mage_embers_need_a_staff_or_seal() {
        use crate::{Class,Run};
        let (mut warrior,mut picked_up,mut casters)=(0,0,0);
        for seed in 0..300 {
            let mut run=Run::new(seed,Class::Samurai);
            assert!(!carries_catalyst(&run));
            for id in 0..run.nodes.len() {if reward(&run,id).is_some_and(Ember::needs_casting) {warrior+=1;}}
            run.casting_tools=Some([false,true]);
            assert!(carries_catalyst(&run));
            // 新旅程：法师余烬只有星辉术士、祷誓者抽得到；旧规则（余烬规则 2）捡到法杖的影刃照旧能抽到
            for id in 0..run.nodes.len() {if reward(&run,id).is_some_and(Ember::needs_casting) {warrior+=1;}}
            run.ember_rules=2;
            for id in 0..run.nodes.len() {if reward(&run,id).is_some_and(Ember::needs_casting) {picked_up+=1;}}
            for class in [Class::Astrologer,Class::Prophet] {
                let run=Run::new(seed,class);
                for id in 0..run.nodes.len() {if reward(&run,id).is_some_and(Ember::needs_casting) {casters+=1;}}
            }
        }
        assert_eq!(warrior,0,"no mage embers without a catalyst");
        assert!(picked_up>0&&casters>0);
        let mut plain=vec![];
        while let Some(e)=offer(plain.len() as u64*17,&plain,true,false,None) {assert!(!e.needs_casting());plain.push(e);}
        assert_eq!(plain.len(),Ember::ALL.iter().filter(|e|!e.retired()&&!e.needs_casting()).count());
        assert!(Ember::ALL.into_iter().filter(|e|e.needs_casting()).all(|e|e.quality()==if matches!(e,Ember::Meditation|Ember::Convergence) {3}else{2}&&!e.needs_spirit()&&!e.affects_enemies()));
    }
    #[test]
    fn chain_room_limit_survives_reload_and_preserves_total() {
        let held=[Ember::Chain];
        let mut stacks=Stacks::default();
        for _ in 0..9 {stacks.gain_in_room(&held,Gain::Critical,(42,0,3));}
        assert_eq!(stacks.chain,3);
        let mut stacks:Stacks=serde_json::from_str(&serde_json::to_string(&stacks).unwrap()).unwrap();
        assert!(stacks.gain_in_room(&held,Gain::Critical,(42,0,3)).is_empty());
        for _ in 0..8 {stacks.gain_in_room(&held,Gain::Critical,(42,0,4));}
        assert_eq!(stacks.chain,6);
        stacks.gain_in_room(&held,Gain::Critical,(42,1,4));
        assert_eq!(stacks.chain,7);
        let mut old:Stacks=serde_json::from_str(r#"{"chain":50}"#).unwrap();
        for _ in 0..8 {old.gain_in_room(&held,Gain::Critical,(42,0,3));}
        assert_eq!(old.chain,53);
        let mut empty=Stacks::default();
        for _ in 0..8 {empty.gain_in_room(&[],Gain::Critical,(42,0,3));}
        assert_eq!(empty.gain_in_room(&held,Gain::Critical,(42,0,3)),vec![Ember::Chain]);
    }
    #[test]
    fn stacks_grow_only_from_their_own_events_without_a_cap() {
        let mut stacks=Stacks::default();
        assert!(stacks.gain(&[Ember::Frenzy],Gain::Critical).is_empty());assert!(stacks.is_empty(),"no stacking ember held");
        let held=[Ember::SoulEater,Ember::Chain,Ember::Godslayer,Ember::SpiritKeeper];
        for _ in 0..4 {assert_eq!(stacks.gain(&held,Gain::Kill{rank:0,spirit:false}),vec![Ember::SoulEater]);}
        assert_eq!(stacks.gain(&held,Gain::Kill{rank:0,spirit:false}),vec![Ember::SoulEater]);
        assert_eq!(stacks.gain(&held,Gain::Kill{rank:2,spirit:true}),vec![Ember::SoulEater,Ember::SpiritKeeper]);
        assert_eq!((stacks.level(Ember::SoulEater),stacks.level(Ember::SpiritKeeper)),(15,1));
        assert_eq!(stacks.gain(&held,Gain::Kill{rank:1,spirit:false}),vec![Ember::SoulEater],"18 souls in total");
        assert_eq!(stacks.gain(&held,Gain::Critical),vec![Ember::Chain]);
        assert_eq!(stacks.gain(&held,Gain::Slain),vec![Ember::Godslayer]);
        for _ in 0..100 {for event in [Gain::Kill{rank:2,spirit:true},Gain::Critical,Gain::Slain] {stacks.gain(&held,event);}}
        assert_eq!(held.map(|e|stacks.level(e)),[1018,101,101,101],"no cap");
        assert_eq!(stacks.gain(&held,Gain::Critical),vec![Ember::Chain]);
        assert!(Ember::ALL.iter().all(|e|e.stacking()==e.stack_bonus(1).is_some()));
        assert_eq!(Ember::SoulEater.stack_bonus(1).unwrap(),"攻击 +0.6%");
        assert_eq!(Ember::SoulEater.stack_bonus(5).unwrap(),"攻击 +3%");
        assert_eq!(Ember::Godslayer.stack_bonus(8).unwrap(),"最大生命 +40%、攻击 +32%");
        assert_eq!(Ember::Chain.stack_bonus(50).unwrap(),"致命一击伤害 +250%");
        assert_eq!(Ember::SpiritKeeper.stack_bonus(10).unwrap(),"召唤物伤害 +20%、受到的伤害 -10%");
        let fifty=stack_rates(Ember::SpiritKeeper,50).unwrap();
        assert_eq!(fifty.attack,2.0);
        assert!((fifty.cut-0.605006).abs()<0.00001);
        let deep=stack_rates(Ember::SpiritKeeper,500).unwrap();assert!((deep.cut-0.0065705).abs()<0.00001);
        assert_eq!(stack_rates(Ember::SoulEater,0).unwrap(),Rates{attack:1.0,hp:1.0,cut:1.0});
        let mut full=Stacks{chain:u32::MAX,..Default::default()};assert!(full.gain(&held,Gain::Critical).is_empty(),"saturates instead of overflowing");
    }
    #[test]
    fn buffed_ember_values_and_growth_match_the_requested_balance() {
        assert_eq!((SOUL_POINTS,SOUL_STEP_PERMILLE),(1,6));
        assert_eq!((SLAYER_HP_PERCENT,SLAYER_ATTACK_PERCENT),(5,4));
        assert_eq!(EXECUTION_SECONDS,10);
        assert_eq!((CHAIN_STEP_PERCENT,CHAIN_ROOM_LIMIT),(5,3));
        assert_eq!(HARVEST_POINTS,[2,5,10]);
        assert_eq!(u32::from(FRENZY_STACKS)*FRENZY_STEP_PERCENT,80);
        assert_eq!(BUILDUP,40);
        assert_eq!((BARRIER_CUT_PERCENT,MOON_ATTACK_PERCENT),(50,30));
        assert_eq!((SPIRIT_REVIVE_SECONDS,SPIRIT_FEAST_HEAL_PERCENT,SPIRIT_FEAST_FP_PERCENT,SPIRIT_SHARE_PERCENT),(5,20,20,50));
        assert_eq!(wound_percent(Ember::SpiritBurst),None);
        assert_eq!(BOSS_CAP_PERCENT,1,"the existing boss cap is unchanged");
        let mut stacks=Stacks::default();
        for _ in 0..5 {stacks.gain(&[Ember::SoulEater],Gain::Kill{rank:0,spirit:false});}
        assert_eq!(stacks.level(Ember::SoulEater),5);
        assert!((stacks.rates(Ember::SoulEater).unwrap().attack-1.03).abs()<1e-6);
        for (rank,expected) in [(0,1.02),(1,1.05),(2,1.10)] {
            let mut stacks=Stacks::default();stacks.gain(&[Ember::Harvest],Gain::CriticalKill{rank});
            assert!((stacks.rates(Ember::Harvest).unwrap().hp-expected).abs()<1e-6);
        }
    }
    #[test]
    fn oath_rewards_and_shock_are_scoped() {
        let mut run=crate::Run::new(1,crate::Class::Vagabond);
        let count=|r:&crate::Run|run_pool(r,RewardPool::Current).into_iter().filter(|e|e.oath_only()&&e.quality()==2).count();
        assert_eq!(count(&run),3);
        run.ember_rules=4;
        assert_eq!(count(&run),0);
        let shock=Strike::Shock{slot:0,damage:600};
        assert!(shock.valid(&[Ember::OathShock]));
        assert!(!shock.valid(&[Ember::OathCharge]));
    }
    #[test]
    fn card_text_uses_the_tuned_numbers() {
        assert_eq!(Ember::Miquella.effect(),"造成伤害的 6%\n转为生命");
        assert_eq!(Ember::SpiritKeeper.effect(),"召唤物击倒敌人叠一层\n每层召唤物伤害 +2%\n受到的伤害 -1%（逐层乘算）\n层数不设上限，整局保留");
        assert_eq!(Ember::Execution.effect(),"致命一击后 10 秒内\n精力消耗 -50%");
        assert_eq!(Ember::Barrier.effect(),"施放法术或祷告时\n受到的伤害降低 50%");
        assert_eq!(Ember::FullMoon.effect(),"专注不低于 70% 时\n造成的伤害提高 30%");
        assert_eq!(Ember::SpiritResonance.effect(),"召唤物在场时\n你造成的伤害 +40%");
        assert_eq!(Ember::Arts.effect(),"战技伤害 +20%\n战技消耗的专注与精力 -15%");
        assert!(Ember::Arts.quality()==2&&!Ember::Arts.needs_spirit()&&!Ember::Arts.needs_casting()&&ARTS_STAMINA_CUT_PERCENT==15);
        assert_eq!(Ember::Chain.quality(),3);
        assert!(Ember::Pouch.quality()==2&&!Ember::Pouch.needs_spirit()&&!Ember::Pouch.needs_casting()&&!Ember::Pouch.affects_enemies());
        assert_eq!(Ember::Bulwark.effect(),"大盾举盾时不再消耗精力");
        assert!(Ember::Bulwark.quality()==3&&!Ember::Bulwark.needs_spirit()&&!Ember::Bulwark.needs_casting());
        assert_eq!(Ember::Breaker.effect(),"敌人触发异常时\n下一次攻击可以使敌人失衡");
        assert!(Ember::Breaker.quality()==3&&!Ember::Breaker.needs_spirit()&&!Ember::Breaker.needs_casting());
        assert!(Ember::SpiritResonance.needs_spirit()&&Ember::SpiritResonance.quality()==3&&!Ember::SpiritResonance.affects_enemies());
        assert_eq!(Ember::Frenzy.effect(),"每次命中攻击 +2%，最多 +80%\n受伤时清零");
        assert_eq!(Ember::SpiritCommand.name(),"孤王的契约");
        assert_eq!(Ember::SpiritCommand.effect(),"场上仅有 1 组召唤物时\n召唤物伤害 +30%，减伤 20%");
        assert_eq!(Ember::SpiritLink.effect(),"召唤物在场时\n你受到伤害的 50%\n改由召唤物承受");
        assert!(Ember::ALL.iter().all(|e|e.effect().lines().all(|l|l.chars().count()<=20)),"card lines must fit");
    }
}
