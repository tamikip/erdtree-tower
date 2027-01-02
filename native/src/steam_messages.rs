use std::{ffi::{c_void,CStr},ptr::NonNull};
use erdtree_tower::party_roster::Roster;

const CHANNEL:i32=0x4554;
const MAX_PACKET:usize=256*1024;
/// SteamNetworkingSend flags: Reliable (8) | NoNagle (1) | AutoRestartBrokenSession (32).
const SEND_FLAGS:i32=8|1|32;
const RECEIVE_BATCH:usize=32;
const MAX_RECEIVE_BATCHES:usize=8;
#[repr(C)]
struct Identity {bytes:[u8;136]}
#[repr(C)]
struct Message {data:*const u8,size:i32,connection:u32,peer:Identity}
type Interface=unsafe extern "C" fn()->*mut c_void;
type SetIdentity=unsafe extern "C" fn(*mut Identity,u64);
type GetIdentity=unsafe extern "C" fn(*const Identity)->u64;
type Send=unsafe extern "C" fn(*mut c_void,*const Identity,*const u8,u32,i32,i32)->i32;
type Receive=unsafe extern "C" fn(*mut c_void,i32,*mut *mut Message,i32)->i32;
type Release=unsafe extern "C" fn(*mut Message);
type Close=unsafe extern "C" fn(*mut c_void,*const Identity,i32)->bool;
type Accept=unsafe extern "C" fn(*mut c_void,*const Identity)->bool;
type ConnectionInfo=unsafe extern "C" fn(*mut c_void,*const Identity,*mut c_void,*mut RealtimeStatus)->i32;
// Steamworks SteamNetConnectionRealTimeStatus_t (NetworkingMessages002).
#[repr(C)]
#[derive(Default)]
struct RealtimeStatus {
    state:i32,ping:i32,quality:[f32;2],rates:[f32;4],
    send_rate_bps:i32,pending_unreliable:i32,pending_reliable:i32,unacked_reliable:i32,
    queue_time:i64,reserved:[u32;16],
}
// Steamworks SteamNetConnectionInfo_t：断线时读 end_reason / end_debug，弄清 Steam 连接为何中断。
#[repr(C)]
struct ConnInfo {
    identity:[u8;136],user_data:i64,listen:u32,addr:[u8;18],pad:u16,pop_remote:u32,pop_relay:u32,
    state:i32,end_reason:i32,end_debug:[u8;128],description:[u8;128],flags:i32,reserved:[u32;63],
}
const NET_LOG_INTERVAL:std::time::Duration=std::time::Duration::from_secs(30);
const MESSAGES_ENTRY:&CStr=c"SteamAPI_SteamNetworkingMessages_SteamAPI_v002";
fn messages_module(mut lookup:impl FnMut(&str,&CStr)->Option<(*mut c_void,*mut c_void)>)->Result<(*mut c_void,*mut c_void,&'static str),String> {
    for name in ["steam_api64_o.dll","steam_api64.dll"] {
        if let Some((module,entry))=lookup(name,MESSAGES_ENTRY).filter(|(module,entry)|!module.is_null()&&!entry.is_null()) {
            return Ok((module,entry,name));
        }
    }
    Err("未找到已加载的原始 Steam 消息接口；已停止调用不兼容的转发入口".into())
}
#[link(name="kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name:*const u16)->*mut c_void;
    fn GetProcAddress(module:*mut c_void,name:*const i8)->*mut c_void;
}

pub struct Transport {
    interface:NonNull<c_void>,set:SetIdentity,get:GetIdentity,
    send:Send,receive:Receive,release:Release,close:Close,accept:Accept,roster:Roster,
    connection_info:Option<ConnectionInfo>,
    accepted:std::cell::Cell<Option<std::time::Instant>>,
    net_logged:std::cell::Cell<Option<std::time::Instant>>,
}
// Access remains serialized by the runtime lock; no interface call overlaps another.
unsafe impl std::marker::Send for Transport {}
pub struct Pending {
    pub roster:Roster,
    transport:Transport,
    handshake:erdtree_tower::party_handshake::Handshake,
    hello:std::time::Instant,
    started:std::time::Instant,
    packets:Vec<(u64,erdtree_tower::party_handshake::Payload)>,
    failure:Option<String>,
}
fn log_peer_diag(peer:u64,message:&erdtree_tower::party_handshake::Message) {
    match message {
        erdtree_tower::party_handshake::Message::Hello{version,dlc,compatibility:Some(c),..}=>{
            super::log_repeating(format!(
                "PARTY_PEER_DIAG peer={peer} role=guest proto={version} build={} seamless={} assets={} dlc={dlc} plugins={:?} mods={:?} diag=\"{}\"",
                c.tower_build,c.seamless_version,c.assets,c.plugins,c.gameplay_mods,c.diag
            ));
        }
        erdtree_tower::party_handshake::Message::Offer{session,seed,compatibility:Some(c),..}=>{
            super::log_repeating(format!(
                "PARTY_PEER_DIAG peer={peer} role=host session={session} seed={seed} build={} seamless={} assets={} plugins={:?} mods={:?} diag=\"{}\"",
                c.tower_build,c.seamless_version,c.assets,c.plugins,c.gameplay_mods,c.diag
            ));
        }
        _=>{}
    }
}
fn handshake_responses(handshake:&mut erdtree_tower::party_handshake::Handshake,failure:&mut Option<String>,peer:u64,message:erdtree_tower::party_handshake::Message)->Vec<(u64,erdtree_tower::party_handshake::Message)> {
    log_peer_diag(peer,&message);
    if let Some(error)=failure {return handshake.rejections(peer,&message,error);}
    match handshake.receive_lobby(peer,message.clone()) {
        Ok(responses)=>responses,
        Err(error)=>{
            let reason=format!("队友 {peer}：{error}");let responses=handshake.rejections(peer,&message,&reason);
            *failure=Some(reason);responses
        }
    }
}
pub fn active_handshake_responses(handshake:&mut erdtree_tower::party_handshake::Handshake,lobby:bool,host:bool,peer:u64,message:erdtree_tower::party_handshake::Message)->Result<Vec<(u64,erdtree_tower::party_handshake::Message)>,String> {
    log_peer_diag(peer,&message);
    let result=if lobby{handshake.receive_lobby(peer,message.clone())}else{handshake.receive(peer,message.clone())};
    match result {
        Err(error) if host&&!(lobby&&error.contains(erdtree_tower::party_handshake::RECONNECTED))=>{
            super::log_repeating(format!("PARTY_HANDSHAKE_REJECT peer={peer}: {error}"));
            Ok(handshake.rejections(peer,&message,&error))
        },
        result=>result,
    }
}
impl Pending {
    /// 握手中队友插件与本机不同的提示
    pub fn plugin_notices(&self)->Vec<String> {self.handshake.plugin_notices().to_vec()}
    pub fn restored(roster:Roster,transport:Transport,handshake:erdtree_tower::party_handshake::Handshake,packets:Vec<(u64,erdtree_tower::party_handshake::Payload)>)->Self {
        Self{roster,transport,handshake,packets,hello:std::time::Instant::now(),started:std::time::Instant::now(),failure:None}
    }
    pub fn waiting_reason(&self)->String {super::seamless::display_player_names(&self.failure.clone().unwrap_or_else(||self.handshake.waiting_reason()))}
    pub fn failure(&self)->Option<&str> {self.failure.as_deref()}
    pub fn new(roster:Roster,nonce:u64,seed:u64,dlc:bool,profile:erdtree_tower::party_compat::Compatibility)->Result<Self,String> {
        let handshake=erdtree_tower::party_handshake::Handshake::new(roster.clone(),nonce,seed)?.with_dlc(dlc).with_compatibility(profile)?;
        Ok(Self{transport:Transport::load(roster.clone())?,roster,handshake,hello:std::time::Instant::now()-std::time::Duration::from_secs(1),started:std::time::Instant::now(),packets:vec![],failure:None})
    }
    pub fn poll(&mut self,fresh_lobby:bool,resume_lobby_seed:Option<u64>)->Result<Option<(u64,u64)>,String> {
        use erdtree_tower::party_handshake::Payload;
        if self.failure.is_none()&&self.hello.elapsed()>=std::time::Duration::from_secs(1) {
            self.hello=std::time::Instant::now();
            if let Some((peer,message))=self.handshake.hello(){
                if let Err(error)=self.transport.send(peer,&Payload::Handshake(message).encode()?) {
                    self.transport.reopen_peer(peer);
                    super::log_repeating(format!("PARTY_HANDSHAKE transient send failure to peer={peer}, reopened channel: {error}"));
                }
            }
        }
        for (peer,bytes) in self.transport.receive()? {
            if bytes.starts_with(b"TSH1") {continue;}
            let packet=match Payload::decode(&bytes) {
                Ok(packet)=>packet,
                Err(error)=>{self.failure.get_or_insert_with(||format!("队友 {peer}：{error}"));continue;}
            };
            match packet {
                  Payload::Reconnect{session,message:erdtree_tower::party_reconnect::Message::Request{nonce,profile,..}}
                      if (fresh_lobby || resume_lobby_seed.is_some()) && self.failure.is_none() && self.roster.local==self.roster.host && nonce!=0 => {
                      let local=super::party_compat::profile().ok_or("等待本机兼容检查")?.as_ref().map_err(Clone::clone)?;
                      let message=match local.check(&profile) {
                          Ok(()) if resume_lobby_seed.is_some()=>erdtree_tower::party_reconnect::Message::ResumeLobby{nonce},
                          Ok(())=>erdtree_tower::party_reconnect::Message::FreshLobby{nonce},
                          Err(reason)=>erdtree_tower::party_reconnect::Message::Reject{nonce,reason},
                      };
                      let _=self.transport.send(peer,&Payload::Reconnect{session,message}.encode()?);
                  },
                Payload::Handshake(message)=>{
                    let responses=handshake_responses(&mut self.handshake,&mut self.failure,peer,message);
                    for (target,response) in responses {
                        let _=self.transport.send(target,&Payload::Handshake(response).encode()?);
                    }
                },
                packet=>{
                    if self.failure.is_some()||self.handshake.ready().is_none() {continue;}
                    if let Payload::Order{order:erdtree_tower::party_game::Order::FoolPoses(_),..}=&packet {
                        if let Some(slot)=self.packets.iter_mut().find(|(_,p)|matches!(p,Payload::Order{order:erdtree_tower::party_game::Order::FoolPoses(_),..})) {
                            *slot=(peer,packet);
                            continue;
                        }
                    }
                    if self.packets.len()>=64 {return Err("队伍握手缓存已满".into());}
                    self.packets.push((peer,packet));
                },
            }
        }
        if self.failure.is_some(){return Ok(None);}
        let ready=self.handshake.ready();
        if ready.is_none()&&handshake_expired(self.started.elapsed()) {
            let peers=self.handshake.waiting_peers();
            self.transport.reopen_channels(&peers);
            self.hello=std::time::Instant::now()-std::time::Duration::from_secs(1);
            super::log(format!("PARTY_HANDSHAKE_RETRY peers={peers:?}; reopened tower message channels, retaining nonce"));
            self.started=std::time::Instant::now();
        }
        Ok(ready)
    }
    pub fn finish(self)->(Transport,erdtree_tower::party_handshake::Handshake,Vec<(u64,erdtree_tower::party_handshake::Payload)>) {(self.transport,self.handshake,self.packets)}
}
impl Transport {
    pub fn load(roster:Roster)->Result<Self,String> {
        if !super::seamless::active() {return Err("无缝入口未加载".into());}
        let (module,entry,module_name)=messages_module(|name,symbol| {
            let wide:Vec<_>=name.encode_utf16().chain(std::iter::once(0)).collect();
            let module=unsafe {GetModuleHandleW(wide.as_ptr())};
            if module.is_null(){return None;}
            Some((module,unsafe {GetProcAddress(module,symbol.as_ptr())}))
        })?;
        let address=|name:&CStr|->Result<*mut c_void,String>{
            let p=unsafe {GetProcAddress(module,name.as_ptr())};
            if p.is_null(){Err(format!("Steam API 缺少 {}",name.to_string_lossy()))}else{Ok(p)}
        };
        unsafe {
            for symbol in [c"SteamAPI_SteamNetworkingIdentity_SetSteamID64",c"SteamAPI_SteamNetworkingIdentity_GetSteamID64",
                c"SteamAPI_ISteamNetworkingMessages_SendMessageToUser",c"SteamAPI_ISteamNetworkingMessages_ReceiveMessagesOnChannel",
                c"SteamAPI_SteamNetworkingMessage_t_Release",c"SteamAPI_ISteamNetworkingMessages_CloseChannelWithUser",
                c"SteamAPI_ISteamNetworkingMessages_AcceptSessionWithUser"] {address(symbol)?;}
            super::log(format!("Steam messages module: {module_name}; obtaining original v002 interface"));
            let interface:Interface=std::mem::transmute(entry);
            let interface=NonNull::new(interface()).ok_or("原始 Steam 消息接口未就绪，请确认 Steam 已登录并运行")?;
            super::log("Steam messages original interface ready");
            Ok(Self{
                interface,
                set:std::mem::transmute(address(c"SteamAPI_SteamNetworkingIdentity_SetSteamID64")?),
                get:std::mem::transmute(address(c"SteamAPI_SteamNetworkingIdentity_GetSteamID64")?),
                send:std::mem::transmute(address(c"SteamAPI_ISteamNetworkingMessages_SendMessageToUser")?),
                receive:std::mem::transmute(address(c"SteamAPI_ISteamNetworkingMessages_ReceiveMessagesOnChannel")?),
                release:std::mem::transmute(address(c"SteamAPI_SteamNetworkingMessage_t_Release")?),
                close:std::mem::transmute(address(c"SteamAPI_ISteamNetworkingMessages_CloseChannelWithUser")?),roster,
                accept:std::mem::transmute(address(c"SteamAPI_ISteamNetworkingMessages_AcceptSessionWithUser")?),
                connection_info:address(c"SteamAPI_ISteamNetworkingMessages_GetSessionConnectionInfo").ok().map(|p|std::mem::transmute::<*mut c_void,ConnectionInfo>(p)),
                accepted:std::cell::Cell::new(None),
                net_logged:std::cell::Cell::new(None),
            })
        }
    }
    /// 队员退出后换成缩小后的名单（之后不再给他发消息，也不收他的）
    pub fn set_roster(&mut self,roster:Roster) {self.roster=roster;}
    pub fn reopen_peer(&self,peer:u64) {self.reopen_channels(&[peer]);}
    fn reopen_channels(&self,peers:&[u64]) {
        for &peer in peers {
            if !allowed(&self.roster,peer,1){continue;}
            let mut identity=Identity{bytes:[0;136]};
            unsafe {(self.set)(&mut identity,peer);(self.close)(self.interface.as_ptr(),&identity,CHANNEL);(self.accept)(self.interface.as_ptr(),&identity);}
        }
    }
    pub fn send(&self,peer:u64,data:&[u8])->Result<(),String> {
        if !allowed(&self.roster,peer,data.len()){return Err("无效队伍消息目标或长度".into());}
        let mut identity=Identity{bytes:[0;136]};
        let result=unsafe {
            (self.set)(&mut identity,peer);
            (self.send)(self.interface.as_ptr(),&identity,data.as_ptr(),data.len() as u32,SEND_FLAGS,CHANNEL)
        };
        if result==1 {return Ok(());}
        super::log_repeating(format!("PARTY_NET send failed result={result} {}",self.diagnose(peer)));
        Err(format!("Steam 消息发送失败：{result}"))
    }
    /// 读 Steam 到该队员的连接状态：状态、断开原因与调试文本、延迟和连接质量。只用于写日志排查掉线。
    pub fn diagnose(&self,peer:u64)->String {
        let Some(query)=self.connection_info else{return format!("peer={peer} connection_info=unsupported");};
        if peer==self.roster.local {return format!("peer={peer} local");}
        let mut identity=Identity{bytes:[0;136]};
        let mut info:ConnInfo=unsafe {std::mem::zeroed()};
        let mut status=RealtimeStatus{ping:-1,..Default::default()};
        let state=unsafe {
            (self.set)(&mut identity,peer);
            query(self.interface.as_ptr(),&identity,(&mut info as *mut ConnInfo).cast(),&mut status)
        };
        let text=|bytes:&[u8]|{let end=bytes.iter().position(|&b|b==0).unwrap_or(bytes.len());String::from_utf8_lossy(&bytes[..end]).into_owned()};
        format!("peer={peer} state={state} info_state={} end_reason={} end_debug=\"{}\" relay={} ping={} quality={:.2}/{:.2} pending={}/{} unacked={} send_bytes_per_sec={} queue_us={}",
            info.state,info.end_reason,text(&info.end_debug),info.pop_relay!=0,status.ping,status.quality[0],status.quality[1],
            status.pending_unreliable,status.pending_reliable,status.unacked_reliable,status.send_rate_bps,status.queue_time)
    }
    fn periodic_log(&self) {
        if self.net_logged.get().is_some_and(|at|at.elapsed()<NET_LOG_INTERVAL){return;}
        self.net_logged.set(Some(std::time::Instant::now()));
        for &peer in &self.roster.members {if peer!=self.roster.local {super::log(format!("PARTY_NET {}",self.diagnose(peer)));}}
    }
    pub fn latency_supported(&self)->bool {self.connection_info.is_some()}
    pub fn ping(&self,peer:u64)->Option<u32> {
        if !allowed(&self.roster,peer,1){return None;}
        let query=self.connection_info?;
        let mut identity=Identity{bytes:[0;136]};
        let mut status=RealtimeStatus{ping:-1,..Default::default()};
        let state=unsafe {
            (self.set)(&mut identity,peer);
            query(self.interface.as_ptr(),&identity,std::ptr::null_mut(),&mut status)
        };
        (state==3&&status.state==3&&status.ping>=0&&status.ping<=erdtree_tower::party_latency::MAX_MS as i32).then_some(status.ping as u32)
    }
    pub fn receive(&self)->Result<Vec<(u64,Vec<u8>)>,String> {
        self.receive_limit(MAX_RECEIVE_BATCHES*RECEIVE_BATCH)
    }
    pub fn receive_limit(&self,limit:usize)->Result<Vec<(u64,Vec<u8>)>,String> {
        self.periodic_log();
        let start=std::time::Instant::now();
        if accept_due(self.accepted.get(),start) {
            self.accepted.set(Some(start));
            for &peer in &self.roster.members {
                if peer==self.roster.local {continue;}
                let mut identity=Identity{bytes:[0;136]};
                unsafe {(self.set)(&mut identity,peer);(self.accept)(self.interface.as_ptr(),&identity);}
            }
        }
        let mut packets=Vec::new();
        let mut left=limit;
        for _ in 0..MAX_RECEIVE_BATCHES {
            let capacity=left.min(RECEIVE_BATCH);
            if capacity==0 {break;}
            let mut messages=[std::ptr::null_mut();RECEIVE_BATCH];
            let count=unsafe {(self.receive)(self.interface.as_ptr(),CHANNEL,messages.as_mut_ptr(),capacity as i32)};
            if !(0..=capacity as i32).contains(&count){return Err("Steam 接收数量无效".into());}
            left-=count as usize;
            for &message in &messages[..count as usize] {
                if message.is_null(){continue;}
                let owned=OwnedMessage{message,release:self.release};
                let msg=unsafe {&*owned.message};
                let peer=unsafe {(self.get)(&msg.peer)};
                if msg.size>0&&!msg.data.is_null()&&allowed(&self.roster,peer,msg.size as usize) {
                    packets.push((peer,unsafe {std::slice::from_raw_parts(msg.data,msg.size as usize)}.to_vec()));
                }
            }
            if (count as usize)<capacity||start.elapsed()>=std::time::Duration::from_millis(1) {break;}
        }
        Ok(packets)
    }
}
fn accept_due(last:Option<std::time::Instant>,now:std::time::Instant)->bool {
    last.is_none_or(|t|now.saturating_duration_since(t)>=std::time::Duration::from_millis(250))
}
fn handshake_expired(elapsed:std::time::Duration)->bool {elapsed>=std::time::Duration::from_secs(60)}
fn allowed(roster:&Roster,peer:u64,size:usize)->bool {
    peer!=roster.local&&roster.members.contains(&peer)&&size>0&&size<=MAX_PACKET
}
struct OwnedMessage {message:*mut Message,release:Release}
impl Drop for OwnedMessage {fn drop(&mut self){unsafe {(self.release)(self.message)}}}
impl Drop for Transport {
    fn drop(&mut self) {
        for &peer in &self.roster.members {
            if peer==self.roster.local {continue;}
            let mut identity=Identity{bytes:[0;136]};
            unsafe {(self.set)(&mut identity,peer);(self.close)(self.interface.as_ptr(),&identity,CHANNEL);}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn committed_host_restart_is_recoverable_only_in_idle_lobby() {
        use erdtree_tower::party_handshake::{Handshake,Message as H};
        let roster=|local|Roster{local,host:1,members:vec![1,2]};
        let mut host=Handshake::new(roster(1),101,42).unwrap();
        let mut guest=Handshake::new(roster(2),102,42).unwrap();
        let offer=host.receive_lobby(2,guest.hello().unwrap().1).unwrap().remove(0).1;
        let ack=guest.receive_lobby(1,offer).unwrap().remove(0).1;
        host.receive_lobby(2,ack).unwrap();
        let returning=Handshake::new(roster(2),202,42).unwrap();
        assert!(active_handshake_responses(&mut host,true,true,2,returning.hello().unwrap().1).unwrap_err().contains("重新连上"));
        let responses=active_handshake_responses(&mut host,false,true,2,returning.hello().unwrap().1).unwrap();
        assert!(matches!(responses[0].1,H::Reject{nonce:202,..}));
        assert_eq!(host.ready(),Some((101,42)));
        let mut rebuilt=Handshake::new(roster(1),301,42).unwrap();
        let mut guest=returning;
        let offer=rebuilt.receive_lobby(2,guest.hello().unwrap().1).unwrap().remove(0).1;
        let ack=guest.receive_lobby(1,offer).unwrap().remove(0).1;
        for (_,commit) in rebuilt.receive_lobby(2,ack).unwrap(){guest.receive_lobby(1,commit).unwrap();}
        assert_eq!(guest.ready(),rebuilt.ready());
        assert_eq!(guest.ready(),Some((301,42)));
    }
    #[test]
    fn failed_preflight_answers_late_peers_without_offering_a_session() {
        use erdtree_tower::{party_handshake::{Handshake,Message as HandshakeMessage},party_compat::Compatibility};
        let profile=Compatibility{tower_build:"0123456789abcdef".into(),seamless_version:"2.0.3".into(),seamless_hash:"123456789abcdef0".into(),assets:"23456789abcdef01".into(),rules:[0,0,1,1,100,20,30,100,20,80],plugins:vec![],gameplay_mods:vec![],diag:String::new()};
        let make=|id,profile|Handshake::new(Roster{local:id,host:1,members:vec![1,2,3]},100+id,42).unwrap().with_compatibility(profile).unwrap();
        let mut host=make(1,profile.clone());let mut late=make(3,profile.clone());let mut bad=profile;bad.tower_build="1123456789abcdef".into();
        let bad=make(2,bad);let mut failure=None;
        let first=handshake_responses(&mut host,&mut failure,2,bad.hello().unwrap().1);assert_eq!(first.len(),1);
        assert!(failure.as_ref().unwrap().contains("队友 2"));
        let responses=handshake_responses(&mut host,&mut failure,3,late.hello().unwrap().1);assert_eq!(responses.len(),1);
        assert!(matches!(&responses[0].1,HandshakeMessage::Reject{nonce:103,..}));
        assert!(late.receive_lobby(1,responses[0].1.clone()).unwrap_err().contains("队友 2"));
        assert!(host.ready().is_none());assert!(late.ready().is_none());
    }
    #[test]
    fn connection_info_matches_steamworks_abi() {
        assert_eq!(std::mem::size_of::<ConnInfo>(),696);
        assert_eq!(std::mem::offset_of!(ConnInfo,user_data),136);
        assert_eq!(std::mem::offset_of!(ConnInfo,pop_remote),168);
        assert_eq!(std::mem::offset_of!(ConnInfo,state),176);
        assert_eq!(std::mem::offset_of!(ConnInfo,end_reason),180);
        assert_eq!(std::mem::offset_of!(ConnInfo,end_debug),184);
        assert_eq!(std::mem::offset_of!(ConnInfo,flags),440);
    }
    #[test]
    fn realtime_status_matches_steamworks_abi() {
        assert_eq!(std::mem::size_of::<RealtimeStatus>(),120);
        assert_eq!(std::mem::align_of::<RealtimeStatus>(),8);
        assert_eq!(std::mem::offset_of!(RealtimeStatus,ping),4);
        assert_eq!(std::mem::offset_of!(RealtimeStatus,send_rate_bps),32);
        assert_eq!(std::mem::offset_of!(RealtimeStatus,pending_unreliable),36);
        assert_eq!(std::mem::offset_of!(RealtimeStatus,pending_reliable),40);
        assert_eq!(std::mem::offset_of!(RealtimeStatus,unacked_reliable),44);
        assert_eq!(std::mem::offset_of!(RealtimeStatus,queue_time),48);
        assert_eq!(std::mem::offset_of!(RealtimeStatus,reserved),56);
    }
    #[test]
    fn messages_module_uses_loaded_original_without_calling_wrapper_alias() {
        let pointer=NonNull::<u8>::dangling().as_ptr().cast::<c_void>();
        for available in ["steam_api64_o.dll","steam_api64.dll"] {
            let (module,entry,name)=messages_module(|name,symbol| {
                assert_eq!(symbol,MESSAGES_ENTRY);
                (name==available).then_some((pointer,pointer))
            }).unwrap();
            assert_eq!(module,pointer);assert_eq!(entry,pointer);assert_eq!(name,available);
        }
        let (_,_,preferred)=messages_module(|_,_|Some((pointer,pointer))).unwrap();
        assert_eq!(preferred,"steam_api64_o.dll");
        assert!(messages_module(|_,_|None).is_err());
        assert!(messages_module(|_,_|Some((pointer,std::ptr::null_mut()))).is_err());
    }
    #[test]
    fn handshake_wait_diagnostics_are_rate_limited() {
        assert!(!handshake_expired(std::time::Duration::from_secs(59)));
        assert!(handshake_expired(std::time::Duration::from_secs(60)));
    }
    #[test]
    fn only_current_remote_members_and_bounded_payloads_are_accepted() {
        let roster=Roster{local:1,host:1,members:vec![1,2]};
        assert!(allowed(&roster,2,MAX_PACKET));
        for (peer,size) in [(1,1),(3,1),(0,1),(2,0),(2,MAX_PACKET+1)] {assert!(!allowed(&roster,peer,size));}
        assert_eq!(std::mem::size_of::<Identity>(),136);
        assert_eq!(std::mem::offset_of!(Message,peer),16);
    }
    #[test]
    fn rejected_payloads_still_release_the_steam_message() {
        use std::sync::atomic::{AtomicUsize,Ordering};
        static RELEASES:AtomicUsize=AtomicUsize::new(0);
        unsafe extern "C" fn release(_: *mut Message){RELEASES.fetch_add(1,Ordering::SeqCst);}
        let mut message=Message{data:std::ptr::null(),size:-1,connection:0,peer:Identity{bytes:[0;136]}};
        {let _owned=OwnedMessage{message:&mut message,release};}
        assert_eq!(RELEASES.load(Ordering::SeqCst),1);
    }
}

#[test]
fn accept_is_immediate_then_throttled(){
    let now=std::time::Instant::now();
    assert!(accept_due(None,now));
    assert!(!accept_due(Some(now),now+std::time::Duration::from_millis(249)));
    assert!(accept_due(Some(now),now+std::time::Duration::from_millis(250)));
}
