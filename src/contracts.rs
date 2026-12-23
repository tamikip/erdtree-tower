use serde::{Deserialize,Serialize};
use crate::{Class,RuleResult};
use crate::rewards::ItemKind;

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub enum Kind {Steel,Breaker,Combo,Guard,Mystic,Hunter,Execution,Feather,Blood,Ascetic,Hawkeye}
impl Kind {
    pub const ALL:[Self;11]=[Self::Steel,Self::Breaker,Self::Combo,Self::Guard,Self::Mystic,Self::Hunter,Self::Execution,Self::Feather,Self::Blood,Self::Ascetic,Self::Hawkeye];
    pub fn name(self)->&'static str {match self {
        Self::Steel=>"蓄力之誓",Self::Breaker=>"凌空之誓",Self::Combo=>"连击之誓",
        Self::Guard=>"坚盾之誓",Self::Mystic=>"秘法之誓",Self::Hunter=>"猎手之誓",
        Self::Execution=>"处刑之誓",Self::Feather=>"轻羽之誓",Self::Blood=>"血契之誓",Self::Ascetic=>"苦修之誓",Self::Hawkeye=>"鹰眼之誓",
    }}
    /// 选誓约卡片上显示的增益：就是 I 级的实际数值（原先是一套旧的固定文案，数值早就对不上）
    pub fn boon(self)->String {self.boon_at(1)}
    pub fn bane(self)->&'static str {""}
    pub fn hint(self)->&'static str {match self {
        Self::Steel=>"抓住敌人硬直，以蓄力重击换取爆发。",
        Self::Breaker=>"以跳跃攻击接近敌人并打出爆发。",
        Self::Combo=>"每段轻攻击连段的第一下获得增益（单手、双手、双持）；后续连击、重攻击与战技没有加成。",
        Self::Guard=>"格挡后重击反击，注意为后续闪避保留精力。",
        Self::Mystic=>"星辉术士选魔法，祷誓者选祷告；其他职业选择施法装备。",
        Self::Hunter=>"适配装备附送 30 支对应箭矢或弩箭。",
        Self::Execution=>"以背刺和弹反处决敌人。",
        Self::Feather=>"装备重量低于最大负重的 30% 时获得增益。",
        Self::Blood=>"以低血量换取更高伤害。",
        Self::Ascetic=>"胜利恢复按最大生命和专注计算，不超过上限。",
        Self::Hawkeye=>"离敌人 10 米以上时出手；只有死瞳能立下。",
    }}
    pub fn index(self)->usize {Self::ALL.iter().position(|k|*k==self).unwrap()}
    /// 新规则下各等级的增益（1–3 级）
    pub fn boon_at(self,level:u8)->String {
        let l=usize::from(level.clamp(1,3)-1);
        let narrow=NARROW[l];
        match self {
            Self::Steel=>format!("蓄力重攻击伤害 +{narrow}%"),Self::Breaker=>format!("跳跃攻击伤害 +{narrow}%"),
            Self::Combo=>format!("首次轻攻击伤害 +{narrow}%"),Self::Guard=>format!("防御反击伤害 +{narrow}%"),
            Self::Hunter=>format!("弓弩伤害 +{narrow}%"),Self::Hawkeye=>format!("{HAWKEYE_METERS} 米外造成的伤害 +{narrow}%"),Self::Execution=>format!("致命一击伤害 +{narrow}%"),
            Self::Mystic=>format!("魔法／祷告伤害 +{}%",MYSTIC[l]),
            Self::Feather=>format!("轻负重时伤害 +{}%\n精力恢复 +{} 点/秒",FEATHER[l],FEATHER_STAMINA[l]),
            Self::Blood=>format!("生命低于 50%\n伤害 +{}%",BLOOD[l]),
            Self::Ascetic=>{let (hp,fp)=ASCETIC[l];format!("胜利恢复最大生命 {hp}%\n最大专注 {fp}%")},
        }
    }
    pub fn bane_at(self)->&'static str {""}
}
// 誓约 I–III 级的增益（%）。2026-11-28 整体削弱，窄类与血契 2026-11-29 再削到 20/25/30（原来窄类 35/45/55、秘法 25/32/40、轻羽 20/25/30 与 5/6/7 点、血契 35/45/55、苦修 15/20·18/23·20/26）；
// 参数里的倍率在 scene-builder/OathAssets.cs，两边一起改
/// 蓄力、凌空、连击、坚盾、猎手、处刑
pub const NARROW:[u32;3]=[20,25,30];
pub const MYSTIC:[u32;3]=[18,23,28];
pub const FEATHER:[u32;3]=[14,18,21];
/// 轻羽之誓的精力恢复（点/秒）
pub const FEATHER_STAMINA:[u32;3]=[4,5,6];
pub const BLOOD:[u32;3]=[20,25,30];
/// 苦修之誓各等级的胜利恢复（最大生命 %、最大专注 %）
pub const ASCETIC:[(u8,u8);3]=[(10,14),(12,16),(14,18)];
/// 鹰眼之誓（死瞳专属）：离目标这么远（米）以上造成的伤害按 NARROW 提高
pub const HAWKEYE_METERS:u32=10;
/// 只有这个职业能立下的誓约
pub fn class_only(kind:Kind)->Option<Class> {match kind {Kind::Hawkeye=>Some(Class::DeadEye),_=>None}}
fn offered(kind:Kind,class:Class)->bool {kind!=Kind::Hunter&&class_only(kind).is_none_or(|c|c==class)}
pub const MAX_LEVEL:u8=3;
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct Oath {pub kind:Kind,pub level:u8}
/// 誓约界面上的一张卡
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Card {Oath(Kind),Deepen(Kind)}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct Gift {pub index:usize,pub delivered:[bool;2]}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct State {
    pub act:u8,pub offers:Vec<Kind>,pub chosen:Option<Kind>,pub gear:[u32;3],
    pub gear_done:bool,pub peak:u8,pub gift:Option<Gift>,
    /// 0：旧规则（每幕一份、下一幕作废）；1：誓约整局保留，可以深化
    #[serde(default)] pub rules:u8,
    /// 新规则下本局保留的誓约，含本幕刚立下或深化的
    #[serde(default,skip_serializing_if="Vec::is_empty")] pub held:Vec<Oath>,
    /// 第三张卡：深化已有的誓约
    #[serde(default,skip_serializing_if="Option::is_none")] pub deepen:Option<Kind>,
    /// 本幕选择了深化：不送装备，改送一个圣杯滴露
    #[serde(default,skip_serializing_if="std::ops::Not::not")] pub deepened:bool,
}
/// 每幕第一张誓约卡的职业倾向
fn preferred(class:Class,roll:u64)->Kind {
    let kinds:&[Kind]=match class {
        Class::Vagabond=>&[Kind::Guard,Kind::Steel],
        Class::Hero=>&[Kind::Breaker,Kind::Blood],
        Class::Samurai=>&[Kind::Execution,Kind::Combo],
        Class::Astrologer=>&[Kind::Mystic],
        Class::Prophet=>&[Kind::Mystic,Kind::Guard],
        Class::Confessor=>&[Kind::Mystic],
        Class::DeadEye=>&[Kind::Hawkeye,Kind::Feather],
        Class::Fool=>&[Kind::Mystic,Kind::Execution],
    };
    kinds[roll as usize%kinds.len()]
}
impl State {
    pub fn new(seed:u64,class:Class,act:u8,previous:Option<Kind>,peak:u8)->Self {
        let roll=crate::mix(seed^0xc071ac7);
        let preferred=if class.sorcerer()||class.cleric(){Kind::Mystic}else{
            [Kind::Steel,Kind::Breaker,Kind::Combo,Kind::Guard][roll as usize%4]
        };
        let mut pool:Vec<_>=Kind::ALL.into_iter().filter(|k|offered(*k,class)&&Some(*k)!=previous).collect();
        pool.sort_by_key(|k|crate::mix(roll^k.index() as u64));
        let first=if Some(preferred)!=previous{preferred}else{pool[0]};
        let second=*pool.iter().find(|k|**k!=first).unwrap();
        Self{act,offers:vec![first,second],chosen:None,gear:[0;3],gear_done:false,peak:peak.min(MAX_PEAK),gift:None,rules:0,held:vec![],deepen:None,deepened:false}
    }
    /// 开局三份新誓约；后续两份新誓约，并提供未满级誓约的深化（无尽模式誓约池耗尽时自动跳过）。
    pub fn start(seed:u64,class:Class,act:u8,held:Vec<Oath>,peak:u8)->Self {
        let roll=crate::mix(seed^0xc071ac7);
        let preferred=preferred(class,roll);
        let mut pool:Vec<_>=Kind::ALL.into_iter().filter(|k|offered(*k,class)&&!held.iter().any(|o|o.kind==*k)).collect();
        pool.sort_by_key(|k|crate::mix(roll^k.index() as u64));
        let mut offers=Vec::new();
        if let Some(first)=if pool.contains(&preferred){Some(preferred)}else{pool.first().copied()} {
            offers.push(first);
            if let Some(second)=pool.iter().copied().find(|k|*k!=first) {
                offers.push(second);
                if act==1&&held.is_empty() {
                    if let Some(third)=pool.iter().copied().find(|k|!offers.contains(k)) {offers.push(third);}
                }
            }
        }
        let deepen=held.iter().rev().filter(|o|o.kind!=Kind::Hunter&&o.level<MAX_LEVEL).max_by_key(|o|o.level).map(|o|o.kind);
        let gear_done=offers.is_empty()&&deepen.is_none();
        Self{act,offers,chosen:None,gear:[0;3],gear_done,peak:peak.min(MAX_PEAK),gift:None,rules:1,held,deepen,deepened:false}
    }
    /// 进入下一幕：旧规则换一份新契约，新规则保留已有誓约
    pub fn next_act(&self,seed:u64,class:Class,act:u8)->Self {
        if self.rules==0 {Self::new(seed,class,act,self.chosen,self.peak)}else{Self::start(seed,class,act,self.held.clone(),self.peak)}
    }
    /// 当前候选誓约及深化卡。
    pub fn cards(&self)->Vec<Card> {
        let mut cards:Vec<_>=self.offers.iter().map(|k|Card::Oath(*k)).collect();
        if self.rules==1 {if let Some(kind)=self.deepen {cards.push(Card::Deepen(kind));}}
        cards
    }
    pub fn options(&self)->usize {self.cards().len()}
    pub fn retire_ranged_offers(&mut self) {
        if !self.selection_pending(){return;}
        for slot in 0..self.offers.len() {
            if self.offers[slot]==Kind::Hunter {
                if let Some(kind)=Kind::ALL.into_iter().find(|k|*k!=Kind::Hunter&&class_only(*k).is_none()&&!self.offers.contains(k)&&!self.held.iter().any(|o|o.kind==*k)) {
                    self.offers[slot]=kind;
                }
            }
        }
        if self.deepen==Some(Kind::Hunter){self.deepen=None;}
    }
    /// 当前生效的誓约及等级；旧规则返回等级 0，表示沿用旧数值
    pub fn active(&self)->Vec<Oath> {
        if self.rules==0 {self.chosen.map(|kind|Oath{kind,level:0}).into_iter().collect()}else{self.held.clone()}
    }
    pub fn level(&self,kind:Kind)->Option<u8> {self.active().into_iter().find(|o|o.kind==kind).map(|o|o.level)}
    pub fn finish_deepen(&mut self)->RuleResult<()> {
        if !self.deepened||self.gear_done {return Err("当前没有待完成的深化".into());}
        self.gear_done=true;Ok(())
    }
    pub fn selection_pending(&self)->bool {self.chosen.is_none()&&!self.gear_done}
    pub fn pending(&self)->bool {!self.gear_done}
    pub fn skip(&mut self)->RuleResult<()> {
        if !self.selection_pending(){return Err("本幕契约已经确定".into());}
        self.gear_done=true;Ok(())
    }
    pub fn choose(&mut self,index:usize,seed:u64,class:Class)->RuleResult<()> {
        if !self.selection_pending(){return Err("本幕契约已经确定".into());}
        let kind=match *self.cards().get(index).ok_or("请选择一份誓约")? {
            Card::Deepen(kind)=>{
                let oath=self.held.iter_mut().find(|o|o.kind==kind&&o.level<MAX_LEVEL).ok_or("誓约已达到最高等级")?;
                oath.level+=1;self.chosen=Some(kind);self.deepened=true;return Ok(());
            },
            Card::Oath(kind)=>kind,
        };
        let spell_kind=match (self.rules,kind,class) {
            (1,Kind::Mystic,Class::Astrologer)=>Some(ItemKind::Sorcery),
            (1,Kind::Mystic,Class::Prophet)=>Some(ItemKind::Incantation),
            _=>None,
        };
        let mut gifts=if let Some(category)=spell_kind {
            let mut pool:Vec<_>=crate::rewards::CATALOG.iter()
                .filter(|item|item.kind==category && crate::dlc::item_allowed(item.id)
                    && !crate::rewards::RETIRED_SPELLS.contains(&item.id))
                .map(|item|item.id).collect();
            pool.sort_unstable_by_key(|&id|(crate::mix(seed^u64::from(id)^0x9ea7),id));
            pool.dedup();
            let first=pool.get(..3).ok_or("秘法之誓的法术候选不足")?;
            [first[0],first[1],first[2]]
        } else {gear(kind,class,seed,self.rules==1)};
        if self.rules==1 && spell_kind.is_none() {
            for (slot,id) in gifts.iter_mut().enumerate() {
                *id=crate::affixes::common_weapon(*id,seed^u64::from(self.act)<<48^slot as u64^u64::from(*id)).ok_or("誓约武器缺少普通词条参数")?;
            }
        }
        self.chosen=Some(kind);self.gear=gifts;
        if self.rules==1 {self.held.push(Oath{kind,level:1});}
        Ok(())
    }
    pub fn begin_gift(&mut self,index:usize)->RuleResult<()> {
        if self.chosen.is_none()||self.deepened||self.gear_done||index>=3 {return Err("当前不能领取适配装备".into());}
        if self.gift.as_ref().is_some_and(|g|g.index!=index){return Err("装备已开始发放，请重试原选择".into());}
        if self.gift.is_none(){self.gift=Some(Gift{index,delivered:[false;2]});}Ok(())
    }
    pub fn finish_gift(&mut self)->RuleResult<()> {
        if !self.gift.as_ref().is_some_and(|g|g.delivered==[true;2]){return Err("装备尚未发放完成".into());}
        self.gear_done=true;Ok(())
    }
    pub fn skip_gift(&mut self)->RuleResult<()> {
        if self.chosen.is_none()||self.deepened||self.gear_done||self.gift.is_some(){return Err("当前不能跳过装备".into());}
        self.gear_done=true;Ok(())
    }
    pub fn valid(&self,act:u8)->bool {
        let levels:u32=self.held.iter().map(|o|u32::from(o.level)).sum();
        let held_ok=match self.rules {
            0=>self.held.is_empty()&&self.deepen.is_none()&&!self.deepened,
            1=>self.held.iter().enumerate().all(|(i,o)|(1..=MAX_LEVEL).contains(&o.level)&&!self.held[..i].iter().any(|p|p.kind==o.kind))
                &&levels<=u32::from(act)-u32::from(self.chosen.is_none())
                &&self.deepen.is_none_or(|k|self.held.iter().any(|o|o.kind==k&&(o.level<MAX_LEVEL||self.deepened)))
                &&self.offers.iter().all(|k|Some(*k)==self.chosen&&!self.deepened||!self.held.iter().any(|o|o.kind==*k))
                &&self.chosen.is_none_or(|k|self.held.iter().any(|o|o.kind==k))
                &&(!self.deepened||self.chosen.is_some()&&self.chosen==self.deepen),
            _=>false,
        };
        let count_ok=self.offers.len()==2||(self.rules==1&&act==1&&self.offers.len()==3&&self.deepen.is_none())||(self.rules==1&&act>3&&self.offers.len()<=2);
        self.act==act&&self.peak<=MAX_PEAK&&count_ok&&self.offers.iter().enumerate().all(|(i,k)|!self.offers[..i].contains(k))&&held_ok
            &&self.chosen.is_none_or(|k|self.offers.contains(&k)||self.deepened)
            &&if self.chosen.is_none()||self.deepened{self.gift.is_none()&&self.gear==[0;3]}else{
                let category=crate::rewards::lookup(self.gear[0]).map(|item|item.kind);
                (category==Some(ItemKind::Weapon) || (self.rules==1 && self.chosen==Some(Kind::Mystic)
                    && matches!(category,Some(ItemKind::Sorcery|ItemKind::Incantation))))
                    && self.gear.iter().enumerate().all(|(i,id)|!self.gear[..i].contains(id)
                        && crate::rewards::lookup(*id).is_some_and(|item|Some(item.kind)==category))
                    &&self.gift.as_ref().is_none_or(|g|g.index<3&&(!self.gear_done||g.delivered==[true;2]))
            }
    }
}
/// 武器上限保持普通 +99、失色 +39；peak 使用半个普通等级为单位。
pub const NORMAL_MAX:u8=99;
pub const SOMBER_MAX:u8=39;
pub const MAX_PEAK:u8=SOMBER_MAX*6;
/// cap 仅用于识别普通（25）或失色（10）武器，换算比例为 3:1。
pub fn reinforcement_level(peak:u8,cap:u8)->u8 {match cap {25=>(peak.min(MAX_PEAK)/2).min(NORMAL_MAX),10=>(peak.min(MAX_PEAK)/6).min(SOMBER_MAX),_=>0}}
pub fn reinforcement_peak(level:u8,cap:u8)->u8 {match cap {25=>level.min(NORMAL_MAX)*2,10=>level.min(SOMBER_MAX)*6,_=>0}}
fn gear(kind:Kind,class:Class,seed:u64,epic:bool)->[u32;3] {
    let mut pool:Vec<u32>=crate::assets::scene_text("reward-rarities.tsv",include_str!("../scene-assets/reward-rarities.tsv")).lines().filter(|l|!l.trim().is_empty()).filter_map(|line| {
        let (id,tier)=line.split_once('\t')?;let id:u32=id.parse().ok()?;
        let tier=tier.trim().parse::<u8>().ok()?;
        if (if epic{tier!=2}else{tier>1})||!crate::rewards::lookup(id).is_some_and(|i|i.kind==crate::rewards::ItemKind::Weapon){return None;}
        let family=id/1_000_000;
        // 死瞳：不论立下哪种誓约，送的都是三把随机远程武器（小弓、弓、大弓、弩、弩炮）
        if class==Class::DeadEye {return ((40..=44).contains(&family)&&crate::dlc::item_allowed(id)).then_some(id);}
        let matches=match kind {
            Kind::Steel=>(1..=23).contains(&family),
            Kind::Breaker=>matches!(family,3|4|8|12|15|17|18|19|23),
            Kind::Combo=>matches!(family,1|2|5|7|9|10|21|22),
            Kind::Guard=>matches!(family,2|3|11|16|18|31|32),
            Kind::Mystic=>matches!(family,33|34),
            Kind::Hunter|Kind::Hawkeye=>(40..=44).contains(&family),
            Kind::Execution=>matches!(family,1|5|30),
            Kind::Feather=>matches!(family,1|5|7|21|22),
            Kind::Blood=>(1..=23).contains(&family),
            Kind::Ascetic=>(1..=23).contains(&family)||matches!(family,33|34),
        };matches.then_some(id)
    }).collect();
    pool.sort_by_key(|id|crate::mix(seed^u64::from(*id)^0x9ea7));
    if kind==Kind::Guard&&class!=Class::DeadEye {
        let shield=*pool.iter().find(|id|matches!(**id/1_000_000,31|32)).expect("Missing common/rare shields");
        pool.retain(|id|*id/1_000_000<30);return [shield,pool[0],pool[1]];
    }
    [pool[0],pool[1],pool[2]]
}
/// 死瞳誓约武器附带的弹药数量
pub const DEADEYE_GIFT_AMMO:u32=20;
pub fn hunter_ammo(weapon:u32)->Option<u32> {
    match crate::affixes::base(weapon)/1_000_000 {40|41=>Some(50000000),42=>Some(51000000),43=>Some(52000000),44=>Some(53000000),_=>None}
}

impl crate::Run {
    pub fn enable_contracts(&mut self) {
        if self.contract.is_none() {self.contract=Some(State::start(self.reward_seed(),self.class,self.act,vec![],0));}
    }
    pub fn contract_pending(&self)->bool {self.contract.as_ref().is_some_and(State::pending)}
}
