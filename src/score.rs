//! 本局评分：结算页的大数字与评级（参考危机合约）。评分是苦难律法分数，登顶后每多打通一幕再加 DEPTH_POINTS 分；
//! 评级按走到哪里：SSS 击败夜王、S 登顶（三幕全部通关）、A 走到第三幕、B 第二幕、C 第一幕。按旅程记录算，往期旅程也能算
use crate::journal::{Outcome,Record};

/// 前三幕每幕的层数（第 4 幕起是 DEEP_FLOORS）
pub const FLOORS:u32=16;
/// 无尽模式：从第 4 幕起每打通一幕加的分
pub const DEPTH_POINTS:u32=10;

/// 一局的评分与旅程统计
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Score {
    /// 苦难律法分数
    pub law:u32,
    /// 登顶后又打通了几幕
    pub depth:u32,
    /// 隐藏结局额外加分（米塔恩 +30，夜王 +35）
    pub ending_bonus:u32,
    nightlord:bool,
    /// 登顶（之后继续深入也算）
    pub won:bool,pub act:u8,
    pub floors:u32,pub bosses:u32,pub elites:u32,pub battles:u32,
}
impl Score {
    pub fn of(record:&Record)->Self {
        let finished=record.result==Outcome::Won;
        let won=record.summited();
        let ending=record.effective_ending();
        let ending_bonus=ending.map_or(0,|e|e.score_bonus());
        let nightlord=ending==Some(crate::ending::Ending::Nightlord);
        let hidden_ending=record.ending.is_some_and(|e|e.is_hidden());
        let played_finale=record.finale||hidden_ending;
        let act=if record.endless {record.act.max(1)}else if played_finale {record.act.clamp(1,4)}else{record.act.clamp(1,3)};
        let layer=record.layer as u32;
        let cap=record.ending.filter(|e|e.is_hidden()).map_or(3,|e|e.finale_floors());
        let floors=if act==4&&played_finale {
            (3*FLOORS+layer.min(cap)).max(record.nodes)
        }else if act>4&&record.endless&&played_finale {
            (3*FLOORS+cap+u32::from(act-5)*crate::DEEP_FLOORS as u32+layer).max(record.nodes)
        }else if act>3&&record.endless {
            // 旧版无尽每幕 16 层，新版第 4 幕起 8 层：实际走过的节点数更多时以它为准
            (3*FLOORS+u32::from(act-4)*crate::DEEP_FLOORS as u32+layer).max(record.nodes)
        }else if won {u32::from(act.min(3))*FLOORS}else{u32::from(act-1)*FLOORS+layer.min(FLOORS)};
        // Boss 按走到第几幕算（战斗记录可能不全，比如更早版本的联机成员），精英按战斗记录
        let bosses=u32::from(act-1)+u32::from(finished||won&&act==3);
        let elites=record.fights.iter().filter(|f|f.won&&f.kind=="精英").count() as u32;
        let depth=if record.endless {u32::from(act.saturating_sub(if played_finale {5}else{4}))}else{0};
        Self{law:record.law.score(),depth,ending_bonus,nightlord,won,act,floors,bosses,elites,battles:record.battles}
    }
    pub fn total(&self)->u32 {self.law+self.depth*DEPTH_POINTS+self.ending_bonus}
    fn rank_level(&self)->u8 {if self.nightlord {5}else if self.won {4}else{self.act.clamp(1,3)}}
    pub fn rank(&self)->&'static str {["C","B","A","S","SSS"][usize::from(self.rank_level()-1)]}
    /// 比较纪录用：先比评级，再比评分，最后比走到第几幕
    pub fn key(&self)->(u8,u32,u8) {(self.rank_level(),self.total(),self.act)}
    /// 旅程统计，按显示顺序：(名称, 数量)
    pub fn lines(&self)->[(&'static str,u32);4] {[("层数",self.floors),("Boss",self.bosses),("精英",self.elites),("战斗",self.battles)]}
}
/// 往期最好的一局（不算调试旅程；records 里与 current 是同一局的那条不算）：先比评级，再比评分
pub fn best(records:&[Record],current:&Record)->Option<Score> {
    records.iter().filter(|r|!r.debug&&r.time!=current.time).map(Score::of).max_by_key(Score::key)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn record(result:Outcome,act:u8,layer:usize,law:u32)->Record {
        let mut r=Record{result,act,layer,battles:24,..Default::default()};
        let mut l=crate::law::Law::default();
        for id in 0..crate::law::NODES.len() {if l.score()>=law {break;}if l.available(id) {l=l.toggle(id);}}
        r.law=l;r
    }
    #[test]
    fn the_score_is_the_law_score_and_the_rank_is_how_far_the_run_went() {
        let won=Score::of(&record(Outcome::Won,3,16,100));
        assert!(won.total()>=100&&won.total()==won.law);assert_eq!(won.rank(),"S");assert_eq!((won.floors,won.bosses),(48,3));
        assert_eq!(Score::of(&record(Outcome::Dead,3,5,0)).rank(),"A");
        assert_eq!(Score::of(&record(Outcome::Dead,2,9,0)).rank(),"B");
        let early=Score::of(&record(Outcome::Dead,1,5,0));assert_eq!((early.rank(),early.total(),early.floors),("C",0,5));
        assert_eq!(Score::of(&record(Outcome::Ended,2,3,0)).rank(),"B","a paused run is ranked by where it stopped");
    }
    #[test]
    fn going_deeper_after_the_summit_raises_the_score_and_never_loses_the_summit() {
        let cleared=Score::of(&record(Outcome::Won,3,16,100));
        let deep=|act:u8,layer:usize|{let mut r=record(Outcome::Dead,act,layer,100);r.endless=true;r.summited=true;Score::of(&r)};
        // 选了继续深入，还没进第 4 幕就离开
        let brink=deep(3,16);assert_eq!((brink.rank(),brink.total(),brink.bosses,brink.floors),("S",cleared.total(),3,48));
        let fourth=deep(4,2);assert_eq!((fourth.rank(),fourth.total(),fourth.bosses,fourth.floors),("S",cleared.total(),3,50));
        assert!(fourth.key()>cleared.key(),"the same law, but one act deeper");
        let tenth=deep(10,5);assert_eq!((tenth.total(),tenth.bosses,tenth.floors),(cleared.total()+6*DEPTH_POINTS,9,48+6*8+5));
        assert!(deep(20,1).key()>tenth.key());
        // 旧版无尽记录：每幕 16 层，按实际走过的节点数算
        let mut old=record(Outcome::Dead,6,3,0);old.endless=true;old.nodes=82;
        assert_eq!((Score::of(&old).rank(),Score::of(&old).floors),("S",82));
    }
    #[test]
    fn nightlord_ranks_above_higher_scoring_summits_in_history() {
        let mut ordinary=record(Outcome::Won,3,16,100);ordinary.time=1;
        let mut nightlord=record(Outcome::Won,4,3,0);nightlord.time=2;
        nightlord.ending=Some(crate::ending::Ending::Nightlord);
        let history=Record::parse_all(&format!("{}\n{}",ordinary.line(),nightlord.line()));
        let top=best(&history,&Record::default()).unwrap();
        assert_eq!((top.rank(),top.total()),("SSS",35));
    }
    #[test]
    fn best_ranks_before_score_and_skips_debug_runs_and_the_current_run() {
        let mut cleared=record(Outcome::Won,3,16,40);cleared.time=1;
        let mut deep=record(Outcome::Dead,1,3,200);deep.time=2;
        let mut debug=record(Outcome::Won,3,16,300);debug.time=3;debug.debug=true;
        let best=best(&[cleared.clone(),deep.clone(),debug],&deep).unwrap();
        assert_eq!(best.rank(),"S","a clear beats a higher score that died early");
        assert!(super::best(&[cleared.clone()],&cleared).is_none());
    }
}
