use serde::{Deserialize,Serialize};
use crate::{party_roster::Roster,RuleResult};
pub const VERSION:u32=103;
#[derive(Clone,Debug,Serialize,Deserialize)]
pub enum Payload {
    Chat{session:u64,sender:u64,text:String},
    Reconnect{session:u64,message:crate::party_reconnect::Message},
    Handshake(Message),
    Report{session:u64,report:crate::party_game::Report},
    Order{session:u64,order:crate::party_game::Order},
    Fault{session:u64},
    Latency{session:u64,snapshot:crate::party_latency::Snapshot},
}
/// 队友的爬塔版本不同或太旧（协议版本、缺少兼容信息）
pub const OUTDATED:&str="队友的爬塔版本和你不同，无法一起开始。请所有人在启动器里更新到同一个最新版本，再重新进房。";
/// 已经开局后有队友断线重连：运行时据此在大赐福重新组队（lobby_reconnect_error 用它判断）
pub const RECONNECTED:&str="有队友断线后又重新连上了，需要重新组队。请所有人回到大赐福，稍等几秒会自动重新确认。";
/// 双方看到的成员名单不同（有人刚进出房间）
pub const ROSTER_CHANGED:&str="队伍成员刚发生变化，正在重新确认，请稍等几秒。";
#[derive(Serialize,Deserialize)]
struct Envelope {magic:String,version:u32,payload:Payload}
impl Payload {
    pub fn encode(&self)->RuleResult<Vec<u8>> {
        let bytes=serde_json::to_vec(&Envelope{magic:"ERDTREE-PARTY".into(),version:VERSION,payload:self.clone()}).map_err(|_|"消息序列化失败")?;
        if bytes.len()>256*1024 {return Err("队伍消息过大".into());}Ok(bytes)
    }
    pub fn decode(bytes:&[u8])->RuleResult<Self> {
        if bytes.len()>256*1024{return Err("队伍消息过大".into());}
        let header:serde_json::Value=serde_json::from_slice(bytes).map_err(|_|"队伍消息格式无效")?;
        if let Some(version)=header.get("version").and_then(|v|v.as_u64()) {
            if version!=u64::from(VERSION){return Err(format!("你和队友的爬塔版本不同，无法一起开始。请所有人在启动器里更新到同一个最新版本，再重新进房。（通信版本：你 {VERSION}，对方 {version}）"));}
        }
        let envelope:Envelope=serde_json::from_value(header).map_err(|_|"队伍消息格式无效")?;
        if envelope.magic!="ERDTREE-PARTY"||envelope.version!=VERSION{return Err(OUTDATED.into());}
        Ok(envelope.payload)
    }
}
fn yes()->bool {true}
/// Hello 的 dlc：本机是否按「有 DLC」运行（启动器里 DLC 设为「有 DLC」）；Commit 的 dlc：房主定下的整队模式，
/// 所有人都有 DLC 才按有 DLC 运行，有一个人没有就整队按「没有 DLC」运行（DLC 敌人、物品都不出）
#[derive(Clone,Debug,Serialize,Deserialize)]
pub enum Message {
    Hello{version:u32,nonce:u64,members:Vec<u64>,#[serde(default="yes")]dlc:bool,#[serde(default)]compatibility:Option<crate::party_compat::Compatibility>},
    Offer{nonce:u64,session:u64,seed:u64,members:Vec<u64>,#[serde(default)]compatibility:Option<crate::party_compat::Compatibility>},
    Ack{nonce:u64,session:u64},
    Commit{nonce:u64,session:u64,#[serde(default="yes")]dlc:bool},
    Reject{nonce:u64,reason:String},
}
pub struct Handshake {
    roster:Roster,nonce:u64,session:Option<(u64,u64)>,
    peers:Vec<(u64,Option<u64>,bool)>,committed:bool,
    /// 本机是否有 DLC；房主另记每个队员 Hello 里报的；party_dlc 是提交后整队用的模式
    dlc:bool,peer_dlc:Vec<(u64,bool)>,party_dlc:Option<bool>,
    compatibility:Option<crate::party_compat::Compatibility>,
    host_rules:Option<[i32;10]>,
    /// 握手时队友报来的兼容信息里和本机不同的插件或无缝设置提示（只提示，不拦截）
    plugin_notes:Vec<String>,
}
impl Handshake {
    pub fn plugin_notices(&self)->&[String] {&self.plugin_notes}
    pub fn host_rules(&self)->Option<[i32;10]> {self.host_rules.or_else(||(self.roster.local==self.roster.host).then(||self.compatibility.as_ref().map(|c|c.rules)).flatten())}
    pub fn restored(roster:Roster,session:u64,seed:u64,dlc:bool,profile:crate::party_compat::Compatibility)->RuleResult<Self> {
        let mut handshake=Self::new(roster,session,seed)?.with_compatibility(profile)?;
        handshake.session=Some((session,seed));handshake.committed=true;handshake.party_dlc=Some(dlc);
        Ok(handshake)
    }
    pub fn new(roster:Roster,nonce:u64,seed:u64)->RuleResult<Self> {
        if nonce==0||roster.members.len()<2||roster.members.len()>crate::party_roster::MAX_PLAYERS
            ||!roster.members.contains(&roster.local)||!roster.members.contains(&roster.host)
            ||roster.members.contains(&0)||roster.members.windows(2).any(|p|p[0]>=p[1]) {return Err("没能确认队伍里有哪些玩家。请所有人退出房间，由房主重新开房后再加入。".into());}
        let peers=roster.members.iter().filter(|&&id|id!=roster.local).map(|&id|(id,None,false)).collect();
        let session=(roster.local==roster.host).then_some((nonce,seed));
        Ok(Self{roster,nonce,session,peers,committed:false,dlc:true,peer_dlc:vec![],party_dlc:None,compatibility:None,host_rules:None,plugin_notes:vec![]})
    }
    /// 本机是否按「有 DLC」运行，默认有
    pub fn with_dlc(mut self,dlc:bool)->Self {self.dlc=dlc;self}
    pub fn with_compatibility(mut self,profile:crate::party_compat::Compatibility)->RuleResult<Self> {
        profile.validate()?;self.compatibility=Some(profile);Ok(self)
    }
    pub fn hello(&self)->Option<(u64,Message)> {
        (self.roster.local!=self.roster.host&&!self.committed).then(||(self.roster.host,Message::Hello{version:VERSION,nonce:self.nonce,members:self.roster.members.clone(),dlc:self.dlc,compatibility:self.compatibility.clone()}))
    }
    pub fn ready(&self)->Option<(u64,u64)> {self.committed.then_some(self.session).flatten()}
    /// 提交后整队是否按「有 DLC」运行
    pub fn party_dlc(&self)->Option<bool> {self.committed.then_some(self.party_dlc).flatten()}
    pub fn waiting_peers(&self)->Vec<u64> {
        if self.committed {return vec![];}
        if self.roster.local!=self.roster.host {return vec![self.roster.host];}
        self.peers.iter().filter(|p|!p.2).map(|p|p.0).collect()
    }
    /// 握手还没完成时给玩家看的说明。玩家用 Steam ID 表示，原生层显示前会换成角色名
    pub fn waiting_reason(&self)->String {
        if self.roster.local!=self.roster.host {
            return format!("无缝已识别队伍，正在等待房主 {} 的爬塔握手回应。\n系统会自动重试，无需反复点击。等待较久时会重新连接未回应的爬塔消息通道；若仍无回应，请保留双方日志。",self.roster.host);
        }
        let names=|ids:Vec<u64>|ids.iter().map(u64::to_string).collect::<Vec<_>>().join("、");
        let silent=names(self.peers.iter().filter(|p|p.1.is_none()).map(|p|p.0).collect());
        let syncing=names(self.peers.iter().filter(|p|p.1.is_some()&&!p.2).map(|p|p.0).collect());
        let mut text=format!("还有队友没准备好（队伍 {} 人），暂时不能开始。",self.roster.members.len());
        if !silent.is_empty() {text+=&format!("\n还没有回应：{silent}");}
        if !syncing.is_empty() {text+=&format!("\n正在确认，请稍等几秒：{syncing}");}
        if !silent.is_empty() {
            text+="\n\n无缝已识别队友，但尚未收到这些队友的爬塔握手回应。\n系统正在自动重试；等待较久时会重新连接未回应的爬塔消息通道。\n请等待队友加载完成；若持续无回应，请保留双方日志。";
        }
        text
    }
    pub fn receive_lobby(&mut self,sender:u64,message:Message)->RuleResult<Vec<(u64,Message)>> {
        if matches!(&message,Message::Hello{version,..} if *version!=VERSION){return Err(OUTDATED.into());}
        self.preflight(sender,&message)?;
        if matches!(&message,Message::Reject{nonce,..} if self.reject_matches(sender,*nonce)){return self.receive(sender,message);}
        if let Message::Hello{version,nonce,members,..}=&message {
            if self.roster.local==self.roster.host&&*version==VERSION&&*nonce!=0&&members==&self.roster.members {
                if let Some(peer)=self.peers.iter_mut().find(|p|p.0==sender) {
                    if peer.1.is_some_and(|old|old!=*nonce) {
                        if self.committed {return Err(RECONNECTED.into());}
                        peer.1=Some(*nonce);peer.2=false;
                    }
                }
            }
        }
        // Joining peers can still have the previous roster or nonce; await their next hello.
        Ok(self.receive(sender,message).unwrap_or_default())
    }
    pub fn receive(&mut self,sender:u64,message:Message)->RuleResult<Vec<(u64,Message)>> {
        if sender==self.roster.local||!self.roster.members.contains(&sender){return Err("收到了不在这支队伍里的玩家发来的消息，已忽略。".into());}
        self.preflight(sender,&message)?;
        let host=self.roster.local==self.roster.host;
        match message {
            Message::Hello{version,nonce,members,dlc,..} if host=>{
                if version!=VERSION||nonce==0||members!=self.roster.members{return Err(ROSTER_CHANGED.into());}
                let peer=self.peers.iter_mut().find(|p|p.0==sender).unwrap();
                if peer.1.is_some_and(|old|old!=nonce){return Err(RECONNECTED.into());}
                peer.1=Some(nonce);
                self.peer_dlc.retain(|p|p.0!=sender);self.peer_dlc.push((sender,dlc));
                let (session,seed)=self.session.unwrap();
                Ok(vec![(sender,Message::Offer{nonce,session,seed,members:self.roster.members.clone(),compatibility:self.compatibility.clone()})])
            },
            Message::Offer{nonce,session,seed,members,..} if !host&&sender==self.roster.host=>{
                if nonce!=self.nonce||session==0||members!=self.roster.members
                    ||self.session.is_some_and(|s|s!=(session,seed)){return Err("收到了上一次组队留下的旧消息，已忽略，稍后会自动重试。".into());}
                self.session=Some((session,seed));
                Ok(vec![(sender,Message::Ack{nonce:self.nonce,session})])
            },
            Message::Ack{nonce,session} if host=>{
                let peer=self.peers.iter_mut().find(|p|p.0==sender).unwrap();
                if peer.1!=Some(nonce)||self.session.unwrap().0!=session{return Err("收到了上一次组队留下的旧确认，已忽略，稍后会自动重试。".into());}
                peer.2=true;
                if !self.peers.iter().all(|p|p.2){return Ok(vec![]);}
                self.committed=true;
                let dlc=self.dlc&&self.peers.iter().all(|p|self.peer_dlc.iter().find(|d|d.0==p.0).is_none_or(|d|d.1));
                self.party_dlc=Some(dlc);
                Ok(self.peers.iter().map(|p|(p.0,Message::Commit{nonce:p.1.unwrap(),session,dlc})).collect())
            },
            Message::Commit{nonce,session,dlc} if !host&&sender==self.roster.host=>{
                if nonce!=self.nonce||self.session.is_none_or(|s|s.0!=session){return Err("收到了上一次组队留下的旧确认，已忽略，稍后会自动重试。".into());}
                self.committed=true;self.party_dlc=Some(dlc);Ok(vec![])
            },
            Message::Reject{nonce,reason} if self.reject_matches(sender,nonce)=>{
                if reason.len()>512||reason.is_empty(){return Err("队友那边无法开始，但没有说明原因。请队友查看自己游戏里的提示。".into());}
                Err(format!("队友 {sender} 那边无法开始：{reason}"))
            },
            _=>Err("收到了不该由这位玩家发出的组队消息，已忽略。".into()),
        }
    }
    fn reject_matches(&self,sender:u64,nonce:u64)->bool {
        sender!=self.roster.local&&self.roster.members.contains(&sender)&&if self.roster.local==self.roster.host {
            self.peers.iter().any(|p|p.0==sender&&p.1==Some(nonce))
        }else{sender==self.roster.host&&nonce==self.nonce}
    }
    pub fn rejections(&self,sender:u64,message:&Message,reason:&str)->Vec<(u64,Message)> {
        if sender==self.roster.local||!self.roster.members.contains(&sender){return vec![];}
        let reason=reason.chars().take(120).collect::<String>();
        match message {
            Message::Hello{nonce,..} if self.roster.local==self.roster.host&&*nonce!=0=>self.peers.iter().filter_map(|peer|{
                let nonce=if peer.0==sender{Some(*nonce)}else{peer.1}?;
                Some((peer.0,Message::Reject{nonce,reason:reason.clone()}))
            }).collect(),
            Message::Offer{nonce,..} if self.roster.local!=self.roster.host&&sender==self.roster.host&&*nonce==self.nonce=>vec![(sender,Message::Reject{nonce:*nonce,reason})],
            _=>vec![],
        }
    }
    fn preflight(&mut self,sender:u64,message:&Message)->RuleResult<()> {
        if sender==self.roster.local||!self.roster.members.contains(&sender){return Ok(());}
        let remote=match message {
            Message::Hello{nonce,members,compatibility,..} if self.roster.local==self.roster.host&&*nonce!=0&&members==&self.roster.members=>compatibility,
            Message::Offer{nonce,members,compatibility,..} if self.roster.local!=self.roster.host&&sender==self.roster.host&&*nonce==self.nonce&&members==&self.roster.members=>compatibility,
            _=>return Ok(()),
        };
        match (&self.compatibility,remote) {
            (Some(local),Some(remote))=>{
                local.check(remote)?;
                if self.roster.local!=self.roster.host&&sender==self.roster.host {
                    self.host_rules=Some(remote.rules);
                    if let Some(note)=crate::party_compat::rules_notice(remote,local)&&!self.plugin_notes.contains(&note)&&self.plugin_notes.len()<8 {self.plugin_notes.push(note);}
                }
                if let Some(note)=crate::party_compat::plugin_notice(sender,local,remote)&&!self.plugin_notes.contains(&note)&&self.plugin_notes.len()<8 {self.plugin_notes.push(note);}
                Ok(())
            },
            (None,None)=>Ok(()),
            _=>Err(OUTDATED.into()),
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn pending_peer_restart_replaces_nonce_and_rejects_old_ack() {
        let mut host=state(1);
        let mut first=state(2);
        let hello=first.hello().unwrap().1;
        let offer=host.receive_lobby(2,hello).unwrap().remove(0).1;
        let stale_ack=first.receive_lobby(1,offer).unwrap().remove(0).1;
        host.receive_lobby(2,stale_ack.clone()).unwrap();
        let mut restarted=Handshake::new(Roster{local:2,host:1,members:vec![1,2,3]},202,99).unwrap();
        let offer=host.receive_lobby(2,restarted.hello().unwrap().1).unwrap().pop().expect("restarted guest must receive a fresh offer").1;
        assert!(host.receive_lobby(2,stale_ack).unwrap().is_empty());
        assert!(host.ready().is_none());
        let ack=restarted.receive_lobby(1,offer).unwrap().remove(0).1;
        assert!(host.receive_lobby(2,ack).unwrap().is_empty());
        let mut third=state(3);
        let offer=host.receive_lobby(3,third.hello().unwrap().1).unwrap().remove(0).1;
        let ack=third.receive_lobby(1,offer).unwrap().remove(0).1;
        for (id,commit) in host.receive_lobby(3,ack).unwrap() {
            if id==2 {restarted.receive_lobby(1,commit).unwrap();}else{third.receive_lobby(1,commit).unwrap();}
        }
        assert_eq!(host.ready(),Some((101,42)));
        assert_eq!(restarted.ready(),host.ready());assert_eq!(third.ready(),host.ready());
    }
    #[test]
    fn committed_peer_restart_requests_a_new_lobby_session() {
        let mut host=Handshake::new(Roster{local:1,host:1,members:vec![1,2]},101,42).unwrap();
        let mut guest=Handshake::new(Roster{local:2,host:1,members:vec![1,2]},102,42).unwrap();
        let offer=host.receive_lobby(2,guest.hello().unwrap().1).unwrap().remove(0).1;
        let ack=guest.receive_lobby(1,offer).unwrap().remove(0).1;
        host.receive_lobby(2,ack).unwrap();
        let error=host.receive_lobby(2,Message::Hello{version:VERSION,nonce:202,members:vec![1,2],dlc:true,compatibility:None}).unwrap_err();
        assert!(error.contains("重新连上"));assert_eq!(host.ready(),Some((101,42)));
    }
    #[test]
    fn diagnostics_separate_missing_response_from_version_conflict() {
        let mut host=state(1);
        assert!(host.waiting_reason().contains("还没有回应：2"));
        host.receive(2,super::Message::Hello{version:super::VERSION,nonce:102,members:vec![1,2,3],dlc:true,compatibility:None}).unwrap();
        assert!(host.waiting_reason().contains("请稍等几秒：2"));
        assert!(host.waiting_reason().contains("还没有回应：3"));
        let bytes=br#"{"magic":"ERDTREE-PARTY","version":1,"payload":{"UnknownFutureMessage":{}}}"#;
        let error=super::Payload::decode(bytes).unwrap_err();
        assert!(error.contains(&format!("你 {}，对方 1",super::VERSION)));
        assert!(state(2).waiting_reason().contains("等待房主 1"));
    }
    #[test]
    fn retry_targets_only_unconfirmed_peers_and_preserves_nonce() {
        let mut host=state(1);let mut guest=state(2);
        assert_eq!(host.waiting_peers(),vec![2,3]);
        assert_eq!(guest.waiting_peers(),vec![1]);
        let hello=guest.hello().unwrap().1;
        let offer=host.receive_lobby(2,hello.clone()).unwrap().remove(0).1;
        let ack=guest.receive_lobby(1,offer).unwrap().remove(0).1;
        host.receive_lobby(2,ack).unwrap();
        assert_eq!(host.waiting_peers(),vec![3]);
        assert!(matches!(guest.hello().unwrap().1,Message::Hello{nonce:102,..}));
        assert!(!host.waiting_reason().contains("不是直接开"));
    }
    use super::*;
    fn state(local:u64)->Handshake {Handshake::new(Roster{local,host:1,members:vec![1,2,3]},100+local,42).unwrap()}
    #[test]
    fn growing_and_shrinking_lobby_recommits_up_to_eight_players() {
        for count in (2..=crate::party_roster::MAX_PLAYERS as u64).chain((2..8).rev()) {
            let members=(1..=count).collect::<Vec<_>>();
            let mut states=members.iter().map(|&local|Handshake::new(Roster{local,host:1,members:members.clone()},count*100+local,42).unwrap()).collect::<Vec<_>>();
            assert!(states[0].receive_lobby(2,Message::Hello{version:VERSION,nonce:102,members:vec![1,2,99],dlc:true,compatibility:None}).unwrap().is_empty());
            assert!(states[0].ready().is_none());
            for id in 2..=count {
                let guest=id as usize-1;
                assert!(states[guest].receive_lobby(1,Message::Commit{nonce:102,session:101,dlc:true}).unwrap().is_empty());
                let hello=states[guest].hello().unwrap().1;
                let offer=states[0].receive_lobby(id,hello).unwrap().remove(0).1;
                let ack=states[guest].receive_lobby(1,offer).unwrap().remove(0).1;
                let commits=states[0].receive_lobby(id,ack).unwrap();
                if id<count {assert!(commits.is_empty());assert!(states[0].ready().is_none());}
                for (target,message) in commits {states[target as usize-1].receive_lobby(1,message).unwrap();}
            }
            for state in &states {assert_eq!(state.ready(),Some((count*100+1,42)));}
            assert!(states[0].receive_lobby(2,Message::Hello{version:VERSION-1,nonce:102,members,dlc:true,compatibility:None}).is_err());
        }
    }
    #[test]
    fn frames_reject_wrong_protocol_and_excessive_payloads() {
        let frame=Payload::Handshake(state(2).hello().unwrap().1);
        let bytes=frame.encode().unwrap();assert!(Payload::decode(&bytes).is_ok());
        let mut value:serde_json::Value=serde_json::from_slice(&bytes).unwrap();
        value["version"]=4.into();assert!(Payload::decode(&serde_json::to_vec(&value).unwrap()).is_err());
        value["version"]=VERSION.into();value["magic"]="other-mod".into();
        assert!(Payload::decode(&serde_json::to_vec(&value).unwrap()).is_err());
        assert!(Payload::decode(&vec![0;256*1024+1]).is_err());
    }
    #[test]
    fn all_members_ack_before_commit_and_share_seed() {
        let mut host=state(1);let mut a=state(2);let mut b=state(3);
        for guest in [&mut a,&mut b] {
            let id=guest.roster.local;
            let hello=guest.hello().unwrap().1;
            let offer=host.receive(id,hello).unwrap().remove(0).1;
            let ack=guest.receive(1,offer).unwrap().remove(0).1;
            assert!(guest.ready().is_none());
            let commits=host.receive(id,ack).unwrap();
            if id==2 {assert!(commits.is_empty());assert!(host.ready().is_none());}
        }
        let commits=host.receive(3,Message::Ack{nonce:103,session:101}).unwrap();
        for (id,message) in commits {if id==2 {a.receive(1,message).unwrap();}else{b.receive(1,message).unwrap();}}
        assert_eq!(host.ready(),Some((101,42)));assert_eq!(a.ready(),host.ready());assert_eq!(b.ready(),host.ready());
        assert!(a.hello().is_none());
    }
    #[test]
    fn party_runs_without_dlc_when_any_member_lacks_it() {
        for (host_dlc,guest_dlc,expected) in [(true,true,true),(false,false,false),(true,false,false),(false,true,false)] {
            let mut host=Handshake::new(Roster{local:1,host:1,members:vec![1,2,3]},101,42).unwrap().with_dlc(host_dlc);
            let mut a=Handshake::new(Roster{local:2,host:1,members:vec![1,2,3]},102,42).unwrap().with_dlc(guest_dlc);
            let mut b=Handshake::new(Roster{local:3,host:1,members:vec![1,2,3]},103,42).unwrap().with_dlc(true);
            assert!(host.party_dlc().is_none());
            let mut commits=vec![];
            for guest in [&mut a,&mut b] {
                let id=guest.roster.local;
                let offer=host.receive(id,guest.hello().unwrap().1).unwrap().remove(0).1;
                let ack=guest.receive(1,offer).unwrap().remove(0).1;
                commits.extend(host.receive(id,ack).unwrap());
            }
            for (id,message) in commits {if id==2 {a.receive(1,message).unwrap();}else{b.receive(1,message).unwrap();}}
            for state in [&host,&a,&b] {assert_eq!(state.party_dlc(),Some(expected),"host={host_dlc} guest={guest_dlc}");}
        }
    }
    #[test]
    fn stale_spoofed_or_different_roster_messages_do_not_unlock() {
        let mut guest=state(2);let mut host=state(1);
        assert!(guest.receive(1,Message::Commit{nonce:102,session:101,dlc:true}).is_err());
        for (sender,nonce,members) in [(3,102,vec![1,2,3]),(1,99,vec![1,2,3]),(1,102,vec![1,2])] {
            assert!(guest.receive(sender,Message::Offer{nonce,session:101,seed:42,members,compatibility:None}).is_err());
        }
        assert!(host.receive(2,Message::Ack{nonce:102,session:101}).is_err());
        assert!(host.receive(9,Message::Hello{version:VERSION,nonce:109,members:vec![1,2,3],dlc:true,compatibility:None}).is_err());
        assert!(host.ready().is_none());assert!(guest.ready().is_none());
    }
}
