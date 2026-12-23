//! 职业传承：局外养成，不加数值。每个职业单独累计熟练度经验，升级后解锁新的开局护符，
//! 可以用来替换这个职业默认的开局护符；开局时把选用的护符写进 Run，所以更换从下一局开始生效。
use serde::{Deserialize,Serialize};
use crate::{Class,Phase,Run,RuleResult,journal::Record};

pub const MAX_LEVEL:u8=10;
/// 召唤师默认的开局护符：祖灵角（击倒敌人回复专注，给召唤用）
pub const DEFAULT_TALISMAN:u32=6110;
/// 每个职业默认的开局护符：按打法挑的原版基础护符，强度与祖灵角同档
pub fn default_talisman(class:Class)->u32 {
    match class {
        Class::Vagabond=>1210,   // 守誓骑士：大山羊护符（强韧度）
        Class::Hero=>2180,       // 狂战士：钩爪护符（跳跃攻击）
        Class::Samurai=>5030,    // 影刃：掠夺浮雕坠饰（击倒敌人回复生命）
        Class::Astrologer=>1010, // 星辉术士：蓝琥珀链坠（专注上限）
        Class::Prophet=>5020,    // 祷誓者：恩惠露滴护符（缓慢回复生命）
        Class::Confessor=>DEFAULT_TALISMAN, // 召唤师：祖灵角
        Class::DeadEye=>2100,     // 死瞳：远箭护符（弓的射程）
        Class::Fool=>6010,        // 愚者：隐身面纱（窃影潜行）
    }
}
/// 新开局护符的解锁等级（与 talismans() 的第 2～5 项对应）
pub const UNLOCKS:[u8;4]=[1,3,6,10];
/// 每个职业可选的开局护符（护符编号），第一项是这个职业默认的护符（default_talisman），其余按 UNLOCKS 的等级解锁。
/// 都是原版的基础护符，按职业的打法挑选，强度与祖灵角同档
pub fn talismans(class:Class)->[u32;5] {
    // 按强度从弱到强排：越强的越晚解锁（Lv1、3、6、10）
    let unlocks=match class {
        Class::Vagabond=>[2200,4100,4000,1150],   // 守誓骑士：曲剑护符、大盾护符、龙徽盾护符、绿龟护符
        Class::Hero=>[2070,2190,2130,2040],       // 狂战士：大槌护符、咆哮链坠、斧护符、红羽七刃剑
        Class::Samurai=>[2150,5050,2090,2080],    // 影刃：硬箭护符、染红凶刀、短剑护符、带翼剑徽章
        Class::Astrologer=>[5060,3000,6020,2110], // 星辉术士：染蓝凶刀、魔法师球护符、卡利亚徽章、蓝色舞娘
        Class::Prophet=>[6020,3060,3040,4090],    // 祷誓者：卡利亚徽章、古王护符、信徒的立誓布、献斗盾护符
        Class::Confessor=>[6010,3040,4000,1150],  // 召唤师：隐身面纱、信徒的立誓布、龙徽盾护符、绿龟护符
        Class::DeadEye=>[1020,2060,2150,1250],     // 死瞳：绿琥珀链坠、矛护符、硬箭护符、米莉森的义手
        Class::Fool=>[1010,6110,6020,4000],        // 愚者：蓝琥珀链坠、祖灵角、卡利亚徽章、龙徽盾护符
    };
    [default_talisman(class),unlocks[0],unlocks[1],unlocks[2],unlocks[3]]
}
/// 第 index 个开局护符的解锁等级（默认护符为 0）
pub fn unlock_level(index:usize)->u8 {if index==0 {0}else{UNLOCKS[index-1]}}
/// 一个职业的传承：熟练度经验与选用的开局护符（0 表示这个职业默认的护符）
#[derive(Clone,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default)]
pub struct ClassLegacy {pub xp:u32,pub talisman:u32}
/// 从 level 升到 level+1 需要的经验
pub fn next_xp(level:u8)->u32 {100+25*u32::from(level)}
impl ClassLegacy {
    /// (等级, 本级已有经验, 本级所需经验)；满级时后两项为 0
    pub fn progress(&self)->(u8,u32,u32) {
        let (mut level,mut left)=(0u8,self.xp);
        while level<MAX_LEVEL&&left>=next_xp(level) {left-=next_xp(level);level+=1;}
        if level==MAX_LEVEL {(level,0,0)}else{(level,left,next_xp(level))}
    }
    pub fn level(&self)->u8 {self.progress().0}
    pub fn unlocked(&self,class:Class,talisman:u32)->bool {
        talismans(class).iter().position(|id|*id==talisman).is_some_and(|i|self.level()>=unlock_level(i))
    }
    /// 开局实际使用的护符：选用的护符已解锁时用它，否则用这个职业默认的护符
    pub fn chosen(&self,class:Class)->u32 {if self.talisman!=0&&self.unlocked(class,self.talisman) {self.talisman}else{default_talisman(class)}}
    pub fn choose(&mut self,class:Class,talisman:u32)->Result<(),&'static str> {
        if !talismans(class).contains(&talisman) {return Err("这个职业不能选用这枚护符");}
        if !self.unlocked(class,talisman) {return Err("熟练度不足，尚未解锁");}
        self.talisman=if talisman==default_talisman(class) {0}else{talisman};Ok(())
    }
}
/// 可在局外养成自选的大卢恩（开局自动发放入包并装备到「大卢恩」槽位，配合卢恩弯弧触发恩惠）
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct GreatRune {pub id:u32,pub name:&'static str,pub summary:&'static str}
pub const GREAT_RUNES:[GreatRune;6]=[
    GreatRune{id:191,name:"葛瑞克的大卢恩",summary:"全能力值 +5"},
    GreatRune{id:192,name:"拉塔恩的大卢恩",summary:"最大生命、专注、精力 +15%"},
    GreatRune{id:193,name:"蒙葛特的大卢恩",summary:"最大生命 +25%"},
    GreatRune{id:194,name:"拉卡德的大卢恩",summary:"打倒敌人时回复生命"},
    GreatRune{id:195,name:"蒙格的大卢恩",summary:"赋予召唤物鲜血赐福，周围出血时强化攻击"},
    GreatRune{id:196,name:"玛莲妮亚的大卢恩",summary:"受伤后攻击可夺回失去血量，圣杯瓶回复量降低"},
];
pub fn great_rune(id:u32)->Option<&'static GreatRune> {GREAT_RUNES.iter().find(|r|r.id==id)}
/// 一个角色存档下全部职业的传承
#[derive(Clone,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default)]
pub struct Legacy {
    pub classes:Vec<(Class,ClassLegacy)>,
    pub training:crate::weapon_training::Training,
    pub great_rune:u32,
    pub inscriptions:crate::inscription::Inscriptions,
}
impl Legacy {
    pub fn training_balance(&self)->u32 {
        self.classes.iter().fold(0u32,|n,(_,c)|n.saturating_add(c.xp))
            .saturating_sub(self.training.spent())
            .saturating_sub(self.inscriptions.spent_points())
    }
    /// 特质所在的那一层是否已达到职业熟练度门槛
    pub fn trait_unlocked(&self,id:u8)->bool {
        crate::inscription::trait_by_id(id).is_some_and(|t|self.get(t.class).level()>=t.unlock_level())
    }
    pub fn learn_trait(&mut self,id:u8)->Result<(),&'static str> {
        let level=crate::inscription::trait_by_id(id).map_or(0,|t|self.get(t.class).level());
        let balance=self.training_balance();
        self.inscriptions.learn_trait(id,level,balance)
    }
    pub fn toggle_trait(&mut self,id:u8)->Result<bool,&'static str> {
        self.inscriptions.toggle_trait(id)
    }
    pub fn toggle_core(&mut self,id:u8)->Result<bool,&'static str> {
        self.inscriptions.toggle_core(id)
    }
    pub fn upgrade_core(&mut self,id:u8)->Result<u8,&'static str> {
        let balance=self.training_balance();
        self.inscriptions.upgrade_core(id,balance)
    }
    pub fn inscription_modifiers(&self)->crate::inscription::Modifiers {
        self.inscriptions.modifiers()
    }
    pub fn upgrade_training(&mut self,kind:u8)->Result<(),&'static str> {
        self.raise_training(kind)?;
        if !self.training.enabled.contains(&kind){self.training.enabled.push(kind);}
        Ok(())
    }
    pub fn upgrade_training_for(&mut self,class:Class,kind:u8)->Result<(),&'static str> {
        self.raise_training(kind)?;
        if !self.training.enabled_for(class).contains(&kind){self.training.toggle_for(class,kind)?;}
        Ok(())
    }
    fn raise_training(&mut self,kind:u8)->Result<(),&'static str> {
        if !crate::weapon_training::known(kind){return Err("无效的武器类型");}
        let cost=self.training.cost_for(kind).ok_or("此类武器偏好已满级")?;
        if self.training_balance()<cost{return Err("传承点不足");}
        if let Some(p)=self.training.levels.iter_mut().find(|p|p.kind==kind){p.level+=1;}
        else {self.training.levels.push(crate::weapon_training::Preference{kind,level:1});}
        Ok(())
    }
    pub fn get(&self,class:Class)->ClassLegacy {self.classes.iter().find(|(c,_)|*c==class).map(|(_,l)|l.clone()).unwrap_or_default()}
    pub fn get_mut(&mut self,class:Class)->&mut ClassLegacy {
        if let Some(i)=self.classes.iter().position(|(c,_)|*c==class) {return &mut self.classes[i].1;}
        self.classes.push((class,ClassLegacy::default()));&mut self.classes.last_mut().unwrap().1
    }
    pub fn choose_great_rune(&mut self,id:u32)->Result<(),&'static str> {
        if id!=0&&great_rune(id).is_none() {return Err("无效的大卢恩");}
        self.great_rune=id;Ok(())
    }
    pub fn encode(&self)->String {serde_json::to_string(self).unwrap_or_default()}
    /// 逐条读取：职业重做前的旧职业（已移除）跳过，其余职业的熟练度保留
    pub fn decode(text:&str)->Self {
        let Ok(value)=serde_json::from_str::<serde_json::Value>(text) else{return Self::default();};
        let classes=value.get("classes").and_then(|v|v.as_array()).map_or_else(Vec::new,|entries|entries.iter()
            .filter_map(|entry|serde_json::from_value::<(Class,ClassLegacy)>(entry.clone()).ok()).collect());
        let mut training=value.get("training").and_then(|v|serde_json::from_value::<crate::weapon_training::Training>(v.clone()).ok()).filter(|t|t.valid()).unwrap_or_default();
        training.migrate();
        let great_rune=value.get("great_rune").and_then(|v|v.as_u64()).and_then(|v|u32::try_from(v).ok()).filter(|&id|great_rune(id).is_some()).unwrap_or(0);
        let mut inscriptions=value.get("inscriptions").and_then(|v|serde_json::from_value::<crate::inscription::Inscriptions>(v.clone()).ok()).unwrap_or_default();
        inscriptions.sanitize();
        Self{classes,training,great_rune,inscriptions}
    }
    /// 记一局结算：给这一局的职业加经验，返回变化（调试旅程不计）
    pub fn award(&mut self,record:&Record)->Option<Gain> {
        let xp=earned(record);
        if xp==0 {return None;}
        let entry=self.get_mut(record.class);
        let before=entry.level();entry.xp=entry.xp.saturating_add(xp);
        Some(Gain{class:record.class,xp,before,after:entry.level()})
    }
}
/// 一局结算带来的熟练度变化
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Gain {pub class:Class,pub xp:u32,pub before:u8,pub after:u8}
impl Gain {
    /// 这次升级新解锁的开局护符
    pub fn unlocked(&self)->Vec<u32> {
        talismans(self.class).into_iter().enumerate().filter(|(i,_)|*i>0&&(self.before+1..=self.after).contains(&unlock_level(*i))).map(|(_,id)|id).collect()
    }
}
/// 一局的熟练度经验：打赢的普通战 8、精英 20、Boss 按幕 50 / 100 / 150，抵达第二、三幕 +40 / +120（累计），登顶 +150（登顶后继续深入也算）；
/// 苦难律法每 2 分再加 1%（最多 +150%）。调试旅程为 0
pub fn earned(record:&Record)->u32 {
    if record.debug {return 0;}
    let fights:u32=if record.fights.is_empty() {record.battles*8} else {
        record.fights.iter().filter(|f|f.won).map(|f|match f.kind.as_str() {"精英"=>20,"Boss"=>50*u32::from(f.act.clamp(1,3)),_=>8}).sum()
    };
    let acts=match record.act {0|1=>0,2=>40,_=>120};
    let won=if record.summited() {150}else{0};
    let base=fights+acts+won;
    base+base*record.law.score().min(300)/200
}
impl Run {
    /// 开局护符：只能在第一幕起点、尚未行动时设置，必须是这个职业的可选护符
    pub fn set_start_talisman(&mut self,talisman:u32)->RuleResult<()> {
        if !talismans(self.class).contains(&talisman) {return Err("开局护符无效".into());}
        if self.act!=1||!self.visited.is_empty()||self.phase!=Phase::Map {return Err("开局护符只能在开局时选择".into());}
        self.start_talisman=talisman;Ok(())
    }
    /// 已经带在身上的开局护符（旧存档为 0，表示随身的祖灵角，不影响奖励）
    pub fn valid_start_talisman(&self)->bool {self.start_talisman==0||self.start_talisman==DEFAULT_TALISMAN||talismans(self.class).contains(&self.start_talisman)}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::{Fight, Outcome};
    #[test]
    fn old_default_talisman_saves_load_without_changing_the_run() {
        for class in [Class::Vagabond,Class::Hero,Class::Samurai,Class::Astrologer,Class::Prophet,Class::Confessor] {
            let mut run=Run::new(42,class);run.start_talisman=DEFAULT_TALISMAN;
            let loaded=Run::decode(&serde_json::to_string(&run).unwrap()).unwrap();
            assert_eq!(loaded,run);
            run.start_talisman=999999;assert!(!run.valid_start_talisman());
        }
    }
    fn fight(act:u8,kind:&str,won:bool)->Fight {Fight{act,layer:1,kind:kind.into(),won,enemies:vec![]}}
    #[test]
    fn levels_follow_the_curve_and_cap() {
        let mut l=ClassLegacy::default();
        assert_eq!(l.progress(),(0,0,100));
        l.xp=100;assert_eq!(l.progress(),(1,0,125));
        l.xp=100+125+30;assert_eq!(l.progress(),(2,30,150));
        let total:u32=(0..MAX_LEVEL).map(next_xp).sum();
        assert_eq!(total,2125);
        l.xp=total+5000;assert_eq!(l.progress(),(MAX_LEVEL,0,0));
        assert_eq!(UNLOCKS.last(),Some(&MAX_LEVEL));
    }
    #[test]
    fn talismans_unlock_by_level_per_class() {
        for class in Class::PLAYABLE {
            let list=talismans(class);
            assert_eq!(list[0],default_talisman(class));
            assert!(list.iter().enumerate().all(|(i,id)|!list[..i].contains(id)),"{class:?} has duplicates");
            assert!(list.iter().all(|id|crate::rewards::lookup(0x20000000|id).is_some()),"{class:?} lists a talisman outside the catalog");
        }
        let defaults:Vec<_>=Class::PLAYABLE.iter().map(|c|default_talisman(*c)).collect();
        assert!(defaults.iter().enumerate().all(|(i,id)|!defaults[..i].contains(id)),"every class starts with a different talisman");
        let mut l=ClassLegacy::default();
        assert_eq!(l.chosen(Class::Samurai),5030);
        assert_eq!(l.choose(Class::Samurai,2150),Err("熟练度不足，尚未解锁"));
        l.xp=100;l.choose(Class::Samurai,2150).unwrap();
        assert_eq!((l.chosen(Class::Samurai),l.chosen(Class::Hero)),(2150,2180),"another class does not inherit the choice");
        assert_eq!(l.choose(Class::Samurai,2090),Err("熟练度不足，尚未解锁"),"the dagger talisman now comes at Lv 6");
        assert_eq!(l.choose(Class::Samurai,4000),Err("这个职业不能选用这枚护符"));
        assert_eq!(l.choose(Class::Samurai,DEFAULT_TALISMAN),Err("这个职业不能选用这枚护符"),"the horn belongs to the summoner");
        l.choose(Class::Samurai,5030).unwrap();assert_eq!(l.talisman,0);
    }
    #[test]
    fn classes_level_independently_and_debug_runs_earn_nothing() {
        let mut legacy=Legacy::default();
        let record=Record{class:Class::Samurai,act:2,result:Outcome::Dead,fights:vec![fight(1,"怪物",true),fight(1,"精英",true),fight(1,"Boss",true),fight(2,"怪物",false)],..Default::default()};
        assert_eq!(earned(&record),8+20+50+40);
        let gain=legacy.award(&record).unwrap();
        assert_eq!((gain.xp,gain.before,gain.after,gain.unlocked()),(118,0,1,vec![2150]));
        assert_eq!((legacy.get(Class::Samurai).level(),legacy.get(Class::Hero).level()),(1,0));
        assert_eq!(legacy.award(&Record{debug:true,..record.clone()}),None);
        assert_eq!(Legacy::decode(&legacy.encode()),legacy);
        assert_eq!(Legacy::decode("garbage"),Legacy::default());
        let law=(0..27).fold(crate::law::Law::default(),|l,i|l.toggle(i));
        let won=Record{result:Outcome::Won,act:3,law,fights:vec![],battles:10,..Default::default()};
        assert_eq!(earned(&won),(80+120+150)*5/2);
        let deep=Record{result:Outcome::Dead,act:5,endless:true,summited:true,..won.clone()};
        assert_eq!(earned(&deep),earned(&won),"dying after the summit keeps the summit bonus");
        assert_eq!(Gain{class:Class::Hero,xp:0,before:2,after:6}.unlocked(),vec![2190,2130]);
    }
    #[test]
    fn start_talisman_is_set_once_at_the_start_and_leaves_the_reward_pool() {
        let mut run=Run::new(42,Class::Samurai);
        assert!(run.set_start_talisman(4000).is_err(),"not a samurai talisman");
        run.set_start_talisman(2090).unwrap();
        assert_eq!(Run::decode(&run.encode().unwrap()).unwrap().start_talisman,2090);
        for node in 0..run.nodes.len() {assert!(!crate::rewards::offers(&run,node).contains(&crate::Reward::Item(0x20000000|2090)));}
        run.phase=Phase::Combat{id:0};
        assert!(run.set_start_talisman(2150).is_err());
    }
    #[test]
    fn great_rune_selection_validates_and_round_trips() {
        let mut legacy=Legacy::default();
        assert_eq!(legacy.great_rune,0);
        assert!(legacy.choose_great_rune(999).is_err());
        for rune in GREAT_RUNES {
            legacy.choose_great_rune(rune.id).unwrap();
            assert_eq!(Legacy::decode(&legacy.encode()).great_rune,rune.id);
        }
        legacy.choose_great_rune(0).unwrap();
        assert_eq!(Legacy::decode(&legacy.encode()).great_rune,0);
        assert_eq!(Legacy::decode(r#"{"great_rune":999}"#).great_rune,0);
    }
}
