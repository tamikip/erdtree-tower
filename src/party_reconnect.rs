use serde::{Deserialize,Serialize};
use crate::{Run,Phase,RuleResult,party_compat::Compatibility};

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ticket {
    pub version:u32,pub owner:(u32,i32),pub player:u64,pub host:u64,pub session:u64,pub seed:u64,pub generation:u64,
}
impl Ticket {
    pub fn encode(&self)->RuleResult<String> {serde_json::to_string(self).map_err(|e|e.to_string())}
    pub fn decode(text:&str)->RuleResult<Self> {
        if text.len()>4096{return Err("重连凭据过大".into());}
        serde_json::from_str(text).map_err(|_|"重连凭据损坏；原旅程存档仍保留".into())
    }
    pub fn matches(&self,owner:(u32,i32),player:u64,host:u64,run:&Run)->bool {
        self.version==crate::party_handshake::VERSION&&self.owner==owner&&owner.1>=0
            &&self.player==player&&self.host==host&&player!=host&&player!=0&&host!=0&&self.session!=0
            &&self.seed==run.initial_seed.unwrap_or(run.seed)&&!matches!(run.phase,Phase::Dead|Phase::Won)
    }
}

#[derive(Clone,Debug,Serialize,Deserialize)]
pub enum Message {
    Request{nonce:u64,seed:u64,generation:u64,profile:Compatibility,dlc:bool},
    Queued{nonce:u64},
    Offer{nonce:u64,checkpoint:Checkpoint,dlc:bool,members:Vec<u64>,block:i32},
    Ack{nonce:u64,epoch:u64},
    Ready{nonce:u64,epoch:u64},
    FreshLobby{nonce:u64},
    ResumeLobby{nonce:u64},
    Reject{nonce:u64,reason:String},
}

#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Checkpoint {
    pub epoch:u64,
    seed:u64,initial:u64,act:u8,schema:u32,law:crate::law::Law,
    #[serde(default)] endless:bool,
    #[serde(default,skip_serializing_if="Option::is_none")] ending_route:Option<crate::ending::Ending>,
    #[serde(default,skip_serializing_if="Option::is_none")] ending_target:Option<crate::ending::EndingRelic>,
    #[serde(default,skip_serializing_if="Vec::is_empty")] ending_relics:Vec<crate::ending::EndingRelic>,
    visited:Vec<usize>,completed_nodes:u32,completed_battles:u32,reached_layer:usize,
}
impl Checkpoint {
    pub fn of(run:&Run,epoch:u64)->RuleResult<Self> {
        run.validate()?;
        if run.phase!=Phase::Map||run.contract_pending()||run.retry_node.is_some()||run.debug {
            return Err("等待房主完成当前房间并回到路线图；调试旅程不支持重连".into());
        }
        Ok(Self{epoch,seed:run.seed,initial:run.initial_seed.unwrap_or(run.seed),act:run.act,schema:run.schema,
            law:run.law,endless:run.endless,ending_route:run.ending_route,ending_target:run.ending_target,
            ending_relics:run.ending_relics.clone(),visited:run.visited.clone(),completed_nodes:run.completed_nodes,
            completed_battles:run.completed_battles,reached_layer:run.reached_layer})
    }
    pub fn restore(&self,local:&Run)->RuleResult<Run> {
        local.validate()?;
        let in_finale=self.act==4&&matches!(self.schema,9..=crate::FINALE_SCHEMA)&&self.ending_route.is_some();
        let max_act=if self.endless {crate::MAX_ENDLESS_ACT}else if in_finale {4}else{3};
        // 掉线期间全队在登顶或隐藏终幕后选了继续深入：本机还是普通旅程，按房主的进度补上
        let descended=self.endless&&!local.endless&&self.act>3;
        if self.initial!=local.initial_seed.unwrap_or(local.seed)||self.law!=local.law||self.endless!=local.endless&&!descended||self.act<local.act||self.act>max_act
            ||self.completed_nodes<local.completed_nodes||self.completed_battles<local.completed_battles
            ||self.act==local.act&&(!self.visited.starts_with(&local.visited)||self.seed!=local.seed)
            ||crate::party_game::act_seed(self.initial,self.act)?!=self.seed
            ||matches!(local.phase,Phase::Dead|Phase::Won)||local.debug {
            return Err("重连旅程不匹配或进度发生回退，已保留本机存档".into());
        }
        let mut next=local.clone();
        if !self.ending_relics.is_empty() {next.merge_ending_relics(&self.ending_relics);}
        if let Some(route)=self.ending_route {next.ending_route=Some(route);}
        if let Some(target)=self.ending_target {next.ending_target=Some(target);}
        if self.act>4&&self.ending_route.is_some()&&next.achieved_ending.is_none() {next.achieved_ending=self.ending_route;}
        for act in local.act+1..=self.act {
            next.act=act;next.seed=crate::party_game::act_seed(self.initial,act)?;
            if let Some(old)=&next.contract {next.contract=Some(old.next_act(next.reward_seed(),next.class,act));}
        }
        if self.act>3 {next.larval_gift.clear_pending();}
        next.endless=self.endless;next.summited|=self.act>3;next.summit_decided=false;
        next.act=self.act;next.seed=self.seed;next.schema=self.schema;next.initial_seed=Some(self.initial);
        next.nodes=crate::law_graph(self.seed,self.schema,self.law);next.visited=self.visited.clone();
        next.completed_nodes=self.completed_nodes;next.completed_battles=self.completed_battles;next.reached_layer=self.reached_layer;
        next.phase=Phase::Map;next.checkpoint=None;next.retry_node=None;next.preparing_combat=None;
        next.regional_event=Default::default();next.shop_purchased=0;next.shop_stock=None;next.elite_buffs.clear();
        next.validate()?;Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Class,NodeKind};
    fn boss(run:&Run)->usize {run.nodes.iter().position(|n|n.kind==NodeKind::Boss).unwrap()}
    #[test]
    fn a_member_who_dropped_before_the_summit_rejoins_the_deeper_run() {
        let mut host=Run::new(42,Class::Samurai);host.initial_seed=Some(42);
        for _ in 0..2 {let id=boss(&host);host.finish(id);}
        let mut guest=host.clone();guest.class=Class::Hero;
        host.endless=true;let id=boss(&host);host.finish(id);assert_eq!(host.act,4);
        let restored=Checkpoint::of(&host,3).unwrap().restore(&guest).unwrap();
        assert!(restored.endless&&restored.summited);
        assert_eq!((restored.act,restored.seed,restored.nodes.clone(),restored.class),(4,host.seed,host.nodes.clone(),Class::Hero));
        // 反过来，或者还没越过第 3 幕，仍然算两局不同的旅程
        let mut normal=guest.clone();normal.class=Class::Samurai;
        assert!(Checkpoint::of(&normal,3).unwrap().restore(&host).is_err());
        let mut early=guest.clone();early.endless=true;assert!(Checkpoint::of(&early,3).unwrap().restore(&guest).is_err());
    }
}
