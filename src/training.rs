// 训练场的规则部分：按选好的对手与强度排出一场战斗、统计这一场的用时与伤害、武器按类型分组。
// 训练用的旅程带 training 标记（不写存档），不发奖励、不记历史，打完直接丢掉。
use std::time::Duration;
use crate::{NodeKind,Phase,RuleResult,Run,scaling};

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum Strength {
    /// 不带层数成长与词条，适合熟悉招式
    #[default] Standard,
    /// 与旅程里这类敌人最靠后的一层相同：层数成长，Boss 另带词条
    Real,
}
impl Strength {pub fn other(self)->Self {match self {Self::Standard=>Self::Real,Self::Real=>Self::Standard}}}

/// 新的训练旅程：没有誓约、没有徘徊赐福，标记为调试与训练
pub fn begin(mut run:Run)->Run {
    run.training=true;run.debug=true;run.contract=None;run.retries=0;run
}
/// 按对手所在的幕与类型排出一场战斗：返回停在路线图上、下一步就是这个节点的旅程，以及节点编号
pub fn fight(base:&Run,act:u8,kind:NodeKind,strength:Strength)->RuleResult<(Run,usize)> {
    if base.phase!=Phase::Map {return Err("训练旅程状态不正确".into());}
    let mut run=begin(base.clone());run.preparing_combat=None;run.retry_node=None;
    run.debug_act(act)?;
    let nodes=||run.nodes.iter().enumerate();
    let node=match strength {
        Strength::Standard=>nodes().filter(|(_,n)|n.kind==NodeKind::Monster).min_by_key(|(_,n)|n.layer),
        // 个别路线图没有精英节点：退到最靠后的普通战斗
        Strength::Real=>nodes().filter(|(_,n)|n.kind==kind).max_by_key(|(_,n)|n.layer)
            .or_else(||nodes().filter(|(_,n)|n.kind.combat()&&n.kind!=NodeKind::Boss).max_by_key(|(_,n)|n.layer)),
    }.map(|(id,_)|id).ok_or("本幕没有可用的战斗节点")?;
    run.debug_jump(node)?;
    Ok((run,node))
}
/// 层数成长（见 scene-builder/TowerScalingAssets.cs 的 GrowthHp、GrowthAttack）：每档生命 +3%、攻击 +1.5%；返回百分比
pub fn growth(run:&Run,node:usize)->(f32,f32) {
    let step=f32::from(scaling::growth_step(run,node));(step*3.0,step*1.5)
}

/// 一场训练的成绩
#[derive(Clone,Debug,PartialEq)]
pub struct Report {
    pub won:bool,pub seconds:f32,
    /// 打出的伤害（玩家、召唤物与异常状态都算，溢出的不算）
    pub dealt:u64,
    /// 自己掉的血
    pub taken:u64,
    /// 没打赢时敌人剩余生命的百分比
    pub left:Option<u8>,
}
impl Report {pub fn dps(&self)->u64 {(self.dealt as f64/f64::from(self.seconds.max(1.0))).round() as u64}}

/// 训练中的计量：每帧看敌人与玩家的血量，只累计减少的部分；回血、转阶段换血不算负伤害
#[derive(Clone,Debug,Default)]
pub struct Meter {started:Option<Duration>,now:Duration,foes:Vec<Option<i32>>,player:Option<i32>,dealt:u64,taken:u64}
impl Meter {
    pub fn tick(&mut self,now:Duration,foes:&[Option<i32>],player:i32) {
        self.started.get_or_insert(now);self.now=now;
        self.foes.resize(foes.len().max(self.foes.len()),None);
        for (last,hp) in self.foes.iter_mut().zip(foes) {
            let Some(hp)=hp.map(|hp|hp.max(0)) else{continue};
            if let Some(before)=*last {self.dealt+=before.saturating_sub(hp).max(0) as u64;}
            *last=Some(hp);
        }
        let player=player.max(0);
        if let Some(before)=self.player {self.taken+=before.saturating_sub(player).max(0) as u64;}
        self.player=Some(player);
    }
    /// 收场：打赢时最后一击可能与判定同一帧，把敌人剩下的血补进伤害；没打赢时记下敌人剩余生命。enemy 为（剩余, 上限）
    pub fn finish(self,won:bool,enemy:Option<(i64,i64)>)->Option<Report> {
        let started=self.started?;
        let rest:u64=if won {self.foes.iter().flatten().map(|hp|*hp as u64).sum()}else{0};
        // 被打倒的那一帧玩家的血也没来得及记
        let fallen=if won {0}else{self.player.unwrap_or(0) as u64};
        let left=if won {None}else{enemy.filter(|(_,max)|*max>0).map(|(hp,max)|((hp.max(0)*100+max-1)/max).clamp(0,100) as u8)};
        Some(Report{won,seconds:self.now.saturating_sub(started).as_secs_f32(),dealt:self.dealt+rest,taken:self.taken+fallen,left})
    }
}

/// 武器分组：组名与其中的类型（weapon_training::TYPES 的编号）
pub const FAMILIES:&[(&str,&[u8])]=&[
    ("剑",&[1,2,3,4,5,6,67,63]),
    ("刀与曲剑",&[7,8,9,10,64,66]),
    ("斧与锤",&[11,12,13,14,15,23]),
    ("长柄与软鞭",&[16,17,18,19,20]),
    ("拳爪",&[21,22,60,68,61,24]),
    ("盾与施法",&[30,31,32,62,33,34]),
    ("弓弩",&[40,41,42,43,44]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Class,boss_affixes,embers::Ember};
    fn base(seed:u64)->Run {begin(Run::new(seed,Class::Samurai))}
    #[test]
    fn standard_is_flat_and_real_matches_the_deepest_node_of_that_kind() {
        for seed in 0..60 {
            let base=base(seed);
            for act in 1..=3 {
                for kind in [NodeKind::Monster,NodeKind::Elite,NodeKind::Boss] {
                    let (run,node)=fight(&base,act,kind,Strength::Standard).unwrap();
                    assert!(run.training&&run.act==act&&run.available().contains(&node));
                    assert_eq!(growth(&run,node),(0.0,0.0));assert!(boss_affixes::roll(&run,node).is_empty());
                    let (run,node)=fight(&base,act,kind,Strength::Real).unwrap();
                    assert!(run.available().contains(&node));
                    let deepest=run.nodes.iter().filter(|n|n.kind==kind).map(|n|n.layer).max();
                    if let Some(layer)=deepest {assert_eq!((run.nodes[node].kind,run.nodes[node].layer),(kind,layer));}
                    assert!(growth(&run,node).0>0.0);
                    if kind==NodeKind::Boss {
                        assert_eq!(growth(&run,node),(33.0,16.5));
                        assert!(!boss_affixes::roll(&run,node).is_empty());
                    }else{assert!(boss_affixes::roll(&run,node).is_empty());}
                }
            }
        }
    }
    #[test]
    fn a_fight_keeps_the_build_and_never_touches_the_base() {
        let mut base=base(9);base.debug_ember(Ember::Frenzy,true).unwrap();let before=base.clone();
        let (mut run,node)=fight(&base,2,NodeKind::Boss,Strength::Real).unwrap();
        assert_eq!(base,before);assert_eq!(run.embers,vec![Ember::Frenzy]);
        assert!(run.contract.is_none()&&!run.contract_pending());
        run.enter(node).unwrap();
        assert!(fight(&run,1,NodeKind::Monster,Strength::Standard).is_err(),"a running fight cannot be the base");
        // 再战：同样的对手与强度得到同一场（同样的词条）
        assert_eq!(fight(&base,2,NodeKind::Boss,Strength::Real).unwrap(),fight(&base,2,NodeKind::Boss,Strength::Real).unwrap());
    }
    #[test]
    fn the_training_mark_is_never_written_to_a_save() {
        let run=base(1);assert!(run.training);
        let text=run.encode().unwrap();assert!(!text.contains("training"));
        assert!(!Run::decode(&text).unwrap().training);
        assert!(!Run::new(1,Class::Samurai).training);
    }
    #[test]
    fn the_meter_counts_losses_only_and_the_final_blow() {
        let at=Duration::from_millis;let mut m=Meter::default();
        assert!(m.clone().finish(true,None).is_none(),"nothing to report before the fight starts");
        m.tick(at(1000),&[Some(1000)],500);m.tick(at(2000),&[Some(700)],400);
        m.tick(at(3000),&[Some(900)],450); // 敌人回血、玩家喝药
        m.tick(at(4000),&[None],450);      // 转阶段的一瞬间读不到
        m.tick(at(11000),&[Some(200)],450);
        let lost=m.clone().finish(false,Some((200,1000))).unwrap();
        assert_eq!((lost.dealt,lost.taken,lost.left,lost.won),(1000,550,Some(20),false));
        let won=m.finish(true,Some((0,1000))).unwrap();
        assert_eq!((won.dealt,won.taken,won.left),(1200,100,None));
        assert_eq!(won.seconds,10.0);assert_eq!(won.dps(),120);
        let quick=Report{won:true,seconds:0.2,dealt:900,taken:0,left:None};assert_eq!(quick.dps(),900);
    }
    #[test]
    fn a_new_foe_mid_fight_starts_from_its_own_health() {
        let mut m=Meter::default();
        m.tick(Duration::ZERO,&[Some(100)],10);m.tick(Duration::from_secs(1),&[Some(0),Some(5000)],10);
        m.tick(Duration::from_secs(2),&[Some(0),Some(4000)],10);
        assert_eq!(m.finish(false,None).unwrap().dealt,1100);
    }
    #[test]
    fn every_weapon_type_is_listed_in_one_family() {
        let mut listed:Vec<u8>=FAMILIES.iter().flat_map(|(_,kinds)|kinds.iter().copied()).collect();listed.sort_unstable();
        let mut known:Vec<u8>=crate::weapon_training::TYPES.iter().map(|t|t.0).filter(|&k|crate::weapon_training::is_weapon_kind(k)).collect();known.sort_unstable();
        assert_eq!(listed,known);
    }
}
