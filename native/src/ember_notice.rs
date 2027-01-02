use erdtree_tower::embers::Ember;
static PREVIEW:std::sync::Mutex<Option<Ember>>=std::sync::Mutex::new(None);
pub fn preview(ember:Ember) {if let Ok(mut request)=PREVIEW.lock(){*request=Some(ember);}}

use std::time::{Duration,Instant};

#[derive(Default)]
pub struct Notice {
    pending:Option<((u64,u8),Ember)>,
    last_error:Option<String>,
    party_node:Option<usize>,
    last_claim:Option<(u64,u8,usize)>,
    stable:Option<(Instant,Instant)>,
    trace:Option<(usize,Instant,u64)>,
}

impl Notice {
    pub fn queue(&mut self,seed:u64,act:u8,ember:Ember) {
        self.pending=Some(((seed,act),ember));
        self.party_node=None;
        self.stable=None;
        self.last_error=None;
    }
    pub fn queue_party(&mut self,seed:u64,act:u8,node:usize,ember:Ember) {
        if self.last_claim==Some((seed,act,node)){return;}
        self.queue(seed,act,ember);
        self.last_claim=Some((seed,act,node));
        self.party_node=Some(node);
        super::log(format!("CHEST_EMBER pending act={act} node={node} ember={ember:?}"));
    }
    pub fn tick(&mut self,scope:Option<(u64,u8)>,ready:bool,room:Option<&super::rooms::Room>,party_ready:bool) {
        let now=Instant::now();
        if scope.is_none(){self.last_claim=None;}
        if let Some((node,at,sec))=self.trace && now.duration_since(at)>=Duration::from_secs(sec) {
            super::log(format!("CHEST_EMBER post node={node} ms={} ready={ready} party_ready={party_ready} room={:?}",now.duration_since(at).as_millis(),room.map(|r|(r.block,r.node,r.view.loading,r.dialog_active()))));
            self.trace=if sec<5{Some((node,at,sec+2))}else{None};
        }
        if ready&&self.pending.is_none()&&let Some((seed,act))=scope&&let Some(ember)=PREVIEW.lock().ok().and_then(|mut r|r.take()) {self.queue(seed,act,ember);}
        if self.pending.is_none(){return;}
        let party=self.party_node.is_some();
        let chest=room.filter(|r|r.kind==erdtree_tower::NodeKind::Chest);
        let stable=ready&&(!party||party_ready&&chest.is_some_and(|r|r.pickup_ready())&&menu_ready());
        self.advance(scope,chest.map(|r|r.node),stable,now,|ember|popup(ember,party));
    }
    fn advance(&mut self,scope:Option<(u64,u8)>,node:Option<usize>,ready:bool,now:Instant,show:impl FnOnce(Ember)->Result<bool,String>){
        let Some((owner,ember))=self.pending else{return;};
        if scope!=Some(owner)||self.party_node.is_some()&&node!=self.party_node{
            if let Some(id)=self.party_node.take(){super::log(format!("CHEST_EMBER expired node={id} room={node:?}"));}
            self.pending=None;self.stable=None;return;
        }
        if !ready{self.stable=None;return;}
        if self.party_node.is_some(){
            // A loading stall must not count as consecutive ready frames.
            let (start,last)=self.stable.get_or_insert((now,now));
            if now.duration_since(*last)>Duration::from_millis(250){*start=now;}
            *last=now;
            if now.duration_since(*start)<Duration::from_secs(1){return;}
        }
        let error=match show(ember){
            Ok(true)=>{
                self.pending=None;
                if let Some(id)=self.party_node.take(){self.trace=Some((id,now,1));}
                None
            },
            Ok(false)=>Some("物品显示队列忙".to_owned()),
            Err(e)=>Some(e)
        };
        if error!=self.last_error {if let Some(e)=&error {super::log(format!("CHEST_EMBER native pickup waiting: {e}"));}self.last_error=error;}
    }
}

fn menu_ready()->bool{
    use eldenring::cs::{CSMenuManImp,GameMan};
    use fromsoftware_shared::FromStatic;
    unsafe{GameMan::instance()}.is_ok_and(|g|!g.warp_requested&&g.save_slot>=0)
        &&unsafe{CSMenuManImp::instance()}.is_ok_and(|menu|menu.ui_states.iter().all(|s|!s.visible()||s.created()))
        &&!super::native_talk::owned_menu_open()
}

pub const GOODS_BASE:u32=9900000;
/// 商店卖的余烬收据物品编号（显示物品编号 & 0x7FFFFF），文本复制自显示物品
const RECEIPT_BASE:u32=GOODS_BASE&0x7fffff;

pub(super) fn indexed_ember(index:u32)->Option<Ember> {
    // Index 36 belongs to a retired ember. Do not use the position in ALL as its saved ID.
    static BY_INDEX:std::sync::LazyLock<Vec<Option<Ember>>>=std::sync::LazyLock::new(||{
        let mut map=Vec::new();
        for ember in Ember::ALL {
            let i=ember.index();
            if i>=map.len(){map.resize(i+1,None);}
            map[i]=Some(ember);
        }
        map
    });
    BY_INDEX.get(index as usize).copied().flatten()
}

pub(super) fn receipt_ember(id:u32)->Option<Ember> {
    indexed_ember(id.checked_sub(RECEIPT_BASE)?)
}
fn item_ember(id:u32)->Option<Ember>{
    if id>=GOODS_BASE {indexed_ember(id-GOODS_BASE)} else {receipt_ember(id)}
}

fn current_text(ember:Ember,original:&str,sample:&str)->Option<String> {
    use erdtree_tower::localization::{to_traditional,translate_en};
    if original.trim().is_empty()||sample.trim().is_empty()||sample=="[ERROR]" {return None;}
    let text=if let Some(prefix)=["余烬：","餘燼：","Embers: ","Ember: "].iter().position(|p|sample.starts_with(p)) {
        let name=ember.name();
        match prefix {0=>format!("余烬：{name}"),1=>format!("餘燼：{}",to_traditional(name)),_=>format!("Embers: {}",translate_en(name))}
    } else {
        let effect=ember.effect();
        let cjk=sample.chars().any(|c|('\u{3400}'..='\u{9fff}').contains(&c));
        if !cjk {translate_en(&effect).into_owned()}
        else if to_traditional(sample)==sample {to_traditional(&effect).into_owned()}
        else {effect}
    };
    (text!=original).then_some(text)
}

pub fn item_text_hook(query:i32,raw:*const u16,lookup:impl Fn(i32)->*const u16)->Option<*const u16> {
    let query=u32::try_from(query).ok()?;
    let ember=item_ember(query)?;
    if raw.is_null(){return None;}
    // Weapon 1511400 and the Frenzy receipt share an ID. Verify a second row in this same FMG.
    let sample=lookup((GOODS_BASE+if query==GOODS_BASE+1 {2} else {1}) as i32);
    if sample.is_null(){return None;}
    static CACHE:std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<(u32,usize,usize),Option<Box<[u16]>>>>>=std::sync::LazyLock::new(Default::default);
    let mut cache=CACHE.lock().ok()?;
    let entry=cache.entry((query,raw as usize,sample as usize)).or_insert_with(|| {
        let read=|ptr:*const u16|{
            let len=(0..8192).position(|i|unsafe {*ptr.add(i)==0})?;
            Some(String::from_utf16_lossy(unsafe {std::slice::from_raw_parts(ptr,len)}))
        };
        current_text(ember,&read(raw)?,&read(sample)?).map(|t|t.encode_utf16().chain([0]).collect())
    });
    entry.as_ref().map(|t|t.as_ptr())
}

#[cfg(test)]
mod item_text_tests {
    use super::*;
    fn item_text(query:u32,original:&str)->Option<String> {
        current_text(item_ember(query)?,original,original)
    }
    #[test]
    fn current_ember_text_respects_sparse_ids_and_real_goods_tables(){
        for e in Ember::ALL {
            for base in [GOODS_BASE,RECEIPT_BASE] {
                let id=base+e.index() as u32;
                assert_eq!(item_ember(id),Some(e));
                assert_eq!(item_text(id,"余烬：旧名字"),Some(format!("余烬：{}",e.name())));
                assert_eq!(current_text(e,"旧说明","每次命中积累\n40 点出血"),Some(e.effect()));
            }
        }
        for base in [GOODS_BASE,RECEIPT_BASE] {
            assert!(item_ember(base+Ember::Stride.index() as u32).is_none());
            assert!(item_ember(base+1_000).is_none());
        }
        let weapon="猩红腐败火焰骑士短剑".encode_utf16().chain([0]).collect::<Vec<_>>();
        let id=(RECEIPT_BASE+Ember::Frenzy.index() as u32) as i32;
        assert_eq!(id,1511400);
        assert!(item_text_hook(id,weapon.as_ptr(),|_|std::ptr::null()).is_none());
        assert!(item_text_hook(GOODS_BASE as i32,weapon.as_ptr(),|_|std::ptr::null()).is_none());
        assert!(item_text_hook(1,weapon.as_ptr(),|_|unreachable!()).is_none());
        assert!(item_text_hook(id,std::ptr::null(),|_|unreachable!()).is_none());
    }
    #[test]
    fn english_shop_names_are_not_replaced_with_effects(){
        let id=RECEIPT_BASE+Ember::Phalanx.index() as u32;
        let name=item_text(id,"Ember: Carian Phalanx").unwrap();
        assert_eq!(name,format!("Embers: {}",erdtree_tower::localization::translate_en(Ember::Phalanx.name())));
        assert_eq!(item_text(id,&name),None);
    }
    #[test]
    fn stale_ember_item_text_follows_current_values_in_each_language() {
        use erdtree_tower::localization::{to_traditional,translate_en};
        let id=GOODS_BASE+Ember::SpiritLink.index() as u32;
        let stale="召唤物在场时\n你受到伤害的 30%\n改由召唤物承受";
        assert_eq!(item_text(id,stale).as_deref(),Some(Ember::SpiritLink.effect().as_str()));
        assert_eq!(item_text(id,&to_traditional(stale)).unwrap(),to_traditional(&Ember::SpiritLink.effect()));
        assert_eq!(item_text(id,"While spirits are summoned\nThey take 30%\nof your incoming damage instead").unwrap(),translate_en(&Ember::SpiritLink.effect()));
        // 商店收据同样处理；已经是最新文字时不改；名字条目按名字重写
        assert!(item_text(RECEIPT_BASE+Ember::SpiritLink.index() as u32,stale).is_some());
        assert_eq!(item_text(id,&Ember::SpiritLink.effect()),None);
        assert_eq!(item_text(id,"余烬：旧名字").unwrap(),format!("余烬：{}",Ember::SpiritLink.name()));
        // 范围外、空文字不处理
        assert_eq!(item_text(GOODS_BASE-1,stale),None);
        assert_eq!(item_text(id,""),None);
    }
}
const ICON_BASE:u16=65000;

#[repr(C)]
struct Acquisition {item:u32,quantity:i32,gem:i32,storage:u8,new_item:u8,silent:u8,padding:u8}
impl Acquisition {
    fn ember(ember:Ember)->Self {Self {item:0x40000000|GOODS_BASE+ember.index() as u32,quantity:1,gem:-1,storage:0,new_item:1,silent:0,padding:0}}
}

fn matches_icon(ember:Ember,id:u16)->bool {
    if id==ICON_BASE+ember.icon_index() as u16 {return true;}
    // Older menu packs shared icons until each ember had a dedicated slot.
    let old=match ember {
        Ember::Convergence|Ember::Wellspring=>23,Ember::ShieldParry=>29,
        Ember::ShadowMoon=>24,Ember::ShadowKill=>0,Ember::ShadowDance|Ember::OathShock=>18,
        Ember::ShadowVoid=>49,Ember::ShadowMirror=>9,Ember::OathCharge=>25,
        Ember::OathReturn=>11,Ember::AshLegacy=>28,
        e if e.fool_only()=>9,
        e if (51..=59).contains(&e.index())=>return id==63000+e.index() as u16||matches!(id,65001|65025),
        _=>return false,
    };
    id==ICON_BASE+old
}

fn popup(ember:Ember,party:bool)->Result<bool,String> {
    use eldenring::cs::{MapItemMan,SoloParamRepository,EquipParamGoods,CSMenuManImp};
    use fromsoftware_shared::FromStatic;
    // The verified game's acquisition queue is separate from inventory insertion.
    let append=super::items::checked_function(0x5653f0,&[0x40,0x57,0x48,0x83,0xec,0x30,0x48,0xc7,0x44,0x24,0x20,0xfe,0xff,0xff,0xff])?;
    super::items::checked_function(0x564b4e,&[0x49,0x8d,0xbd,0xa0,0,0,0,0x4c,0x8b,0xf7])?;
    unsafe {CSMenuManImp::instance()}.map_err(|_|"原生菜单尚未就绪")?;
    let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"物品参数尚未就绪")?;
    let row=params.get::<EquipParamGoods>(GOODS_BASE+ember.index() as u32).ok_or("缺少余烬原生显示资源")?;
    if !matches_icon(ember,row.icon_id()) {return Err("余烬原生图标参数不匹配".into());}
    let manager=unsafe {MapItemMan::instance_mut()}.map_err(|_|"物品显示队列尚未就绪")? as *mut MapItemMan as *mut u8;
    let count=unsafe {manager.add(0x148).cast::<u64>().read()};
    if count>10 {return Err("物品显示队列布局不匹配".into());}
    if count==10||party&&count!=0 {return Ok(false);}
    let record=Acquisition::ember(ember);
    let append:unsafe extern "C" fn(*mut u8,*const Acquisition)=unsafe {std::mem::transmute(append)};
    unsafe {append(manager.add(0xa0),&record);}
    super::log(format!("CHEST_EMBER native acquisition queued: {ember:?} item={} inventory_grant=false party={party} queue_before={count}",record.item));
    Ok(true)
}

#[cfg(test)]
mod tests {
    #[test]
    fn popup_accepts_dedicated_icons_and_previous_pack_mappings(){
        for e in Ember::ALL {
            assert!(matches_icon(e,ICON_BASE+e.icon_index() as u16));
            assert!(!matches_icon(e,65070));
        }
        assert!(matches_icon(Ember::AshLegacy,65028));
        assert!(matches_icon(Ember::FoolLastCard,65009));
        assert!(matches_icon(Ember::PhysicalArrow,63051));
        assert!(!matches_icon(Ember::AshLegacy,65009));
    }
    #[test]
    fn coop_waits_for_a_continuous_quiet_window(){
        let mut n=Notice::default();
        n.queue_party(7,3,11,Ember::Phalanx);
        let start=Instant::now();
        let mut shown=0;
        for ms in (0..=3000).step_by(100){
            n.advance(Some((7,3)),Some(11),ms!=700,start+Duration::from_millis(ms),|e|{
                assert_eq!(e,Ember::Phalanx);assert!(ms>=1800);
                if ms==1800{return Ok(false);}
                shown+=1;Ok(true)
            });
            if ms==1000||ms==2300{n.queue_party(7,3,11,Ember::Phalanx);}
        }
        assert_eq!(shown,1);
        assert!(n.pending.is_none());
    }
    #[test]
    fn coop_discards_stale_room_and_restarts_after_loading(){
        let mut n=Notice::default();
        let now=Instant::now();
        n.queue_party(1,3,13,Ember::Battlemage);
        for ms in [0,100,2500]{
            n.advance(Some((1,3)),Some(13),true,now+Duration::from_millis(ms),|_|panic!("not stable"));
        }
        n.advance(Some((1,3)),Some(14),true,now+Duration::from_secs(3),|_|panic!("wrong room"));
        assert!(n.pending.is_none());
        n.queue_party(1,3,14,Ember::Battlemage);
        assert!(n.pending.is_some());
        n.advance(None,None,false,now+Duration::from_secs(4),|_|panic!("wrong run"));
        assert!(n.pending.is_none());
    }
    use super::*;
    #[test]
    fn records_match_verified_native_layout_and_use_distinct_display_goods() {
        assert_eq!(std::mem::size_of::<Acquisition>(),16);
        assert_eq!(std::mem::offset_of!(Acquisition,new_item),13);
        let mut ids=std::collections::HashSet::new();
        for ember in Ember::ALL {let r=Acquisition::ember(ember);assert!(ids.insert(r.item));assert_eq!(r.item>>28,4);assert_eq!(r.quantity,1);assert_eq!(r.gem,-1);assert_eq!((r.storage,r.new_item,r.silent),(0,1,0));}
    }
    #[test]
    fn waits_for_menu_and_delivers_once_without_granting_again() {
        let mut notice=Notice::default();notice.queue(7,1,Ember::Chain);
        let scope=Some((7,1));
        notice.advance(scope,None,false,Instant::now(),|_|panic!("loading must not open a popup"));
        notice.advance(scope,None,true,Instant::now(),|_|Ok(false));
        assert!(notice.pending.is_some());
        let mut calls=0;
        for _ in 0..3 {notice.advance(scope,None,true,Instant::now(),|ember|{assert_eq!(ember,Ember::Chain);calls+=1;Ok(true)});}
        assert_eq!(calls,1);
    }
    #[test]
    fn stale_reward_does_not_show_in_another_run() {
        for scope in [None,Some((8,1)),Some((7,2))] {
            let mut notice=Notice::default();notice.queue(7,1,Ember::Chain);
            notice.advance(scope,None,true,Instant::now(),|_|panic!("stale notice"));
            assert!(notice.pending.is_none());
        }
    }
}
