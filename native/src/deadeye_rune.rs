//! HansFix 死瞳的卢恩（道具 7500120，scene-builder/DeadEyeAssets.cs Rune）：不消耗的道具，死瞳的旅程里商店 30% 出售。
//! 使用动画是玛尔基特的囚具（64），用了给自己挂一个 0.5 秒的空特效 MARK，这里每帧认这个特效：
//! - 本关第一次用：花 4 枚瞳，记下当前位置；瞳不够就什么也不做（动画照放，左上提示）；
//! - 本关再用：回到记下的位置，本关不能再用；
//! - 离开本关（换了房间或节点，同一节点重打也算）：记录作废，可以再用。
//! 「一关」：事件 / 服务房间按房间（rooms.rs Room）；战斗房没有 Room，按旅程阶段里的节点（战斗前准备、战斗、领奖），
//! 从看到这个节点起算一关，阶段离开这个节点（死亡、传走）就结束。
//! 位置按地块坐标记（和联机复活一样），回归时换算成当前的物理坐标，地图原点挪过也不会错位。
use std::{sync::Mutex,time::Instant};
use eldenring::cs::{ChrInsExt,WorldChrMan};
use super::party_death::Position;

pub const GOODS:u32=erdtree_tower::rewards::DEADEYE_RUNE;
/// 道具使用时挂的空特效（DeadEyeAssets RuneMark）
pub const MARK:i32=9810075;
pub const COST:u32=4;

/// 一关：(旅程种子, 幕, 节点, 地块, 进房时刻)
pub type Level=(u64,u8,usize,i32,Instant);
/// 战斗 / 领奖阶段的节点：(旅程种子, 幕, 节点)
pub type Node=(u64,u8,usize);

#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Outcome {Recorded,Returned(Position),NoEyes,Spent,Unavailable}

#[derive(Default)]
struct Rune {level:Option<Level>,anchor:Option<Position>,spent:bool,seen:bool,fight:Option<(Node,i32,Instant)>}
impl Rune {
    /// 有房间按房间；没有房间按战斗 / 领奖节点（第一次看到这个节点时记下地块与时刻）
    fn locate(&mut self,room:Option<Level>,node:Option<Node>,block:i32,now:Instant)->Option<Level> {
        match node {
            // 同一节点里地块变了（阶段先变、人后传进战斗场地）：跟着改，记录作废也无妨（还没进场地用不了）
            Some(n) if self.fight.is_some_and(|f|f.0==n)=>if let Some(f)=self.fight.as_mut() {f.1=block;},
            Some(n)=>self.fight=Some((n,block,now)),
            None=>self.fight=None,
        }
        room.or(self.fight.map(|((seed,act,node),block,at)|(seed,act,node,block,at)))
    }
    /// 换了一关就把记录和「本关已用」清掉；None（加载中、旅程外）不算换关
    fn enter(&mut self,level:Option<Level>) {
        if level.is_some()&&self.level!=level {self.level=level;self.anchor=None;self.spent=false;}
    }
    fn use_rune(&mut self,inside:bool,here:Position,pay:impl FnOnce()->bool)->Outcome {
        if !inside {return Outcome::Unavailable;}
        if self.spent {return Outcome::Spent;}
        if let Some(anchor)=self.anchor.take() {self.spent=true;return Outcome::Returned(anchor);}
        if !pay() {return Outcome::NoEyes;}
        self.anchor=Some(here);Outcome::Recorded
    }
}
static STATE:Mutex<Option<Rune>>=Mutex::new(None);

/// 每帧（runtime，死瞳的旅程里给 level，其他时候 None）
pub fn tick(world:&mut WorldChrMan,room:Option<Level>,node:Option<Node>,deadeye:bool) {
    let Ok(mut guard)=STATE.lock() else{return};
    let rune=guard.get_or_insert_with(Rune::default);
    let Some(player)=world.main_player.as_mut() else{rune.seen=false;return};
    let level=rune.locate(room,node,i32::from(player.current_block_id),Instant::now());
    rune.enter(level);
    let has=player.chr_ins.special_effect.entries().any(|e|e.param_id==MARK);
    let fresh=has&&!rune.seen;rune.seen=has;
    if !fresh {return;}
    // 摘掉特效，下一次使用又是新挂上的（seen 留着，摘掉之后的那一帧才清，免得同一次使用认两遍）
    player.chr_ins.remove_speffect(MARK);
    let block=i32::from(player.current_block_id);
    let b=&player.block_position;let here=Position{block,xyz:[b.x,b.y,b.z]};
    let alive=player.chr_ins.modules.data.hp>0&&!player.chr_ins.chr_flags1c5.death_flag();
    let inside=deadeye&&alive&&level.is_some_and(|l|l.3==block);
    let outcome=rune.use_rune(inside,here,||super::deadeye::spend_eyes(COST));
    let note=match outcome {
        Outcome::Recorded=>"死瞳的卢恩：已记下这里（消耗 4 枚瞳）",
        Outcome::Returned(anchor)=>{
            let h=&player.chr_ins.modules.physics.position;
            let physics=Position{block,xyz:[h.0,h.1,h.2]};
            match anchor.in_physics_space(here,physics) {
                Some(goal)=>{
                    let p=&mut player.chr_ins.modules.physics;
                    p.position.0=goal.xyz[0];p.position.1=goal.xyz[1];p.position.2=goal.xyz[2];
                    p.last_update_position=p.position;p.chr_proxy_pos_update_requested=true;
                    "死瞳的卢恩：已回到记下的位置"
                },
                None=>"死瞳的卢恩：记下的位置不在这张地图上",
            }
        },
        Outcome::NoEyes=>"死瞳的卢恩：瞳不足 4 枚",
        Outcome::Spent=>"死瞳的卢恩：本关已经回归过，下一关才能再用",
        Outcome::Unavailable=>"死瞳的卢恩：这里不能使用",
    };
    super::deadeye_mark::note(note);
    super::log(format!("DEADEYE_RUNE {outcome:?} level={:?} here={here:?}",level.map(|l|(l.2,l.3))));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn record_then_return_once_per_level() {
        let t=Instant::now();
        let first:Level=(7,1,3,0x0d000000,t);let a=Position{block:0x0d000000,xyz:[1.0,2.0,3.0]};let b=Position{xyz:[9.0,2.0,3.0],..a};
        let mut rune=Rune::default();rune.enter(Some(first));
        // 瞳不够：不记录，也不算用过
        assert_eq!(rune.use_rune(true,a,||false),Outcome::NoEyes);
        assert_eq!(rune.use_rune(true,a,||true),Outcome::Recorded);
        // 回归时不再花瞳
        assert_eq!(rune.use_rune(true,b,||panic!("no second payment")),Outcome::Returned(a));
        assert_eq!(rune.use_rune(true,b,||true),Outcome::Spent);
        // 加载中（None）不算换关
        rune.enter(None);assert_eq!(rune.use_rune(true,b,||true),Outcome::Spent);
        // 下一关可以再用
        rune.enter(Some((7,1,4,0x0d000000,t)));
        assert_eq!(rune.use_rune(true,b,||true),Outcome::Recorded);
        // 记了没回归就离开：记录作废，下一关重新记录要再花瞳
        let mut paid=false;
        rune.enter(Some((7,1,5,0x0d000000,t)));
        assert_eq!(rune.use_rune(true,a,||{paid=true;true}),Outcome::Recorded);assert!(paid);
        // 同一节点重打（进房时刻不同）也算新的一关
        rune.enter(Some((7,1,5,0x0d000000,t+std::time::Duration::from_secs(1))));
        assert_eq!(rune.use_rune(true,b,||true),Outcome::Recorded);
        // 战斗房：没有 Room，按节点；领奖还是同一关，换节点 / 死亡（阶段离开节点）是新的一关
        let mut rune=Rune::default();let blk=0x0d000000;
        let l1=rune.locate(None,Some((7,1,8)),blk,t);rune.enter(l1);
        assert_eq!(rune.use_rune(true,a,||true),Outcome::Recorded);
        let l2=rune.locate(None,Some((7,1,8)),blk,t+std::time::Duration::from_secs(5));assert_eq!(l1,l2);rune.enter(l2);
        assert_eq!(rune.use_rune(true,b,||true),Outcome::Returned(a));
        let l3=rune.locate(None,None,blk,t);rune.enter(l3);assert_eq!(l3,None);
        let l4=rune.locate(None,Some((7,1,8)),blk,t+std::time::Duration::from_secs(9));assert_ne!(l4,l1);rune.enter(l4);
        assert_eq!(rune.use_rune(true,a,||true),Outcome::Recorded);
        // 阶段先切到战斗、人后传进场地：地块跟着变，进场地后可以用
        let mut rune=Rune::default();
        let l=rune.locate(None,Some((7,1,10)),0x3c000000,t);rune.enter(l);
        let l=rune.locate(None,Some((7,1,10)),blk,t);rune.enter(l);assert_eq!(l.map(|l|l.3),Some(blk));
        assert_eq!(rune.use_rune(true,a,||true),Outcome::Recorded);
        let l=rune.locate(None,Some((7,1,10)),blk,t);rune.enter(l);
        assert_eq!(rune.use_rune(true,b,||true),Outcome::Returned(a));
        // 房间优先
        let room=Some((7,1,9,blk,t));assert_eq!(rune.locate(room,Some((7,1,9)),blk,t),room);
        // 旅程外 / 不是死瞳：不能用，状态不变
        assert_eq!(rune.use_rune(false,a,||true),Outcome::Unavailable);
        assert_eq!(rune.use_rune(true,a,||true),Outcome::Spent);
    }
}
