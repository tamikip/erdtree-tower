use eldenring::{cs::{BlockId, CSEventFlagMan, FieldInsHandle, TalkScript}, ez_state::EzStateValue};
use fromsoftware_shared::FromStatic;
use std::sync::atomic::{AtomicBool,Ordering};
pub static END_ALLOWED:AtomicBool=AtomicBool::new(false);
pub static END_REQUESTED:AtomicBool=AtomicBool::new(false);
pub static SAVE_ALLOWED:AtomicBool=AtomicBool::new(false);
static SHOP_MENU_OPEN:AtomicBool=AtomicBool::new(false);
static SELL_MENU_OPEN:AtomicBool=AtomicBool::new(false);
static OWNED_MENU_OPEN:AtomicBool=AtomicBool::new(false);
pub fn shop_menu_open()->bool {SHOP_MENU_OPEN.load(Ordering::Acquire)}
pub fn sell_menu_open()->bool {SELL_MENU_OPEN.load(Ordering::Acquire)}
pub fn owned_menu_open()->bool {OWNED_MENU_OPEN.load(Ordering::Acquire)}
fn sync_inventory_before_menu_close(shop:bool,sell:bool) {
    if let Ok(player)=unsafe {eldenring::cs::PlayerIns::local_player()} {
        super::card_affixes::observe(unsafe {player.player_game_data.as_ref()},shop,sell);
    }
}

pub struct NativeTalk {
    script: TalkScript,
    service: u32,
    state: u8,
    menu_kind: i32,
    pub choice: Option<i32>,
    flask_upgrade: Option<super::flasks::RestorationUpgrade>,
    camp: CampInteraction,
    revival_offers:Vec<(u32,u32)>,
    revival_selected:Option<(u32,u32)>,
    pub revival_request:Option<(u32,u32)>,
    event_menu: EventMenu,
    event_request: Option<EventRequest>,
    event_confirmation: Option<i32>,
    talismans: Vec<super::smith::TalismanOffer>,
    talisman: Option<super::smith::TalismanOffer>,
    spirit_session: Option<super::spirit_tune::Session>,
}
impl Drop for NativeTalk {
    fn drop(&mut self) {
        if self.service==2&&self.state==3 {
            sync_inventory_before_menu_close(true,false);
            SHOP_MENU_OPEN.store(false,Ordering::Release);
        }
        if matches!(self.state,7|8) {
            if self.service==2&&self.menu_kind==6 {
                sync_inventory_before_menu_close(false,true);
                SELL_MENU_OPEN.store(false,Ordering::Release);
            }
            OWNED_MENU_OPEN.store(false,Ordering::Release);
        }
        if matches!(self.state,22..=24){super::custom_event_ui::close();}
        if matches!(self.state,EMBER_REMOVE_STATE|EMBER_REMOVE_CONFIRM_STATE){clear_ember_remove_menu();}
        if matches!(self.state,FOOL_SLOTS_STATE|FOOL_PICK_STATE){clear_fool_loadout_menu();}
        if self.spirit_session.is_some() || super::fool_memory::active() {if let Err(error)=self.suspend(){super::log(format!("Menu cleanup: {error}"));}}
    }
}
#[derive(Clone,Copy,Default)]
pub struct EventMenu {pub dance:bool,pub custom_panel:bool,pub mausoleum_offer:bool,pub gamble:Option<u8>,pub trial:bool,pub chariot:bool,pub stormveil:bool,pub descent:bool,pub recovery:bool,pub scarabs:bool,pub locked:bool,pub altar:bool,pub used:bool,pub busy:bool,pub ready:bool,pub attempts:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum EventRequest {Dance(usize),CustomPanel,Gamble(usize),Trial(erdtree_tower::regional_events::Trial),Altar(usize),Scarabs,Recovery(usize),Descent,Stormveil(bool)}
/// 问号房赌运事件的对话文字（scene-builder RecoveryText.GambleEntries）：
/// 选项 = GAMBLE_OPTIONS + 事件×2 + 选项，确认说明 = GAMBLE_CONFIRM + 事件×2 + 选项（事件：0 骰子、1 盲盒、2 重铸）
pub const GAMBLE_OPTIONS:i32=9500130;
pub const GAMBLE_CONFIRM:i32=9500136;
/// 结果：骰子赢 / 输（+选项），盲盒，重铸 / 精炼
pub const GAMBLE_DICE_WIN:i32=9500142;
pub const GAMBLE_DICE_LOSE:i32=9500144;
pub const GAMBLE_MYSTERY:i32=9500146;
pub const GAMBLE_REFORGE:i32=9500147;
/// 未进行：卢恩不足、传说不能精炼、右手没有词条武器、没有其他词条组合、其他原因；已经用过
pub const GAMBLE_NO_RUNES:i32=9500149;
pub const GAMBLE_LEGENDARY:i32=9500150;
pub const GAMBLE_NO_AFFIX:i32=9500151;
pub const GAMBLE_NO_SIBLING:i32=9500152;
pub const GAMBLE_FAILED:i32=9500153;
pub const GAMBLE_USED:i32=9500154;
/// 重练炉（赌运事件 3）：只有一个选项，价格每次翻倍（实际价格显示在画面上方的房间提示里）
pub const FURNACE_OPTION:i32=9500170;
pub const FURNACE_CONFIRM:i32=9500171;
pub const FURNACE_RESULT:i32=9500172;
/// 战斗法师（营地铁匠）：菜单项、智力 / 信仰两个子选项、完成与无法附加的提示
pub const BATTLEMAGE_OPTION:i32=9500180;
pub const BATTLEMAGE_DONE:i32=9500183;
pub const BATTLEMAGE_REFUSED:i32=9500184;
/// 铁匠菜单里选了战斗法师的哪一种补正（0 智力、1 信仰），由运行时校验武器、记进存档
static BATTLEMAGE_REQUEST:std::sync::Mutex<Option<u8>>=std::sync::Mutex::new(None);
pub fn take_battlemage()->Option<u8> {BATTLEMAGE_REQUEST.lock().ok()?.take()}
/// 梅琳娜「移除余烬」菜单：同步当前持有的余烬列表，并把玩家确认移除的余烬交回运行时处理
const EMBER_REMOVE_CHOICE:i32=14;
const EMBER_REMOVE_STATE:u8=31;
const EMBER_REMOVE_CONFIRM_STATE:u8=32;
const EMBER_REMOVE_PREV:i32=901;
const EMBER_REMOVE_NEXT:i32=902;
const EMBER_REMOVE_PER_PAGE:usize=6;
#[derive(Default)]
struct EmberRemoveMenu {
    choices:Vec<erdtree_tower::embers::Ember>,
    page:usize,
    selected:Option<erdtree_tower::embers::Ember>,
}
impl EmberRemoveMenu {
    fn open(&mut self,embers:Vec<erdtree_tower::embers::Ember>)->bool {
        self.choices=embers;
        self.page=0;
        self.selected=None;
        !self.choices.is_empty()
    }
    fn page_rows(&self)->Vec<(i32,i32)> {
        let start=self.page.saturating_mul(EMBER_REMOVE_PER_PAGE);
        let mut rows:Vec<(i32,i32)>=self.choices.iter().skip(start).take(EMBER_REMOVE_PER_PAGE).enumerate()
            .map(|(i,&e)|(i as i32+1,super::custom_event_ui::ember_name(e))).collect();
        if self.page>0 {rows.push((EMBER_REMOVE_PREV,super::custom_event_ui::PAGE_PREV));}
        if start+EMBER_REMOVE_PER_PAGE<self.choices.len() {rows.push((EMBER_REMOVE_NEXT,super::custom_event_ui::PAGE_NEXT));}
        rows.push((999,9500003));
        rows
    }
    fn pick(&mut self,choice:i32)->Option<erdtree_tower::embers::Ember> {
        let idx=usize::try_from(choice-1).ok()?;
        let ember=*self.choices.get(self.page.saturating_mul(EMBER_REMOVE_PER_PAGE)+idx)?;
        self.selected=Some(ember);
        Some(ember)
    }
}
static HELD_EMBERS:std::sync::LazyLock<std::sync::Mutex<Vec<erdtree_tower::embers::Ember>>>=std::sync::LazyLock::new(||std::sync::Mutex::new(Vec::new()));
static REMOVE_EMBER_REQUEST:std::sync::Mutex<Option<erdtree_tower::embers::Ember>>=std::sync::Mutex::new(None);
static EMBER_MENU:std::sync::LazyLock<std::sync::Mutex<EmberRemoveMenu>>=std::sync::LazyLock::new(||std::sync::Mutex::new(EmberRemoveMenu::default()));
pub fn sync_held_embers(embers:&[erdtree_tower::embers::Ember]) {
    if let Ok(mut slot)=HELD_EMBERS.lock() {
        if slot.as_slice()!=embers {
            slot.clear();
            slot.extend_from_slice(embers);
        }
    }
}
pub fn take_remove_ember()->Option<erdtree_tower::embers::Ember> {
    REMOVE_EMBER_REQUEST.lock().ok()?.take()
}
fn has_held_embers()->bool {
    HELD_EMBERS.lock().map(|g|!g.is_empty()).unwrap_or(false)
}
fn clear_ember_remove_menu() {
    if let Ok(mut menu)=EMBER_MENU.lock() {
        *menu=EmberRemoveMenu::default();
    }
}
/// 愚者专属梅琳娜「记忆变身形态」菜单：选 4 个上场变身形态，其余作为备选分页浏览与随时替换/互换
const FOOL_LOADOUT_CHOICE:i32=13;
const FOOL_SLOTS_STATE:u8=33;
const FOOL_PICK_STATE:u8=34;
const FOOL_PICK_PREV:i32=911;
const FOOL_PICK_NEXT:i32=912;
const FOOL_PICK_BACK:i32=913;
const FOOL_PICK_PER_PAGE:usize=6;
#[derive(Default)]
struct FoolLoadoutMenu {
    slot:usize,
    page:usize,
    forms:Vec<usize>,
}
impl FoolLoadoutMenu {
    fn open_slots(&mut self) {
        self.slot=0;
        self.page=0;
        self.forms=super::possess::unlocked_form_indices();
    }
    fn open_pick(&mut self,slot:usize) {
        self.slot=slot.min(super::possess::LOADOUT_SLOTS-1);
        self.page=0;
        self.forms=super::possess::unlocked_form_indices();
    }
    fn slot_rows(&self)->Vec<(i32,i32)> {
        let mut rows:Vec<(i32,i32)>=(0..super::possess::LOADOUT_SLOTS)
            .map(|s|(s as i32+1,super::custom_event_ui::fool_loadout_slot_label(s)))
            .collect();
        rows.push((999,9500003));
        rows
    }
    fn pick_rows(&self)->Vec<(i32,i32)> {
        let start=self.page.saturating_mul(FOOL_PICK_PER_PAGE);
        let mut rows:Vec<(i32,i32)>=self.forms.iter().skip(start).take(FOOL_PICK_PER_PAGE).enumerate()
            .map(|(i,&form_idx)|(i as i32+1,super::custom_event_ui::fool_loadout_form_label(form_idx)))
            .collect();
        if self.page>0 {rows.push((FOOL_PICK_PREV,super::custom_event_ui::PAGE_PREV));}
        if start+FOOL_PICK_PER_PAGE<self.forms.len() {rows.push((FOOL_PICK_NEXT,super::custom_event_ui::PAGE_NEXT));}
        rows.push((FOOL_PICK_BACK,super::custom_event_ui::FOOL_LOADOUT_BACK));
        rows
    }
    fn pick(&self,choice:i32)->Option<usize> {
        let idx=usize::try_from(choice-1).ok()?;
        self.forms.get(self.page.saturating_mul(FOOL_PICK_PER_PAGE)+idx).copied()
    }
}
static FOOL_LOADOUT_MENU:std::sync::LazyLock<std::sync::Mutex<FoolLoadoutMenu>>=std::sync::LazyLock::new(||std::sync::Mutex::new(FoolLoadoutMenu::default()));
static FOOL_LOADOUT_SAVE_REQUEST:std::sync::Mutex<Option<[usize;super::possess::LOADOUT_SLOTS]>>=std::sync::Mutex::new(None);
pub fn take_fool_loadout_save()->Option<[usize;super::possess::LOADOUT_SLOTS]> {
    FOOL_LOADOUT_SAVE_REQUEST.lock().ok()?.take()
}
const POSSESS_UPGRADE_CHOICE:i32=5;
const POSSESS_UPGRADE_CONFIRM_STATE:u8=37;
static POSSESS_UPGRADE_SAVE_REQUEST:std::sync::Mutex<Option<u8>>=std::sync::Mutex::new(None);
pub fn take_possess_upgrade_save()->Option<u8> {
    POSSESS_UPGRADE_SAVE_REQUEST.lock().ok()?.take()
}
const ENDING_SHRINE_CHOICE:i32=6;
const ENDING_SHRINE_STATE:u8=38;
const ENDING_SHRINE_CONFIRM_STATE:u8=39;
#[derive(Clone,Default)]
struct EndingShrineSnapshot {
    act:u8,
    endless:bool,
    in_finale:bool,
    runes:u32,
    relics:Vec<erdtree_tower::ending::EndingRelic>,
    pending:Option<(erdtree_tower::ending::EndingRelic,u32)>,
}
static ENDING_SHRINE_SNAP:std::sync::LazyLock<std::sync::Mutex<EndingShrineSnapshot>>=std::sync::LazyLock::new(||std::sync::Mutex::new(EndingShrineSnapshot::default()));
static ENDING_RELIC_REQUEST:std::sync::Mutex<Option<(erdtree_tower::ending::EndingRelic,u32)>>=std::sync::Mutex::new(None);
pub fn set_ending_shrine_state(act:u8,endless:bool,in_finale:bool,runes:u32,relics:Vec<erdtree_tower::ending::EndingRelic>) {
    if let Ok(mut s)=ENDING_SHRINE_SNAP.lock() {
        s.act=act;s.endless=endless;s.in_finale=in_finale;s.runes=runes;s.relics=relics;
    }
}
pub fn take_ending_relic_request()->Option<(erdtree_tower::ending::EndingRelic,u32)> {
    ENDING_RELIC_REQUEST.lock().ok()?.take()
}
fn ending_shrine_visible()->bool {
    ENDING_SHRINE_SNAP.lock().ok().is_some_and(|s|!s.endless&&!s.in_finale&&(1..=3).contains(&s.act))
}
fn clear_fool_loadout_menu() {
    if let Ok(mut m)=FOOL_LOADOUT_MENU.lock() {
        *m=FoolLoadoutMenu::default();
    }
}
/// 营地调灵（小红帽）：菜单项与无可用骨灰提示（文字在 scene-builder/RecoveryText.cs）。
pub const REVIVE_OPTION:i32=30_001_000;
pub const REVIVE_DONE:i32=REVIVE_OPTION+3;
pub const REVIVE_NONE:i32=REVIVE_OPTION+1;
pub const REVIVE_FAILED:i32=REVIVE_OPTION+4;
/// 营地小红帽一级菜单「补充圣杯瓶」与二级菜单的「返回」（文字在 examples/event_dialog_text.rs）
pub const CAMP_REFILL_MENU:i32=REVIVE_OPTION+5;
pub const CAMP_BACK:i32=REVIVE_OPTION+6;
/// 补瓶二级菜单：选项编号沿用原来的 1–4（运行时按编号补瓶），98 为返回
const CAMP_REFILLS:[(i32,i32);4]=[(1,9500000),(2,9500044),(3,9500106),(4,9500107)];
const CAMP_REFILL_STATE:u8=40;
pub const TUNE_OPTION:i32=9500155;
/// 营地：身上没有强化石（铁匠强化、护符升阶、调灵、商店强化共用）
pub const NO_STONE:i32=9500185;
/// 营地：余烬「帐篷」免费补瓶，营地送的强化石保留
pub const TENT_REFILL:i32=9500186;
pub const TUNE_NONE:i32=9500156;
use erdtree_tower::regional_events::Trial;
const TRIAL_CHOICES:[(i32,Trial);5]=[(9500094,Trial::Descent),(9500115,Trial::Stormveil),(9500117,Trial::Chariot),(9500210,Trial::HereticalRise),(9500116,Trial::Skip)];
impl EventMenu {
    fn confirmation(self,choice:i32)->Option<i32> {
        use erdtree_tower::regional_events::Trial;
        match self.request(choice)? {
            EventRequest::Dance(_)=>Some(9500222),
            EventRequest::Gamble(_) if self.gamble==Some(erdtree_tower::events::FURNACE as u8)=>Some(FURNACE_CONFIRM),
            EventRequest::Gamble(option)=>Some(GAMBLE_CONFIRM+i32::from(self.gamble?)*2+option as i32),
            EventRequest::Trial(Trial::Descent)|EventRequest::Descent=>Some(9500118),
            EventRequest::Trial(Trial::Mausoleum)=>Some(9500165),
            EventRequest::Trial(Trial::Stormveil)=>Some(9500119),
            EventRequest::Trial(Trial::Chariot)=>Some(9500120),
            EventRequest::Trial(Trial::HereticalRise)=>Some(9500214),
            EventRequest::Trial(Trial::Skip) if self.mausoleum_offer=>Some(9500167),
            EventRequest::Trial(Trial::Skip)|EventRequest::Stormveil(false)=>Some(9500121),
            EventRequest::Stormveil(true)=>Some(if self.chariot{9500120}else{9500119}),
            _=>None,
        }
    }
    fn confirmed(self,choice:Option<i32>,answer:i32)->Option<EventRequest> {
        if !dialog_confirmed(answer){return None;}
        let choice=choice?;self.confirmation(choice)?;self.request(choice)
    }
    fn request(self,choice:i32)->Option<EventRequest> {
        if self.dance {return (!self.used&&!self.busy&&(1..=2).contains(&choice)).then_some(EventRequest::Dance(choice.wrapping_sub(1) as usize));}
        if self.mausoleum_offer {
            if self.used||self.busy{return None;}
            return match choice {1=>Some(EventRequest::Trial(erdtree_tower::regional_events::Trial::Mausoleum)),2=>Some(EventRequest::Trial(erdtree_tower::regional_events::Trial::Skip)),_=>None};
        }
        if self.gamble==Some(erdtree_tower::events::FURNACE as u8) {return (!self.used&&!self.busy&&choice==1).then_some(EventRequest::Gamble(0));}
        if self.gamble.is_some() {return (!self.used&&!self.busy&&(1..=2).contains(&choice)).then(||EventRequest::Gamble((choice-1) as usize));}
        if self.trial {
            if self.used||self.busy{return None;}
            return TRIAL_CHOICES.get(choice.wrapping_sub(1) as usize).map(|&(_,trial)|EventRequest::Trial(trial));
        }
        if self.stormveil {return (!self.used&&!self.busy&&(1..=2).contains(&choice)).then_some(EventRequest::Stormveil(choice==1));}
        if self.descent {return (choice==1&&!self.used&&!self.busy).then_some(EventRequest::Descent);}
        if self.recovery {return (!self.used&&!self.busy&&(1..=3).contains(&choice)).then(||EventRequest::Recovery((choice-1) as usize));}
        if self.scarabs {return (choice==1&&self.ready&&!self.busy&&self.attempts<3).then_some(EventRequest::Scarabs);}
        (self.altar&&!self.locked&&!self.used&&!self.busy&&(1..=3).contains(&choice)).then(||EventRequest::Altar((choice-1) as usize))
    }
}
#[derive(Default)]
struct CampInteraction { used: bool, pending: Option<i32>, waiting_since: Option<std::time::Instant> }
impl CampInteraction {
    fn request(&mut self, choice:i32)->bool {
        if self.used || self.pending.is_some() || !matches!(choice,1..=4) {return false;}
        self.pending=Some(choice);self.waiting_since=Some(std::time::Instant::now());true
    }
}
// Owned and invoked only by the serialized game-task callback.
unsafe impl Send for NativeTalk {}
impl NativeTalk {
    fn log_shop_tear(&mut self,stage:&str) {
        let debug=super::debug_menu::enabled();
        if !debug&&!super::seamless::active(){return;}
        super::native_shop::log_stock_sources(stage);
        let owns=self.query(47,&[3,erdtree_tower::elite::TEAR as i32,2,0,0]);
        super::log(format!("SHOP_TEAR {stage} native_item_query={owns:?} (raw result; not purchase eligibility)"));
        if let Ok(player)=unsafe {eldenring::cs::PlayerIns::local_player()} {
            super::native_shop::log_sacred_tear_shop(stage,unsafe {player.player_game_data.as_ref()});
        } else {super::log(format!("SHOP_TEAR {stage} player unavailable"));}
    }
    pub fn new(block: i32, handle: FieldInsHandle, service: u32) -> Self {
        if service == 1 {
            tighten_smith_talk_range();
        }
        Self { script: TalkScript::new(BlockId::from(block), 950000000 + service as i32, handle), service, state: 0, menu_kind: 0, choice: None, flask_upgrade: None, camp: CampInteraction::default(),revival_offers:vec![],revival_selected:None,revival_request:None,event_menu:Default::default(),event_request:None,event_confirmation:None,talismans:Vec::new(),talisman:None,spirit_session:None }
    }
    fn event(&mut self, id: i32, args: &[i32]) -> Result<(), String> {
        if id==48 {super::whetblades::sync_owned()?;}
        let args: Vec<_> = args.iter().copied().map(EzStateValue::Int32).collect();
        self.script.event((id, args)).map_err(|e| e.to_string())
    }
    fn query(&mut self, id: i32, args: &[i32]) -> Result<i32, String> {
        let args: Vec<_> = args.iter().copied().map(EzStateValue::Int32).collect();
        self.script.env((id, args)).map(i32::from).map_err(|e| e.to_string())
    }
    /// 营地小红帽一级菜单（补瓶二级菜单的“返回”也回到这里）
    fn camp_main_menu(&mut self)->Result<(),String> {
        self.event(110,&[])?;self.event(20,&[])?;
        for (choice,message) in [(1,CAMP_REFILL_MENU),(5,TUNE_OPTION),(6,REVIVE_OPTION),(99,9500003)] {self.event(19,&[choice,message,-1])?;}
        self.event(10,&[1])?;self.state=1;Ok(())
    }
    /// 补瓶二级菜单：四种分配 + 返回
    fn camp_refill_menu(&mut self)->Result<(),String> {
        self.event(110,&[])?;self.event(20,&[])?;
        for (choice,message) in CAMP_REFILLS {self.event(19,&[choice,message,-1])?;}
        self.event(19,&[98,CAMP_BACK,-1])?;
        self.event(10,&[1])?;self.state=CAMP_REFILL_STATE;Ok(())
    }
    /// 梅琳娜「移除余烬」分页子菜单
    fn open_ember_remove_menu(&mut self)->Result<(),String> {
        let rows=EMBER_MENU.lock().map(|m|m.page_rows()).unwrap_or_default();
        self.event(110,&[])?;self.event(20,&[])?;
        for (choice,message) in rows {self.event(19,&[choice,message,-1])?;}
        self.event(10,&[1])?;self.state=EMBER_REMOVE_STATE;Ok(())
    }
    /// 愚者专属：梅琳娜「记忆变身形态」4 槽上场列表
    fn open_fool_slots_menu(&mut self)->Result<(),String> {
        let rows=FOOL_LOADOUT_MENU.lock().map(|m|m.slot_rows()).unwrap_or_default();
        self.event(110,&[])?;self.event(20,&[])?;
        for (choice,message) in rows {self.event(19,&[choice,message,-1])?;}
        self.event(10,&[1])?;self.state=FOOL_SLOTS_STATE;Ok(())
    }
    /// 愚者专属：分页浏览全部备选与上场怪物并装备到当前槽位
    fn open_fool_pick_menu(&mut self)->Result<(),String> {
        let rows=FOOL_LOADOUT_MENU.lock().map(|m|m.pick_rows()).unwrap_or_default();
        self.event(110,&[])?;self.event(20,&[])?;
        for (choice,message) in rows {self.event(19,&[choice,message,-1])?;}
        self.event(10,&[1])?;self.state=FOOL_PICK_STATE;Ok(())
    }
    pub fn dialog(&mut self, text: i32) -> Result<(), String> {
        self.camp.waiting_since = None;
        self.event(17, &[7, text, 1, 0, 1])?;
        self.state = 4;
        Ok(())
    }
    pub fn active(&self) -> bool { self.state != 0 }
    pub fn suspend(&mut self)->Result<(),String> {
        if !self.active(){return Ok(());}
        if self.service==2&&self.state==3 {
            sync_inventory_before_menu_close(true,false);
            SHOP_MENU_OPEN.store(false,Ordering::Release);
        }
        if matches!(self.state,7|8) {
            if self.service==2&&self.menu_kind==6 {
                sync_inventory_before_menu_close(false,true);
                SELL_MENU_OPEN.store(false,Ordering::Release);
            }
            OWNED_MENU_OPEN.store(false,Ordering::Release);
        }
        if matches!(self.state,22..=24){super::custom_event_ui::close();}
        if matches!(self.state,EMBER_REMOVE_STATE|EMBER_REMOVE_CONFIRM_STATE){clear_ember_remove_menu();}
        if matches!(self.state,FOOL_SLOTS_STATE|FOOL_PICK_STATE){clear_fool_loadout_menu();}
        if super::fool_memory::active() {super::fool_memory::cancel();}
        for event in [67,18,35] {self.event(event,&[])?;}
        self.spirit_session=None;
        self.state=0;self.choice=None;self.event_request=None;self.event_confirmation=None;
        Ok(())
    }
    pub fn waiting_revival(&self)->bool {self.service==0&&self.state==27}
    pub fn set_revival_offers(&mut self,offers:&[(u32,u32)]){
        if self.waiting_revival() {
            self.state=28;
            self.revival_offers.clear();self.revival_offers.extend_from_slice(offers);
        }
    }
    pub fn set_camp_used(&mut self, used:bool) {self.camp.used=used;}
    pub fn take_refill(&mut self)->Option<i32> {self.camp.pending.take()}
    pub fn set_event_menu(&mut self,menu:EventMenu){self.event_menu=menu;}
    pub fn take_event_request(&mut self)->Option<EventRequest>{self.event_request.take()}
    pub fn consume_key(&mut self)->Result<(),String>{self.event(52,&[3,8000,-1])}
    pub fn poll(&mut self) -> Result<(), String> {
        match self.state {
            0 => {
                if self.query(56, &[if self.service==7 {6430}else if self.service == 1 {9500001} else {6000}])? == 0 { return Ok(()); }
                if self.service==7 {
                    self.event(110,&[])?;self.event(20,&[])?;
                    if !self.event_menu.used&&!self.event_menu.busy {self.event(19,&[1,9500160,-1])?;}
                    if !self.event_menu.busy {self.event(19,&[2,9500162,-1])?;}
                    self.event(19,&[99,9500003,-1])?;self.event(10,&[1])?;self.state=1;return Ok(());
                }
                super::log(format!("Native NPC interaction: service={}", self.service));
                if self.service==4 {
                    self.event(110,&[])?;
                    self.choice=Some(1);
                    return Ok(());
                }
                if self.service==6 && self.event_menu.trial {
                    if self.event_menu.mausoleum_offer {
                        if self.event_menu.busy||self.event_menu.used{return Ok(());}
                        self.event(110,&[])?;self.event(20,&[])?;
                        for (choice,text) in [(1,9500164),(2,9500166),(99,9500003)]{self.event(19,&[choice,text,-1])?;}
                        self.event(10,&[1])?;self.state=1;return Ok(());
                    }
                    if self.event_menu.busy||self.event_menu.used {return Ok(());}
                    self.event(110,&[])?;self.event(20,&[])?;
                    for (i,(text,_)) in TRIAL_CHOICES.into_iter().enumerate(){self.event(19,&[i as i32+1,text,-1])?;}
                    self.event(19,&[99,9500003,-1])?;self.event(10,&[1])?;self.state=1;return Ok(());
                }
                if self.service==6 && self.event_menu.stormveil {
                    if self.event_menu.busy||self.event_menu.used {return Ok(());}
                    self.event(110,&[])?;self.event(20,&[])?;
                    self.event(19,&[1,if self.event_menu.chariot{9500117}else{9500115},-1])?;self.event(19,&[2,9500116,-1])?;self.event(19,&[99,9500003,-1])?;
                    self.event(10,&[1])?;self.state=1;return Ok(());
                }
                if self.service==6 && self.event_menu.descent {
                    if self.event_menu.busy||self.event_menu.used {return Ok(());}
                    self.event(110,&[])?;self.event(20,&[])?;
                    self.event(19,&[1,9500094,-1])?;self.event(19,&[99,9500003,-1])?;
                    self.event(10,&[1])?;self.state=1;return Ok(());
                }
                if self.service==6 && self.event_menu.recovery {
                    if self.event_menu.used {return self.dialog(9500093);}
                    if self.event_menu.busy {return Ok(());}
                    self.event(110,&[])?;self.event(20,&[])?;
                    self.event(19,&[1,9500091,-1])?;self.event(19,&[2,9500092,-1])?;self.event(19,&[3,9500158,-1])?;self.event(19,&[99,9500003,-1])?;
                    self.event(10,&[1])?;self.state=1;return Ok(());
                }
                if self.service==6 && self.event_menu.scarabs {
                    if self.event_menu.attempts>=3 {return self.dialog(9500083);}
                    if !self.event_menu.ready||self.event_menu.busy {return self.dialog(9500082);}
                    self.event(110,&[])?;self.event(20,&[])?;
                    self.event(19,&[1,9500080,-1])?;self.event(19,&[2,9500081,-1])?;self.event(19,&[99,9500003,-1])?;
                    self.event(10,&[1])?;self.state=1;return Ok(());
                }
                if self.service==6&&self.event_menu.custom_panel {
                    if self.event_menu.busy||self.event_menu.used {return Ok(());}
                    self.event(110,&[])?;
                    self.event_request=Some(EventRequest::CustomPanel);
                    self.state=22;
                    return Ok(());
                }
                if self.service==6&&self.event_menu.dance {
                    if self.event_menu.used{return self.dialog(9500223);}
                    if self.event_menu.busy{return Ok(());}
                    self.event(110,&[])?;self.event(20,&[])?;
                    self.event(19,&[1,9500220,-1])?;self.event(19,&[2,9500221,-1])?;self.event(19,&[99,9500003,-1])?;
                    self.event(10,&[1])?;self.state=1;return Ok(());
                }
                // 赌运事件：原版对话菜单，两个选项各带确认说明
                if self.service==6 && let Some(gamble)=self.event_menu.gamble {
                    if self.event_menu.used {return self.dialog(GAMBLE_USED);}
                    if self.event_menu.busy {return Ok(());}
                    self.event(110,&[])?;self.event(20,&[])?;
                    if usize::from(gamble)==erdtree_tower::events::FURNACE {
                        self.event(19,&[1,FURNACE_OPTION,-1])?;self.event(19,&[99,9500003,-1])?;
                    }else{
                        let first=GAMBLE_OPTIONS+i32::from(gamble)*2;
                        self.event(19,&[1,first,-1])?;self.event(19,&[2,first+1,-1])?;self.event(19,&[99,9500003,-1])?;
                    }
                    self.event(10,&[1])?;self.state=1;return Ok(());
                }
                if self.service==6 && self.event_menu.locked {return self.dialog(9500073);}
                if self.service==6 && !self.event_menu.altar {return self.dialog(9500053);}
                if self.service==6 && self.event_menu.busy {return self.dialog(9500054);}
                if self.service==6 && self.event_menu.used {return self.dialog(9500055);}
                // 营地服务用过之后菜单照常打开：补过瓶或强化石用光后补瓶会被拒绝，调灵只要身上还有强化石就能用
                self.event(110, &[])?;
                self.event(20, &[])?;
                if self.service==6 {
                    self.event(19,&[1,9500050,-1])?;
                    self.event(19,&[2,9500051,-1])?;
                    self.event(19,&[3,9500052,-1])?;
                    self.event(19,&[99,9500003,-1])?;
                } else if self.service == 3 {
                    let messages: &[i32] = &[9500020,9500021,9500104];
                    for (i,&message) in messages.iter().enumerate() { self.event(19,&[i as i32+1,message,-1])?; }
                    self.event(19,&[4,9500124,-1])?;
                    if super::training::offered()||super::training::active() {self.event(19,&[5,super::training::LABEL,-1])?;}
                    self.event(19,&[99,9500003,-1])?;
                } else if self.service==0 {
                    // 一级菜单：补充圣杯瓶（进二级菜单选分配）、升级骨灰、复活骨灰；与 camp_main_menu 相同
                    for (choice,message) in [(1,CAMP_REFILL_MENU),(5,TUNE_OPTION),(6,REVIVE_OPTION),(99,9500003)] {
                        self.event(19,&[choice,message,-1])?;
                    }
                } else if self.service==1 {
                    // 换战灰／质变只在梅琳娜（综合服务）那里提供，铁匠只管强化：选项编号保持 1、2（战斗法师仍是 4，变身强化为 5）
                    for (choice,message) in [(1,9500001),(2,9500041)] {
                        self.event(19,&[choice,message,-1])?;
                    }
                    if super::possess::fool_loadout_active() {
                        self.event(19,&[POSSESS_UPGRADE_CHOICE,super::custom_event_ui::POSSESS_UPGRADE_OPTION,-1])?;
                    }
                    if ending_shrine_visible() {
                        self.event(19,&[ENDING_SHRINE_CHOICE,super::custom_event_ui::ENDING_SHRINE_OPTION,-1])?;
                    }
                    if super::embers::BATTLEMAGE_HELD.load(Ordering::Relaxed) {self.event(19,&[4,BATTLEMAGE_OPTION,-1])?;}
                    self.event(19,&[99,9500003,-1])?;
                } else if self.service==5 {
                    for (i,message) in [9500040,9500042,9500043,9500045,9500046,9500071].into_iter().enumerate() {self.event(19,&[i as i32+1,message,-1])?;}
                    if super::possess::fool_loadout_active(){self.event(19,&[FOOL_LOADOUT_CHOICE,super::custom_event_ui::FOOL_LOADOUT_OPTION,-1])?;}
                    // HansFix：储物箱（选项 10，原版赐福的 OpenRepository）
                    self.event(19,&[STORAGE_CHOICE,STORAGE_OPTION,-1])?;
                    if has_held_embers(){self.event(19,&[EMBER_REMOVE_CHOICE,super::custom_event_ui::EMBER_REMOVE_OPTION,-1])?;}
                    // 训练场：没有暂退与结束旅程，换成打开训练场面板
                    if super::training::active() {self.event(19,&[TRAINING_CHOICE,super::training::LABEL,-1])?;}
                    else {
                        if SAVE_ALLOWED.load(Ordering::Acquire){self.event(19,&[11,9500123,-1])?;}
                        self.event(19,&[9,9500108,-1])?;
                    }
                    self.event(19,&[99,9500003,-1])?;
                } else if self.service==2 {
                    // 商店：查看货物、出售武器、强化武器（消耗一块强化石，与营地铁匠相同）
                    for (choice,message) in [(1,9500002),(2,9500111),(3,9500001),(99,9500003)] {self.event(19,&[choice,message,-1])?;}
                } else {
                    self.event(19, &[1, if self.service==5 {9500040}else{9500000 + self.service as i32}, -1])?;
                    self.event(19, &[2, 9500003, -1])?;
                }
                self.event(10, &[1])?;
                self.state = 1;
            }
            1 => {
                if self.query(59, &[1, 0])? != 0 { return Ok(()); }
                let choice = self.query(23, &[])?;
                if self.service==7 {
                    self.state=0;
                    if choice==1&&!self.event_menu.used&&!self.event_menu.busy {
                        self.event(17,&confirmation_dialog(9500161))?;self.event_confirmation=Some(1);self.state=19;
                    }else if choice==2&&!self.event_menu.busy {self.choice=Some(2);}
                    return Ok(());
                }
                if self.service==6 {
                    self.state=0;
                    if self.event_menu.scarabs&&choice==2 {return self.dialog(9500085);}
                    if let Some(text)=self.event_menu.confirmation(choice) {
                        self.event(17,&confirmation_dialog(text))?;
                        self.event_confirmation=Some(choice);self.state=19;return Ok(());
                    }
                    self.event_request=self.event_menu.request(choice);
                    return Ok(());
                }
                if self.service == 3 || self.service == 4 {
                    self.choice=Some(choice); self.state=0; return Ok(());
                }
                if self.service==1&&choice==4&&super::embers::BATTLEMAGE_HELD.load(Ordering::Relaxed) {
                    // 战斗法师：免费，二选一（智力 / 信仰），作用在右手武器上
                    self.event(110,&[])?;self.event(20,&[])?;
                    self.event(19,&[1,BATTLEMAGE_OPTION+1,-1])?;self.event(19,&[2,BATTLEMAGE_OPTION+2,-1])?;self.event(19,&[99,9500003,-1])?;
                    self.event(10,&[1])?;self.state=21;return Ok(());
                }
                if self.service==1 {
                    // 强化与护符升阶各用一块强化石；营地的一次服务用掉之后，身上还有强化石也能继续用
                    if smith_uses_allowance(choice) {
                        let player=unsafe {eldenring::cs::PlayerIns::local_player()}.map_err(|_|"角色未加载")?;
                        let data=unsafe {player.player_game_data.as_ref()};
                        let quantity=super::smith::remaining(data);
                        super::log(format!("Smith menu: choice={choice}, voucher={quantity}, equipped={:?}",data.equipment.chr_asm.equipment_param_ids));
                        if quantity==0 {return self.dialog(NO_STONE);}
                    }
                    if choice==2 {
                        let player=unsafe {eldenring::cs::PlayerIns::local_player()}.map_err(|_|"角色未加载")?;
                        self.talismans=super::smith::talisman_offers(unsafe {player.player_game_data.as_ref()})?;
                        if self.talismans.is_empty(){return self.dialog(9500112);}
                        self.event(110,&[])?;self.event(20,&[])?;
                        for i in 0..self.talismans.len(){self.event(19,&[i as i32+1,self.talismans[i].text,-1])?;}
                        self.event(19,&[999,9500003,-1])?;self.event(10,&[1])?;self.state=17;return Ok(());
                    }
                    if choice==POSSESS_UPGRADE_CHOICE && super::possess::fool_loadout_active() {
                        if super::possess::upgrade_level() >= erdtree_tower::possess_rewards::MAX_UPGRADE_LEVEL {
                            return self.dialog(super::custom_event_ui::POSSESS_UPGRADE_MAX);
                        }
                        let player=unsafe {eldenring::cs::PlayerIns::local_player()}.map_err(|_|"角色未加载")?;
                        if super::smith::remaining(unsafe {player.player_game_data.as_ref()})==0 {
                            return self.dialog(NO_STONE);
                        }
                        self.event(17,&confirmation_dialog(super::custom_event_ui::POSSESS_UPGRADE_CONFIRM))?;
                        self.state=POSSESS_UPGRADE_CONFIRM_STATE;
                        return Ok(());
                    }
                    if choice==ENDING_SHRINE_CHOICE && ending_shrine_visible() {
                        use erdtree_tower::ending::EndingRelic;
                        let snap=ENDING_SHRINE_SNAP.lock().map(|s|s.clone()).unwrap_or_default();
                        let mut opts:Vec<(i32,i32)>=Vec::new();
                        if !snap.relics.contains(&EndingRelic::NeedleShard) {
                            opts.push((1,super::custom_event_ui::ENDING_SHRINE_NEEDLE));
                        }
                        if !snap.relics.contains(&EndingRelic::MoonFragment) {
                            opts.push((2,super::custom_event_ui::ENDING_SHRINE_MOON));
                        }
                        if snap.act>=3 && !snap.relics.contains(&EndingRelic::GateSeal) {
                            opts.push((3,super::custom_event_ui::ENDING_SHRINE_FORGE_GATE));
                        }
                        if snap.act>=3 && !snap.relics.contains(&EndingRelic::NightCrown) {
                            opts.push((4,super::custom_event_ui::ENDING_SHRINE_FORGE_CROWN));
                        }
                        if opts.is_empty() {
                            return self.dialog(super::custom_event_ui::ENDING_SHRINE_ALL_DONE);
                        }
                        self.event(110,&[])?;self.event(20,&[])?;
                        for (id,label) in opts {self.event(19,&[id,label,-1])?;}
                        self.event(19,&[99,9500003,-1])?;
                        self.event(10,&[1])?;
                        self.state=ENDING_SHRINE_STATE;
                        return Ok(());
                    }
                    if let Some((event,args,menu))=smith_menu(choice) {
                        if choice==1 {super::smith::configure_menu()?;}
                        self.event(event,&args)?;self.menu_kind=menu;OWNED_MENU_OPEN.store(true,Ordering::Release);self.state=7;
                    } else {self.state=0;}
                    return Ok(());
                }
                if self.service==5&&choice!=1 {
                    if choice==TRAINING_CHOICE {self.state=0;super::training::open();return Ok(());}
                    if choice==FOOL_LOADOUT_CHOICE && super::possess::fool_loadout_active() {
                        let native_ok=unsafe {eldenring::cs::PlayerIns::local_player_mut()}
                            .map_err(|_|"角色未加载".to_string())
                            .and_then(|player|super::fool_memory::open(unsafe {player.player_game_data.as_mut()}));
                        match native_ok {
                            Ok(()) => {
                                if let Err(err)=self.event(super::fool_memory::OPEN_EVENT,&super::fool_memory::OPEN_ARGS) {
                                    super::fool_memory::cancel();
                                    return Err(err);
                                }
                                self.menu_kind=super::fool_memory::MENU_KIND;
                                OWNED_MENU_OPEN.store(true,Ordering::Release);
                                self.state=7;
                                return Ok(());
                            }
                            Err(err) => {
                                super::log(format!("FOOL_MEMORY fallback to talk list: {err}"));
                                if let Ok(mut m)=FOOL_LOADOUT_MENU.lock() {m.open_slots();}
                                return self.open_fool_slots_menu();
                            }
                        }
                    }
                    if choice==EMBER_REMOVE_CHOICE {
                        let held=HELD_EMBERS.lock().map(|g|g.clone()).unwrap_or_default();
                        let opened=EMBER_MENU.lock().map(|mut m|m.open(held)).unwrap_or(false);
                        if !opened {return self.dialog(super::custom_event_ui::EMBER_REMOVE_EMPTY);}
                        return self.open_ember_remove_menu();
                    }
                    if choice==11 && SAVE_ALLOWED.load(Ordering::Acquire) {
                        self.state=0;
                        super::suspension::REQUEST.store(true,Ordering::Release);
                        return Ok(());
                    }
                    if choice==9 {
                        if !END_ALLOWED.load(Ordering::Relaxed){return self.dialog(9500110);}
                        self.event(17,&confirmation_dialog(9500109))?;self.state=16;return Ok(());
                    }
                    if choice==5 {
                        if self.query(47,&[3,erdtree_tower::elite::TEAR as i32,2,0,0])?==0{return self.dialog(9500048);}
                        let player=unsafe {eldenring::cs::PlayerIns::local_player()}.map_err(|_|"角色未加载")?;
                        let Ok(plan)=super::flasks::restoration_upgrade(unsafe {player.player_game_data.as_ref()}) else {return self.dialog(9500070);};
                        self.flask_upgrade=Some(plan);
                        self.event(17,&confirmation_dialog(9500047))?;self.state=13;return Ok(());
                    }
                    if choice==4 {
                        if self.query(47,&[3,super::rebirth::TEAR,2,0,0])?==0 {return self.dialog(22001002);}
                        self.event(17,&confirmation_dialog(22001000))?;
                        self.state=9;return Ok(());
                    }
                    if let Some((event,args,menu))=attendant_menu(choice) {self.event(event,&args)?;self.menu_kind=menu;OWNED_MENU_OPEN.store(true,Ordering::Release);self.state=7;} else {self.state=0;}
                    return Ok(());
                }
                if self.service==2&&choice==2 {
                    self.event(46,&[-1,-1])?;self.menu_kind=6;SELL_MENU_OPEN.store(true,Ordering::Release);OWNED_MENU_OPEN.store(true,Ordering::Release);self.state=7;return Ok(());
                }
                if self.service==2&&choice==3 {
                    let player=unsafe {eldenring::cs::PlayerIns::local_player()}.map_err(|_|"角色未加载")?;
                    if super::smith::remaining(unsafe {player.player_game_data.as_ref()})==0 {return self.dialog(NO_STONE);}
                    super::smith::configure_menu()?;
                    let (event,args,menu)=smith_menu(1).unwrap();
                    self.event(event,&args)?;self.menu_kind=menu;OWNED_MENU_OPEN.store(true,Ordering::Release);self.state=7;return Ok(());
                }
                if self.service==0&&choice==1 {return self.camp_refill_menu();}
                // 原生调灵每次消耗一块强化石。
                if self.service==0&&choice==6{
                    self.state=27;return Ok(());
                }
                if self.service==0&&choice==5 {
                    let player=unsafe {eldenring::cs::PlayerIns::local_player()}.map_err(|_|"角色未加载")?;
                    let data=unsafe {player.player_game_data.as_ref()};
                    if super::smith::remaining(data)==0 {return self.dialog(NO_STONE);}
                    let offers=super::spirit_tune::offers(data);
                    if offers.is_empty() {return self.dialog(TUNE_NONE);}
                    let session=super::spirit_tune::prepare(data)?;
                    self.event(super::spirit_tune::OPEN_EVENT,&[])?;
                    self.spirit_session=Some(session);self.menu_kind=super::spirit_tune::MENU_KIND;self.state=7;return Ok(());
                }
                if choice != 1 && !(self.service == 0 && matches!(choice,2..=4)) { self.state = 0; return Ok(()); }
                if self.service == 5 {
                    let player=unsafe {eldenring::cs::PlayerIns::local_player()}.map_err(|_|"角色未加载")?;
                    super::level_cost::configure(unsafe {player.player_game_data.as_ref()}.archetype)?;
                    self.event(31,&[])?;
                    self.state=5;
                } else if self.service == 2 {
                    let player=unsafe {eldenring::cs::PlayerIns::local_player()}.map_err(|_|"角色未加载")?;
                    super::native_shop::refresh_weapon_levels(unsafe {player.player_game_data.as_ref()})?;
                    self.log_shop_tear("open");
                    self.event(22, &[super::native_shop::GOODS as i32, (super::native_shop::GOODS+super::native_shop::MAX_STOCK-1) as i32])?;
                    SHOP_MENU_OPEN.store(true,Ordering::Release);
                    self.state = 3;
                } else if self.service == 0 {
                    // 日志：联机有人反馈小红帽被一人用过之后别人补不了瓶，记下每次请求与被拒的原因
                    if !self.camp.request(choice) {
                        super::log(format!("Camp refill refused: choice={choice} used={} pending={:?}",self.camp.used,self.camp.pending));
                        return self.dialog(9500011);
                    }
                    super::log(format!("Camp refill requested: choice={choice}"));
                    self.state = 2;
                }
            }
            28 => {
                    if self.revival_offers.is_empty(){return self.dialog(REVIVE_NONE);}
                    self.event(110,&[])?;self.event(20,&[])?;
                    for i in 0..self.revival_offers.len(){
                        self.event(19,&[i as i32+1,super::custom_event_ui::ash_name(self.revival_offers[i].1),-1])?;
                    }
                    self.event(19,&[9999,9500003,-1])?;self.event(10,&[1])?;self.state=25;
            }
            27 => {},
            CAMP_REFILL_STATE => if self.query(59,&[1,0])?==0 {
                let choice=self.query(23,&[])?;
                if choice==98 {return self.camp_main_menu();}
                if !matches!(choice,1..=4) {self.state=0;return Ok(());}
                // 日志：联机有人反馈小红帽被一人用过之后别人补不了瓶，记下每次请求与被拒的原因
                if !self.camp.request(choice) {
                    super::log(format!("Camp refill refused: choice={choice} used={} pending={:?}",self.camp.used,self.camp.pending));
                    return self.dialog(9500011);
                }
                super::log(format!("Camp refill requested: choice={choice}"));
                self.state=2;
            },
            25 => if self.query(59,&[1,0])?==0{
                let choice=self.query(23,&[])?;
                self.revival_selected=choice.checked_sub(1).and_then(|i|self.revival_offers.get(i as usize)).copied();
                self.state=0;
                if self.revival_selected.is_some(){self.event(17,&confirmation_dialog(REVIVE_OPTION+2))?;self.state=26;}
            },
            26 => if self.query(58,&[0])?==0{
                let selected=self.revival_selected.take();
                if dialog_confirmed(self.query(22,&[])?){self.revival_request=selected;}
                self.state=0;
            },
            22 => {
                let Some(labels)=super::custom_event_ui::rows() else {self.state=0;return Ok(());};
                self.event(20,&[])?;
                for (i,text) in labels.into_iter().enumerate(){self.event(19,&[i as i32+1,text,-1])?;}
                self.event(19,&[99,9500003,-1])?;
                self.event(10,&[1])?;
                self.state=23;
            }
            23 => {
                if !super::custom_event_ui::active(){return self.suspend();}
                if self.query(59,&[1,0])?!=0{return Ok(());}
                let choice=self.query(23,&[])?;
                if choice<=0||choice==99{super::custom_event_ui::close();self.state=0;}
                else if let Some(text)=super::custom_event_ui::select((choice-1) as usize){
                    self.event(17,&confirmation_dialog(text))?;self.state=24;
                }else{self.state=22;}
            }
            24 => {
                if !super::custom_event_ui::active(){return self.suspend();}
                if self.query(58,&[0])?!=0{return Ok(());}
                let yes=dialog_confirmed(self.query(22,&[])?);
                super::custom_event_ui::confirm(yes);
                self.state=if yes{0}else{22};
            }
            19 => if self.query(58,&[0])?==0 {
                let choice=self.event_confirmation.take();
                let answer=self.query(22,&[])?;
                if self.service==7 {self.choice=choice.filter(|_|answer==1);self.state=0;return Ok(());}
                self.event_request=self.event_menu.confirmed(choice,answer);self.state=0;
            },
            2 => {
                // 看门狗：若上游异常跳过 notice()，2 秒后自动退出等待态，防止营地全部 NPC 永久锁死。
                if self.camp.pending.is_none() && self.camp.waiting_since.is_some_and(|at| at.elapsed() >= std::time::Duration::from_secs(2)) {
                    super::log("Camp refill talk watchdog reset state=2 -> 0");
                    self.camp.waiting_since = None;
                    self.state = 0;
                }
            },
            3 => if self.query(59, &[5, 0])? == 0 { if self.service==2 {sync_inventory_before_menu_close(true,false);SHOP_MENU_OPEN.store(false,Ordering::Release);self.log_shop_tear("close");} self.state = 0; },
            4 => if self.query(58, &[0])? == 0 { self.state = 0; },
            16 => if self.query(58,&[0])?==0 {
                if dialog_confirmed(self.query(22,&[])?)&&END_ALLOWED.load(Ordering::Relaxed){END_REQUESTED.store(true,Ordering::Relaxed);}
                self.state=0;
            },
            21 => if self.query(59,&[1,0])?==0 {
                let choice=self.query(23,&[])?;self.state=0;
                if matches!(choice,1|2) {
                    self.event(17,&confirmation_dialog(9500190+choice-1))?;
                    self.state=29+(choice-1) as u8;
                }
            },
            29|30 => if self.query(58,&[0])?==0 {
                let stat=confirmed_scaling(self.state,self.query(22,&[])?);
                self.state=0;
                if let Some(stat)=stat && super::embers::BATTLEMAGE_HELD.load(Ordering::Relaxed)
                    && let Ok(mut request)=BATTLEMAGE_REQUEST.lock(){*request=Some(stat);}
            },
            EMBER_REMOVE_STATE => if self.query(59,&[1,0])?==0 {
                let choice=self.query(23,&[])?;
                if choice==EMBER_REMOVE_PREV {
                    if let Ok(mut m)=EMBER_MENU.lock() {m.page=m.page.saturating_sub(1);}
                    return self.open_ember_remove_menu();
                }
                if choice==EMBER_REMOVE_NEXT {
                    if let Ok(mut m)=EMBER_MENU.lock() {
                        if (m.page+1)*EMBER_REMOVE_PER_PAGE<m.choices.len() {m.page+=1;}
                    }
                    return self.open_ember_remove_menu();
                }
                let picked=if (1..=EMBER_REMOVE_PER_PAGE as i32).contains(&choice) {
                    EMBER_MENU.lock().ok().and_then(|mut m|m.pick(choice))
                } else {None};
                if let Some(ember)=picked {
                    self.event(17,&confirmation_dialog(super::custom_event_ui::ember_remove_confirm(ember)))?;
                    self.state=EMBER_REMOVE_CONFIRM_STATE;
                } else {
                    clear_ember_remove_menu();
                    self.state=0;
                }
            },
            EMBER_REMOVE_CONFIRM_STATE => if self.query(58,&[0])?==0 {
                let selected=EMBER_MENU.lock().ok().and_then(|mut m|m.selected.take());
                if dialog_confirmed(self.query(22,&[])?) {
                    clear_ember_remove_menu();
                    if let Some(ember)=selected {
                        if let Ok(mut held)=HELD_EMBERS.lock() {held.retain(|&e|e!=ember);}
                        if let Ok(mut req)=REMOVE_EMBER_REQUEST.lock() {*req=Some(ember);}
                        return self.dialog(super::custom_event_ui::EMBER_REMOVE_DONE);
                    }
                    self.state=0;
                } else {
                    let has_any=EMBER_MENU.lock().map(|m|!m.choices.is_empty()).unwrap_or(false);
                    if has_any {return self.open_ember_remove_menu();}
                    self.state=0;
                }
            },
            FOOL_SLOTS_STATE => if self.query(59,&[1,0])?==0 {
                let choice=self.query(23,&[])?;
                if (1..=super::possess::LOADOUT_SLOTS as i32).contains(&choice) {
                    if let Ok(mut m)=FOOL_LOADOUT_MENU.lock() {m.open_pick((choice-1) as usize);}
                    return self.open_fool_pick_menu();
                }
                clear_fool_loadout_menu();
                self.state=0;
            },
            FOOL_PICK_STATE => if self.query(59,&[1,0])?==0 {
                let choice=self.query(23,&[])?;
                if choice==FOOL_PICK_PREV {
                    if let Ok(mut m)=FOOL_LOADOUT_MENU.lock() {m.page=m.page.saturating_sub(1);}
                    return self.open_fool_pick_menu();
                }
                if choice==FOOL_PICK_NEXT {
                    if let Ok(mut m)=FOOL_LOADOUT_MENU.lock() {
                        if (m.page+1)*FOOL_PICK_PER_PAGE<m.forms.len() {m.page+=1;}
                    }
                    return self.open_fool_pick_menu();
                }
                if choice==FOOL_PICK_BACK {
                    return self.open_fool_slots_menu();
                }
                let picked=if (1..=FOOL_PICK_PER_PAGE as i32).contains(&choice) {
                    FOOL_LOADOUT_MENU.lock().ok().and_then(|m|m.pick(choice).map(|idx|(m.slot,idx)))
                } else {None};
                if let Some((slot,form_idx))=picked {
                    let next=super::possess::set_fool_slot(slot,form_idx);
                    if let Ok(mut req)=FOOL_LOADOUT_SAVE_REQUEST.lock() {*req=Some(next);}
                    return self.open_fool_slots_menu();
                }
                clear_fool_loadout_menu();
                self.state=0;
            },
            17 => if self.query(59,&[1,0])?==0 {
                let choice=self.query(23,&[])?;
                self.talisman=usize::try_from(choice-1).ok().and_then(|i|self.talismans.get(i)).copied();
                if self.talisman.is_some(){self.event(17,&confirmation_dialog(9500113))?;self.state=18;}else{self.state=0;}
            },
            18 => if self.query(58,&[0])?==0 {
                let offer=self.talisman.take();self.state=0;
                if !dialog_confirmed(self.query(22,&[])?) {return Ok(());}
                let player=unsafe {eldenring::cs::PlayerIns::local_player_mut()}.map_err(|_|"角色未加载")?;
                if player.chr_ins.modules.data.hp<=0{return Ok(());}
                super::smith::upgrade_talisman(unsafe {player.player_game_data.as_mut()},offer.ok_or("护符选择已失效")?)?;
                self.dialog(9500114)?;
            },
            POSSESS_UPGRADE_CONFIRM_STATE => if self.query(58,&[0])?==0 {
                self.state=0;
                if !dialog_confirmed(self.query(22,&[])?) {return Ok(());}
                if super::possess::upgrade_level() >= erdtree_tower::possess_rewards::MAX_UPGRADE_LEVEL {
                    return self.dialog(super::custom_event_ui::POSSESS_UPGRADE_MAX);
                }
                let player=unsafe {eldenring::cs::PlayerIns::local_player_mut()}.map_err(|_|"角色未加载")?;
                if player.chr_ins.modules.data.hp<=0{return Ok(());}
                super::smith::consume_one(unsafe {player.player_game_data.as_mut()})?;
                let next=super::possess::increment_upgrade_level();
                if let Ok(mut req)=POSSESS_UPGRADE_SAVE_REQUEST.lock() {*req=Some(next);}
                self.dialog(super::custom_event_ui::POSSESS_UPGRADE_DONE)?;
            },
            ENDING_SHRINE_STATE => if self.query(59,&[1,0])?==0 {
                use erdtree_tower::ending::{CAMP_FORGE_PRICE,EndingRelic};
                let pick=self.query(23,&[])?;
                let selected=match pick {
                    1=>Some((EndingRelic::NeedleShard,0u32,super::custom_event_ui::ENDING_SHRINE_CONFIRM_NEEDLE)),
                    2=>Some((EndingRelic::MoonFragment,0u32,super::custom_event_ui::ENDING_SHRINE_CONFIRM_MOON)),
                    3=>Some((EndingRelic::GateSeal,CAMP_FORGE_PRICE,super::custom_event_ui::ENDING_SHRINE_CONFIRM_GATE)),
                    4=>Some((EndingRelic::NightCrown,CAMP_FORGE_PRICE,super::custom_event_ui::ENDING_SHRINE_CONFIRM_CROWN)),
                    _=>None,
                };
                if let Some((relic,cost,confirm_msg))=selected {
                    let runes=ENDING_SHRINE_SNAP.lock().map(|s|s.runes).unwrap_or(0);
                    if cost>0 && runes<cost {
                        self.state=0;
                        return self.dialog(super::custom_event_ui::ENDING_SHRINE_NO_RUNES);
                    }
                    if let Ok(mut s)=ENDING_SHRINE_SNAP.lock() {s.pending=Some((relic,cost));}
                    self.event(17,&confirmation_dialog(confirm_msg))?;
                    self.state=ENDING_SHRINE_CONFIRM_STATE;
                } else {
                    self.state=0;
                }
            },
            ENDING_SHRINE_CONFIRM_STATE => if self.query(58,&[0])?==0 {
                self.state=0;
                let pending=ENDING_SHRINE_SNAP.lock().ok().and_then(|mut s|s.pending.take());
                if !dialog_confirmed(self.query(22,&[])?) {return Ok(());}
                if let Some((relic,cost))=pending {
                    if let Ok(mut s)=ENDING_SHRINE_SNAP.lock() {
                        if !s.relics.contains(&relic) {s.relics.push(relic);}
                    }
                    if let Ok(mut req)=ENDING_RELIC_REQUEST.lock() {*req=Some((relic,cost));}
                    self.dialog(super::custom_event_ui::ENDING_SHRINE_GRANTED)?;
                }
            },
            5 => self.state=6,
            6 => if self.query(25,&[23])? == 0 {self.state=0;},
            7 => self.state=8,
            8 => {
                if self.query(59,&[self.menu_kind,0])?==0 && self.query(58,&[0])?==0 {
                    if self.service==2&&self.menu_kind==6 {
                        sync_inventory_before_menu_close(false,true);
                        SELL_MENU_OPEN.store(false,Ordering::Release);
                    }
                    if self.menu_kind==super::fool_memory::MENU_KIND && super::fool_memory::active() {
                        if let Ok(player)=unsafe {eldenring::cs::PlayerIns::local_player_mut()} {
                            if let Some(next)=super::fool_memory::finish(unsafe {player.player_game_data.as_mut()}) {
                                if let Ok(mut req)=FOOL_LOADOUT_SAVE_REQUEST.lock() {*req=Some(next);}
                            }
                        } else {
                            super::fool_memory::cancel();
                        }
                    }
                    OWNED_MENU_OPEN.store(false,Ordering::Release);
                    self.spirit_session=None;self.state=0;
                } else if self.menu_kind==super::fool_memory::MENU_KIND && super::fool_memory::active() {
                    if let Ok(player)=unsafe {eldenring::cs::PlayerIns::local_player_mut()} {
                        super::fool_memory::refresh(unsafe {player.player_game_data.as_mut()});
                    }
                } else if let Some(session)=self.spirit_session.as_mut()
                    && let Ok(player)=(unsafe {eldenring::cs::PlayerIns::local_player()}) {
                    session.refresh(unsafe {player.player_game_data.as_ref()});
                }
            },
            9 => if self.query(58,&[0])?==0 {
                if !dialog_confirmed(self.query(22,&[])?) {self.state=0;return Ok(());}
                if self.query(47,&[3,super::rebirth::TEAR,2,0,0])?==0 {return self.dialog(22001002);}
                self.event(113,&[])?;
                self.event(35,&[])?;
                self.state=10;
            },
            10 => self.state=11,
            11 => if self.query(59,&[19,0])?==0&&self.query(58,&[0])?==0 {
                if self.query(28,&[2])?==1 {self.state=12;}else{return self.dialog(22001001);}
            },
            12 => {
                self.event(52,&[3,super::rebirth::TEAR,-1])?;
                super::log("Rebirth completed: consumed one larval tear");
                self.state=0;
            },
            13 => if self.query(58,&[0])?==0 {
                if !dialog_confirmed(self.query(22,&[])?) {self.flask_upgrade=None;self.state=0;return Ok(());}
                if self.query(47,&[3,erdtree_tower::elite::TEAR as i32,2,0,0])?==0 {self.flask_upgrade=None;return self.dialog(9500048);}
                let player=unsafe {eldenring::cs::PlayerIns::local_player()}.map_err(|_|"角色未加载")?;
                let Ok(plan)=super::flasks::restoration_upgrade(unsafe {player.player_game_data.as_ref()}) else {self.flask_upgrade=None;return self.dialog(9500070);};
                self.flask_upgrade=Some(plan);
                self.state=14;
            },
            14 => {
                let plan=self.flask_upgrade.ok_or("圣杯瓶强化事务丢失")?;
                let player=unsafe {eldenring::cs::PlayerIns::local_player_mut()}.map_err(|_|"角色未加载")?;
                super::flasks::apply_restoration_upgrade(unsafe {player.player_game_data.as_mut()},plan.flasks)?;
                self.event(52,&[3,erdtree_tower::elite::TEAR as i32,-(plan.cost as i32)])?;
                super::log(format!("Sacred tear batch upgrade: consumed={}",plan.cost));
                self.flask_upgrade=None;self.dialog(9500049)?;
            },
            _ => unreachable!(),
        }
        Ok(())
    }
}
/// 营地铁匠交互按钮（ActionButtonParam 9500001）：原表写了 6m 半径 + 180° 全向，
/// 会盖过 5m 外的综合服务 NPC；运行时收紧到 2.2m 半径、面向 90°（与普通 NPC 6000 一致，无需重打 regulation.bin）。
const SMITH_TALK_RADIUS: f32 = 2.2;
const SMITH_TALK_ALLOW_ANGLE: i32 = 90;
fn tighten_smith_talk_range() {
    let Ok(params) = (unsafe { eldenring::cs::SoloParamRepository::instance_mut() }) else {
        return;
    };
    if let Some(row) = params.get_mut::<eldenring::cs::ActionButtonParam>(9500001) {
        if (row.radius() - SMITH_TALK_RADIUS).abs() > 0.01 || row.allow_angle() != SMITH_TALK_ALLOW_ANGLE {
            super::log(format!(
                "CAMP_SMITH action button 9500001 tightened: radius {:.2}->{:.2}, allow_angle {}->{}",
                row.radius(),
                SMITH_TALK_RADIUS,
                row.allow_angle(),
                SMITH_TALK_ALLOW_ANGLE
            ));
            row.set_radius(SMITH_TALK_RADIUS);
            row.set_angle(180);
            row.set_allow_angle(SMITH_TALK_ALLOW_ANGLE);
        }
    }
}
fn smith_uses_allowance(choice:i32)->bool {matches!(choice,1|2)}
fn dialog_confirmed(result:i32)->bool {result==1}
// ER uses GR_Dialogues text IDs for the left/right labels: 1=OK, 2=Cancel.
fn confirmation_dialog(text:i32)->[i32;5] {[8,text,1,2,2]}
fn confirmed_scaling(state:u8,result:i32)->Option<u8>{
    if !dialog_confirmed(result){return None;}
    match state {29=>Some(0),30=>Some(1),_=>None}
}
fn smith_menu(choice:i32)->Option<(i32,Vec<i32>,i32)> {
    match choice {
        1=>Some((24,vec![0],9)),
        _=>None,
    }
}
/// HansFix：梅琳娜菜单的储物箱选项（文本在 menu_dlc02 第 33 张表，scene-builder/DeadEyeAssets.cs EventTexts）
const STORAGE_CHOICE:i32=10;
/// 训练场里的综合服务：打开训练场面板
const TRAINING_CHOICE:i32=12;
const STORAGE_OPTION:i32=9500122;
fn attendant_menu(choice:i32)->Option<(i32,Vec<i32>,i32)> {
    match choice {2=>Some((48,vec![],7)),3=>Some((28,vec![-1,-1],11)),6=>Some((130,vec![],21)),
        // HansFix 储物箱：原版赐福用 c1_30 OpenRepository()，菜单类别 3（CheckSpecificPersonMenuIsOpen(3,0)）
        STORAGE_CHOICE=>Some((30,vec![],3)),_=>None}
}
pub fn flag(id: u32) -> Result<bool, String> {
    Ok(unsafe { CSEventFlagMan::instance() }.map_err(|_| "原生事件系统未加载")?.virtual_memory_flag.get_flag(id))
}
#[cfg(test)]
mod tests {
    #[test]fn dance_menu_requires_confirmation_and_is_single_use(){
        let menu=super::EventMenu{dance:true,..Default::default()};
        for choice in 1..=2 {
            assert_eq!(menu.confirmed(Some(choice),1),Some(super::EventRequest::Dance((choice-1) as usize)));
            assert_eq!(menu.confirmed(Some(choice),0),None);
            assert_eq!(super::EventMenu{used:true,..menu}.request(choice),None);
            assert_eq!(super::EventMenu{busy:true,..menu}.request(choice),None);
        }
        assert_eq!(menu.request(99),None);
    }
    #[test]fn mausoleum_offer_has_only_go_or_800_and_requires_confirmation(){
        use erdtree_tower::regional_events::Trial;
        let menu=super::EventMenu{mausoleum_offer:true,trial:true,..Default::default()};
        for (choice,expected) in [(1,Trial::Mausoleum),(2,Trial::Skip)] {
            assert_eq!(menu.confirmed(Some(choice),1),Some(super::EventRequest::Trial(expected)));
            assert_eq!(menu.confirmed(Some(choice),0),None);
            assert_eq!(super::EventMenu{used:true,..menu}.request(choice),None);
            assert_eq!(super::EventMenu{busy:true,..menu}.request(choice),None);
        }
        for choice in [0,3,4,99]{assert_eq!(menu.request(choice),None);}
    }
    #[test]
    fn gamble_menus_confirm_each_option_and_close_once_used() {
        use super::{EventMenu,EventRequest,GAMBLE_CONFIRM};
        for gamble in 0..3u8 {
            let menu=EventMenu{gamble:Some(gamble),..Default::default()};
            for choice in 1..=2 {
                assert_eq!(menu.request(choice),Some(EventRequest::Gamble((choice-1) as usize)));
                assert_eq!(menu.confirmation(choice),Some(GAMBLE_CONFIRM+i32::from(gamble)*2+choice-1));
                assert_eq!(EventMenu{used:true,..menu}.request(choice),None);
                assert_eq!(EventMenu{busy:true,..menu}.confirmation(choice),None);
            }
            assert_eq!(menu.request(99),None);assert_eq!(menu.request(3),None);
        }
    }
    #[test]
    fn trial_confirmations_require_acceptance_and_recheck_availability() {
        let menu=super::EventMenu{trial:true,..Default::default()};
        for (choice,text) in (1..=5).zip([9500118,9500119,9500120,9500214,9500121]) {
            assert_eq!(menu.confirmation(choice),Some(text));
            assert_eq!(menu.confirmed(Some(choice),1),menu.request(choice));
            for answer in [-1,0,2,3]{assert_eq!(menu.confirmed(Some(choice),answer),None);}
            assert_eq!(super::EventMenu{busy:true,..menu}.confirmed(Some(choice),1),None);
            assert_eq!(super::EventMenu{used:true,..menu}.confirmed(Some(choice),1),None);
        }
        assert_eq!(menu.confirmed(None,1),None);
        assert_eq!(menu.confirmation(99),None);
        assert_eq!(super::EventMenu{descent:true,..Default::default()}.confirmation(1),Some(9500118));
        assert_eq!(super::EventMenu{stormveil:true,chariot:true,..Default::default()}.confirmation(1),Some(9500120));
    }
    #[test]
    fn event_dialog_requests_are_local_and_respect_current_progress() {
        let roads=EventMenu{trial:true,..Default::default()};
        for (id,route,text) in [(4,erdtree_tower::regional_events::Trial::HereticalRise,9500214),(5,erdtree_tower::regional_events::Trial::Skip,9500121)] {
            assert_eq!(roads.request(id),Some(EventRequest::Trial(route)));
            assert_eq!(roads.confirmation(id),Some(text));
            assert_eq!(roads.confirmed(Some(id),0),None);
            assert_eq!(EventMenu{busy:true,..roads}.request(id),None);
            assert_eq!(EventMenu{used:true,..roads}.request(id),None);
        }
        use super::{EventMenu,EventRequest};
        let trial=EventMenu{trial:true,..Default::default()};
        use erdtree_tower::regional_events::Trial;
        for (i,choice) in [Trial::Descent,Trial::Stormveil,Trial::Chariot,Trial::HereticalRise,Trial::Skip].into_iter().enumerate() {
            assert_eq!(trial.request(i as i32+1),Some(EventRequest::Trial(choice)));
            assert_eq!(EventMenu{busy:true,..trial}.request(i as i32+1),None);
        }
        for i in [-1,0,6,51,52,99] {assert_eq!(trial.request(i),None);}
        let altar=EventMenu{altar:true,..Default::default()};
        let storm=EventMenu{stormveil:true,..Default::default()};
        assert_eq!(storm.request(1),Some(EventRequest::Stormveil(true)));
        assert_eq!(storm.request(2),Some(EventRequest::Stormveil(false)));
        assert_eq!(storm.request(99),None);
        assert_eq!(EventMenu{used:true,..storm}.request(1),None);
        assert_eq!(EventMenu{busy:true,..storm}.request(2),None);
        let descent=EventMenu{descent:true,..Default::default()};
        assert_eq!(descent.request(1),Some(EventRequest::Descent));
        for choice in [0,2,99] {assert_eq!(descent.request(choice),None);}
        assert_eq!(EventMenu{busy:true,..descent}.request(1),None);
        assert_eq!(EventMenu{used:true,..descent}.request(1),None);
        let spring=EventMenu{recovery:true,..Default::default()};
        assert_eq!(spring.request(1),Some(EventRequest::Recovery(0)));
        assert_eq!(spring.request(2),Some(EventRequest::Recovery(1)));
        assert_eq!(spring.request(3),Some(EventRequest::Recovery(2)));assert_eq!(spring.request(99),None);
        assert_eq!(EventMenu{used:true,..spring}.request(1),None);
        assert_eq!(EventMenu{busy:true,..spring}.request(2),None);
        assert_eq!(altar.request(1),Some(EventRequest::Altar(0)));
        assert_eq!(altar.request(3),Some(EventRequest::Altar(2)));
        assert_eq!(altar.request(99),None);
        assert_eq!(EventMenu{used:true,..altar}.request(1),None);
        assert_eq!(EventMenu{busy:true,..altar}.request(1),None);
        let scarabs=EventMenu{scarabs:true,ready:true,..Default::default()};
        assert_eq!(scarabs.request(1),Some(EventRequest::Scarabs));
        assert_eq!(EventMenu{attempts:3,..scarabs}.request(1),None);
        assert_eq!(EventMenu{ready:false,..scarabs}.request(1),None);
        assert_eq!(EventMenu{busy:true,..scarabs}.request(1),None);
    }
    #[test]
    fn camp_requests_and_allowances_are_personal() {
        let mut host=super::CampInteraction::default();
        let mut guest=super::CampInteraction::default();
        assert!(host.request(1));
        assert!(!host.request(2));
        assert_eq!(guest.pending,None);
        assert_eq!(host.pending.take(),Some(1));
        host.used=true;
        assert!(!host.request(2));
        assert!(guest.request(2));
        assert_eq!(guest.pending.take(),Some(2));
        assert!(!guest.request(99));
        assert!(guest.request(1));
    }
    #[test]
    fn battlemage_only_applies_the_confirmed_stat() {
        for (state,stat) in [(29,0),(30,1)] {
            assert_eq!(super::confirmed_scaling(state,1),Some(stat));
            for result in [-1,0,2,3]{assert_eq!(super::confirmed_scaling(state,result),None);}
        }
    }
    #[test]
    fn only_left_confirm_button_accepts_consumable_services() {
        for text in [9500047,22001000,9500113,9500109] {
            assert_eq!(super::confirmation_dialog(text),[8,text,1,2,2]);
        }
        for result in [-1,0,2,3] {assert!(!super::dialog_confirmed(result));}
        assert!(super::dialog_confirmed(1));
    }
    #[test]
    fn smith_services_remain_free_after_upgrade_and_use_verified_native_menus() {
        assert_eq!(super::smith_menu(1),Some((24,vec![0],9)));
        assert_eq!(super::smith_menu(2),None);
        assert_eq!(super::smith_menu(3),None,"Ashes of War are only offered by the attendant");
        assert_eq!(super::smith_menu(4),None);
        assert_eq!(super::attendant_menu(2),Some((48,vec![],7)));
        assert_eq!(super::attendant_menu(3),Some((28,vec![-1,-1],11)));
        assert_eq!(super::attendant_menu(6),Some((130,vec![],21)));
        assert_eq!(super::attendant_menu(super::STORAGE_CHOICE),Some((30,vec![],3)));
        assert!(super::smith_uses_allowance(1));assert!(super::smith_uses_allowance(2));
        assert!(!super::smith_uses_allowance(3));assert!(!super::smith_uses_allowance(4));
    }
    #[test]
    fn melina_ember_remove_menu_paginates_and_picks_selected_ember() {
        use erdtree_tower::embers::Ember;
        let mut menu=super::EmberRemoveMenu::default();
        assert!(!menu.open(Vec::new()));
        let held:Vec<_>=Ember::ALL.iter().copied().take(8).collect();
        assert!(menu.open(held.clone()));
        let p0=menu.page_rows();
        assert_eq!(p0.len(),8); // 6 embers + Next + Leave
        assert_eq!(p0[6].0,super::EMBER_REMOVE_NEXT);
        assert_eq!(menu.pick(2),Some(held[1]));
        menu.page=1;
        let p1=menu.page_rows();
        assert_eq!(p1.len(),4); // 2 embers + Prev + Leave
        assert_eq!(p1[2].0,super::EMBER_REMOVE_PREV);
        assert_eq!(menu.pick(2),Some(held[7]));
        assert_eq!(menu.pick(3),None);
    }
    #[test]
    fn melina_fool_loadout_menu_lists_four_slots_and_paginates_all_forms() {
        let mut menu=super::FoolLoadoutMenu::default();
        menu.open_slots();
        let slots=menu.slot_rows();
        assert_eq!(slots.len(),super::super::possess::LOADOUT_SLOTS+1);
        menu.open_pick(1);
        assert!(menu.forms.len()>=14);
        let p0=menu.pick_rows();
        assert_eq!(p0[6].0,super::FOOL_PICK_NEXT);
        assert_eq!(p0.last().unwrap().0,super::FOOL_PICK_BACK);
        assert_eq!(menu.pick(1),Some(menu.forms[0]));
        menu.page=1;
        let p1=menu.pick_rows();
        assert!(p1.iter().any(|&(c,_)|c==super::FOOL_PICK_PREV));
        assert_eq!(menu.pick(1),Some(menu.forms[super::FOOL_PICK_PER_PAGE]));
    }
}
pub fn set_flag(id: u32, enabled: bool) -> Result<(), String> {
    unsafe { CSEventFlagMan::instance_mut() }.map_err(|_| "原生事件系统未加载")?.virtual_memory_flag.set_flag(id, enabled);
    Ok(())
}
