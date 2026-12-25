// 训练场面板：左边挑对手 / 武器 / 余烬，右边看当前对手、强度、上一场成绩并开战。整个训练场只有这一个界面，不走游戏原生菜单。
// 只读写 training::Session；真正的发放、传送、开战由游戏线程处理（runtime.rs 的 training_tick）。
// 样式与旅程档案同一套（archive_style），1600×900 画布。
use std::sync::{LazyLock,Mutex};
use erdtree_tower::{contracts,embers::Ember,options::Hotkey,rewards::ItemKind,training::{FAMILIES,Report,Strength},weapon_training as types};
use hudhook::imgui::{Condition,ImColor32,Key,TextureId,Ui,WindowFlags};
use crate::{archive_style::{self as style,DIM,GOLD,MUTED,RED,Tone,WHITE},law_ui::{ornament,panel},pad::{self,Input,Pad},
    training::{self,Control,RUNES,Session,Stage,Supply}};

const GREEN:[f32;4]=[0.62,0.80,0.52,1.0];
const START:Input=Input::new(Pad::X,"Space");
const STRENGTH:Input=Input::new(Pad::Y,"R");
/// 误触保护：打开后这么久才接受按键（秒）
const GUARD:f64=0.35;
/// 「离开」要在这么久内按第二次（秒）
const CONFIRM_LEAVE:f64=4.0;
const TABS:[&str;7]=["对手","武器","护符","法术","骨灰","道具","余烬"];
const TAB_COUNT:usize=TABS.len();
const ACTS:[&str;4]=["全部","第 1 幕","第 2 幕","第 3 幕"];
const TIERS:[&str;5]=["全部","弱怪","强敌","精英","首领"];
const COLS:usize=3;
/// 左侧面板与格子（1600×900 画布）
const LEFT:[f32;4]=[56.0,112.0,1064.0,826.0];
const RIGHT:[f32;4]=[1084.0,112.0,1544.0,826.0];
/// 一格的宽、列距；行距按剩余高度均分，至少 MIN_ROW
const CELL_W:f32=314.0;const COL_STEP:f32=324.0;const MIN_ROW:f32=64.0;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Focus {Chips(usize,usize),Grid,Side(usize)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Act {Act(u8),Tier(usize),Family(usize),Kind(u8),Sub(u8),Expansion(bool),Held(bool),Level(i32),SpiritLevel(u8),Runes,Stone}
struct Chip {label:String,on:bool,act:Act}
/// 列表内容由这些决定；没变就不重新筛选
type Key4=(usize,(u8,usize),(usize,u8),(u8,bool),bool,String,usize);
struct Panel {
    tab:usize,act:u8,tier:usize,family:usize,kind:u8,sub:u8,expansion:bool,held:bool,query:[String;TAB_COUNT],
    focus:Focus,cursor:[usize;TAB_COUNT],menu:usize,
    /// 上一帧在搜索框里打字：这时的按键都归输入框
    typing:bool,leave:Option<f64>,opened:Option<f64>,
    cache:Option<(Key4,Vec<usize>)>,
    note:Option<((usize,Strength),Option<(usize,f32,f32,Vec<&'static str>)>)>,
}
static PANEL:Mutex<Panel>=Mutex::new(Panel{tab:0,act:0,tier:0,family:0,kind:0,sub:0,expansion:false,held:false,query:[String::new(),String::new(),String::new(),String::new(),String::new(),String::new(),String::new()],
    focus:Focus::Grid,cursor:[0;TAB_COUNT],menu:0,typing:false,leave:None,opened:None,cache:None,note:None});

/// 每次打开时调用：筛选保留，入场动画与二次确认重来；离开训练场后筛选也清掉
pub fn opened(fresh:bool) {
    let mut p=PANEL.lock().unwrap_or_else(|p|p.into_inner());
    p.opened=None;p.leave=None;p.typing=false;p.menu=0;
    if fresh {p.tab=0;p.act=0;p.tier=0;p.family=0;p.kind=0;p.sub=0;p.expansion=false;p.held=false;p.query=Default::default();p.focus=Focus::Grid;p.cursor=[0;TAB_COUNT];p.cache=None;p.note=None;}
}
/// 名称的搜索键：中文原名、英文、全拼、首字母
struct Keys {name:String,english:String,full:String,initials:String}
impl Keys {
    fn new(name:&str)->Self {
        let (full,initials)=crate::reward_ui::pinyin_keys(name);
        Self{name:squash(name),english:squash(&erdtree_tower::localization::translate_en(name)),full,initials}
    }
    fn hit(&self,query:&str)->bool {query.is_empty()||[&self.name,&self.english,&self.full,&self.initials].iter().any(|t|t.contains(query))}
}
fn squash(text:&str)->String {text.chars().filter(|c|!c.is_whitespace()).flat_map(char::to_lowercase).collect()}
static FOE_KEYS:LazyLock<Vec<Keys>>=LazyLock::new(||training::opponents().iter().map(|e|Keys::new(&e.name)).collect());
static WEAPON_KEYS:LazyLock<Vec<Keys>>=LazyLock::new(||training::weapons().iter().map(|i|Keys::new(i.name)).collect());
static TALISMAN_KEYS:LazyLock<Vec<Keys>>=LazyLock::new(||training::talismans().iter().map(|i|Keys::new(i.name)).collect());
static SPELL_KEYS:LazyLock<Vec<Keys>>=LazyLock::new(||training::spells().iter().map(|i|Keys::new(i.name)).collect());
static SPIRIT_KEYS:LazyLock<Vec<Keys>>=LazyLock::new(||training::spirits().iter().map(|i|Keys::new(i.name)).collect());
static GOOD_KEYS:LazyLock<Vec<Keys>>=LazyLock::new(||training::goods().iter().map(|i|Keys::new(i.name)).collect());
static EMBER_KEYS:LazyLock<Vec<Keys>>=LazyLock::new(||embers().iter().map(|e|Keys::new(e.name())).collect());
fn embers()->&'static [Ember] {
    static LIST:LazyLock<Vec<Ember>>=LazyLock::new(||Ember::ALL.into_iter().filter(|e|!e.retired()).collect());
    &LIST
}
impl Panel {
    fn list(&mut self,session:&Session)->Vec<usize> {
        let held=if self.tab==6&&self.held {session.base.embers.len()}else{0};
        let key:Key4=(self.tab,(self.act,self.tier),(self.family,self.kind),(self.sub,self.expansion),self.held,squash(&self.query[self.tab]),held);
        if let Some((old,list))=&self.cache&&*old==key {return list.clone();}
        let query=key.5.as_str();
        let list:Vec<usize>=match self.tab {
            0=>training::opponents().iter().enumerate().filter(|(i,e)|(self.act==0||e.act==self.act)&&(self.tier==0||e.tier==self.tier)
                &&(!self.expansion||e.expansion)&&(!e.dlc||erdtree_tower::dlc::enemies_allowed())&&FOE_KEYS[*i].hit(query)).map(|(i,_)|i).collect(),
            1=>training::weapons().iter().enumerate().filter(|(i,item)| {
                let kind=types::kind(item.id);
                let family=self.family==0||FAMILIES[self.family-1].1.iter().any(|k|u32::from(*k)==kind);
                family&&(self.kind==0||kind==u32::from(self.kind))&&(!self.expansion||training::is_imported_item(item.id))
                    &&erdtree_tower::dlc::item_allowed(item.id)&&WEAPON_KEYS[*i].hit(query)
            }).map(|(i,_)|i).collect(),
            2=>training::talismans().iter().enumerate().filter(|(i,item)|(!self.expansion||training::is_imported_item(item.id))
                &&erdtree_tower::dlc::item_allowed(item.id)&&TALISMAN_KEYS[*i].hit(query)).map(|(i,_)|i).collect(),
            3=>training::spells().iter().enumerate().filter(|(i,item)| {
                let sub_ok=match self.sub {1=>item.kind==ItemKind::Sorcery,2=>item.kind==ItemKind::Incantation,_=>true};
                sub_ok&&(!self.expansion||training::is_imported_item(item.id))
                    &&erdtree_tower::dlc::item_allowed(item.id)&&SPELL_KEYS[*i].hit(query)
            }).map(|(i,_)|i).collect(),
            4=>training::spirits().iter().enumerate().filter(|(i,item)|(!self.expansion||training::is_imported_item(item.id))
                &&erdtree_tower::dlc::item_allowed(item.id)&&SPIRIT_KEYS[*i].hit(query)).map(|(i,_)|i).collect(),
            5=>training::goods().iter().enumerate().filter(|(i,item)| {
                let sub_ok=match self.sub {1=>item.kind==ItemKind::Crystal,2=>item.kind==ItemKind::Tool,3=>item.kind==ItemKind::Consumable,_=>true};
                sub_ok&&(!self.expansion||training::is_imported_item(item.id))
                    &&erdtree_tower::dlc::item_allowed(item.id)&&GOOD_KEYS[*i].hit(query)
            }).map(|(i,_)|i).collect(),
            _=>embers().iter().enumerate().filter(|(i,e)|(!self.held||session.base.embers.contains(e))&&EMBER_KEYS[*i].hit(query)).map(|(i,_)|i).collect(),
        };
        self.cache=Some((key,list.clone()));list
    }
    /// 筛选与操作按钮，一行一组
    fn chips(&self,session:&Session)->Vec<Vec<Chip>> {
        let chip=|label:&str,on:bool,act:Act|Chip{label:label.into(),on,act};
        let has_imported=|items:&[&erdtree_tower::rewards::Item]|items.iter().any(|i|training::is_imported_item(i.id));
        match self.tab {
            0=>{
                let mut row:Vec<Chip>=ACTS.iter().enumerate().map(|(i,l)|chip(l,usize::from(self.act)==i,Act::Act(i as u8)))
                    .chain(TIERS.iter().enumerate().map(|(i,l)|chip(l,self.tier==i,Act::Tier(i)))).collect();
                if training::has_expansion_opponents() {
                    row.push(chip("仅拓展包",self.expansion,Act::Expansion(!self.expansion)));
                }
                vec![row]
            },
            1=>{
                let mut r0:Vec<Chip>=std::iter::once(chip("全部",self.family==0,Act::Family(0)))
                    .chain(FAMILIES.iter().enumerate().map(|(i,(l,_))|chip(l,self.family==i+1,Act::Family(i+1)))).collect();
                if has_imported(training::weapons()) {
                    r0.push(chip("仅拓展包",self.expansion,Act::Expansion(!self.expansion)));
                }
                let mut rows=vec![r0];
                if self.family>0 {
                    rows.push(std::iter::once(chip("全部",self.kind==0,Act::Kind(0))).chain(FAMILIES[self.family-1].1.iter()
                        .filter_map(|k|types::TYPES.iter().find(|(id,_)|id==k)).map(|(k,l)|chip(l,self.kind==*k,Act::Kind(*k)))).collect());
                }
                rows.push(vec![chip("－",false,Act::Level(-5)),chip("＋",false,Act::Level(5)),chip(&format!("卢恩 +{RUNES}"),false,Act::Runes),chip("强化石 ×1",false,Act::Stone)]);
                rows
            },
            2=>{
                let mut row=vec![chip("全部",!self.expansion,Act::Expansion(false))];
                if has_imported(training::talismans()) {row.push(chip("仅拓展包",self.expansion,Act::Expansion(true)));}
                vec![row]
            },
            3=>{
                let mut row=vec![chip("全部",self.sub==0,Act::Sub(0)),chip("魔法",self.sub==1,Act::Sub(1)),chip("祷告",self.sub==2,Act::Sub(2))];
                if has_imported(training::spells()) {row.push(chip("仅拓展包",self.expansion,Act::Expansion(!self.expansion)));}
                vec![row]
            },
            4=>{
                let mut row=vec![chip("+0",session.spirit_level==0,Act::SpiritLevel(0)),chip("+10",session.spirit_level==10,Act::SpiritLevel(10)),chip("+39",session.spirit_level==39,Act::SpiritLevel(39))];
                if has_imported(training::spirits()) {row.push(chip("仅拓展包",self.expansion,Act::Expansion(!self.expansion)));}
                vec![row]
            },
            5=>{
                let mut row=vec![chip("全部",self.sub==0,Act::Sub(0)),chip("结晶露滴",self.sub==1,Act::Sub(1)),chip("砥石刀",self.sub==2,Act::Sub(2)),chip("消耗品",self.sub==3,Act::Sub(3))];
                if has_imported(training::goods()) {row.push(chip("仅拓展包",self.expansion,Act::Expansion(!self.expansion)));}
                vec![row]
            },
            _=>vec![vec![chip("全部",!self.held,Act::Held(false)),chip(&format!("已携带 {}",session.base.embers.len()),self.held,Act::Held(true))]],
        }
    }
    fn run(&mut self,act:Act,session:&mut Session) {
        match act {
            Act::Act(a)=>self.act=a,Act::Tier(t)=>self.tier=t,Act::Held(h)=>self.held=h,
            Act::Family(f)=>{if self.family!=f {self.family=f;self.kind=0;}},Act::Kind(k)=>self.kind=k,
            Act::Sub(s)=>self.sub=s,Act::Expansion(on)=>self.expansion=on,
            Act::Level(step)=>{session.level=level_step(session.level,step);return;},
            Act::SpiritLevel(lv)=>{session.spirit_level=lv;return;},
            Act::Runes=>{session.request(Supply::Runes);return;},Act::Stone=>{session.request(Supply::Stone);return;},
        }
        self.cursor[self.tab]=0;
    }
    /// 选中一格：对手换成它（已经选中的再按一次直接开战）；装备/物品领取；余烬带上或取下
    fn choose(&mut self,index:usize,session:&mut Session)->Option<Control> {
        match self.tab {
            0=>{if session.target_index()==Some(index) {return Some(Control::Start);}session.choose(index);},
            1=>if let Some(item)=training::weapons().get(index) {session.request(Supply::Weapon(item.id,session.level));},
            2=>if let Some(item)=training::talismans().get(index) {session.request(Supply::Item(item.id));},
            3=>if let Some(item)=training::spells().get(index) {session.request(Supply::Item(item.id));},
            4=>if let Some(item)=training::spirits().get(index) {session.request(Supply::Spirit(item.id,session.spirit_level));},
            5=>if let Some(item)=training::goods().get(index) {session.request(Supply::Item(item.id));},
            _=>if let Some(ember)=embers().get(index) {session.toggle(*ember);},
        }
        None
    }
}
/// 强化等级每次加减 5，0 与最高级为两端（+95 再加到 +99）
fn level_step(level:u8,step:i32)->u8 {
    let max=i32::from(contracts::NORMAL_MAX);let now=i32::from(level);
    let next=if step>0 {now/5*5+step}else if now%5!=0 {now/5*5}else{now+step};
    next.clamp(0,max) as u8
}
/// 「3 分 24 秒」；一分钟以内带一位小数
fn time_text(seconds:f32)->String {if seconds<60.0 {format!("{seconds:.1} 秒")}else{let s=seconds.round() as u32;format!("{} 分 {} 秒",s/60,s%60)}}
fn grouped(n:u64)->String {
    let digits=n.to_string();let mut out=String::new();
    for (i,c) in digits.chars().enumerate() {if i>0&&(digits.len()-i)%3==0 {out.push(',');}out.push(c);}
    out
}

/// 画一帧；返回 true 表示关闭面板
pub fn draw(ui:&Ui,icon:&mut dyn FnMut(u32)->Option<TextureId>)->bool {
    let mut state=training::lock();let Some(session)=state.as_mut() else{return true;};
    let mut p=PANEL.lock().unwrap_or_else(|p|p.into_inner());
    let now=ui.time();
    let opened=*p.opened.get_or_insert_with(||{crate::sfx::play("open");now});
    let ready=now-opened>=GUARD;
    if p.leave.is_some_and(|at|now-at>CONFIRM_LEAVE) {p.leave=None;}
    if session.message.as_ref().is_some_and(|(_,_,at)|at.elapsed().as_secs()>=8) {session.message=None;}
    let size=ui.io().display_size;
    let background=ui.get_background_draw_list();
    let control=if matches!(session.stage,Stage::Fight|Stage::Away) {
        background.add_rect([0.0,0.0],size,ImColor32::from_rgba(8,8,7,150)).filled(true).build();drop(background);
        pause(ui,&mut p,session,ready)
    }else{
        crate::oath_art::background(&background,size);background.add_rect([0.0,0.0],size,ImColor32::from_rgba(13,13,12,165)).filled(true).build();drop(background);
        full(ui,&mut p,session,icon,ready)
    };
    match control {
        Some(Pick::Close)=>{crate::sfx::play("close");true},
        Some(Pick::Do(Control::Leave))=>{
            // 离开会清掉配装：按两次才算
            if p.leave.take().is_none() {p.leave=Some(now);crate::sfx::play("hover");return false;}
            crate::sfx::play("confirm");session.control(Control::Leave);true
        },
        Some(Pick::Do(control))=>{
            if session.stage!=Stage::Fight&&let Err(error)=session.fight() {session.say(error,true);return false;}
            crate::sfx::play("confirm");session.control(control);true
        },
        None=>false,
    }
}
enum Pick {Close,Do(Control)}

struct Page<'a> {ui:&'a Ui,s:f32,ox:f32,oy:f32}
impl<'a> Page<'a> {
    fn new(ui:&'a Ui)->Self {let size=ui.io().display_size;let s=(size[0]/1600.0).min(size[1]/900.0);Self{ui,s,ox:(size[0]-1600.0*s)*0.5,oy:(size[1]-900.0*s)*0.5}}
    fn p(&self,x:f32,y:f32)->[f32;2] {[self.ox+x*self.s,self.oy+y*self.s]}
    /// 22 像素及以上用标题宋体，其余用正文宋体；放不下时缩小字号，最多缩到 62%。返回画出的宽度
    #[allow(clippy::too_many_arguments)]
    /// 正文别用 13、14、15.5、18 号：1080p 下连字符只有不到 1 像素高，这几个字号会整个漏掉（「-50%」变成「 50%」）
    fn text(&self,x:f32,y:f32,value:&str,color:[f32;4],px:f32,align:f32,width:f32)->f32 {
        let (ui,s)=(self.ui,self.s);let value=crate::i18n::t(value);
        let _font=(px>=22.0).then(crate::fancy_text::title_font).flatten().map(|f|ui.push_font(f));let base=if _font.is_some(){32.0}else{20.0};
        ui.set_window_font_scale(px/base*s);let w=ui.calc_text_size(&value)[0]/s;
        let k=if w>width {(width/w).max(0.62)}else{1.0};
        ui.set_window_font_scale(px*k/base*s);let w=ui.calc_text_size(&value)[0];
        ui.set_cursor_screen_pos([self.ox+x*s-w*align,self.oy+(y+px*(1.0-k)*0.6)*s]);ui.text_colored(color,&value);
        w/s
    }
    fn wrap(&self,x:f32,y:f32,right:f32,value:&str,color:[f32;4],px:f32)->f32 {
        (crate::run_screen::wrapped(self.ui,self.p(x,y),self.ox+right*self.s,value,color,px/20.0*self.s)-self.oy)/self.s
    }
    fn width(&self,value:&str,px:f32)->f32 {self.ui.set_window_font_scale(px/20.0*self.s);self.ui.calc_text_size(crate::i18n::t(value))[0]/self.s}
    /// 筛选用的小按钮；focus 为手柄 / 键盘光标
    fn chip(&self,id:&str,label:&str,min:[f32;2],max:[f32;2],on:bool,focus:bool,enabled:bool)->bool {
        let (ui,s)=(self.ui,self.s);let (a,b)=(self.p(min[0],min[1]),self.p(max[0],max[1]));
        ui.set_cursor_screen_pos(a);let clicked=ui.invisible_button(id,[b[0]-a[0],b[1]-a[1]])&&enabled;let hover=ui.is_item_hovered()&&enabled;
        let draw=ui.get_window_draw_list();
        draw.add_rect(a,b,if on{ImColor32::from_rgba(74,58,31,240)}else if hover{ImColor32::from_rgba(44,38,28,235)}else{ImColor32::from_rgba(20,18,15,225)}).filled(true).build();
        draw.add_rect(a,b,style::rgba(GOLD,if focus{1.0}else if on{0.8}else if hover{0.5}else{0.22})).thickness(if focus{2.0*s}else{s}).build();
        drop(draw);
        let mid=[(min[0]+max[0])*0.5,(min[1]+max[1])*0.5];
        self.text(mid[0],mid[1]-12.0,label,if !enabled{DIM}else if on||focus{GOLD}else if hover{WHITE}else{MUTED},17.0,0.5,max[0]-min[0]-10.0);
        clicked
    }
}

/// 战斗中（或正在切换场地）打开：只给三件事，不挡住画面太多
fn pause(ui:&Ui,p:&mut Panel,session:&Session,ready:bool)->Option<Pick> {
    let page=Page::new(ui);let s=page.s;let away=session.stage==Stage::Away;
    let pressed=|keys:&[Key]|ready&&keys.iter().any(|k|ui.is_key_pressed_no_repeat(*k));
    if pressed(&[Key::Escape,Key::GamepadFaceRight])||ready&&crate::options::pressed(ui,Hotkey::Map) {return Some(Pick::Close);}
    if pressed(&[Key::UpArrow,Key::GamepadDpadUp]) {p.menu=(p.menu+2)%3;crate::sfx::play("hover");}
    if pressed(&[Key::DownArrow,Key::GamepadDpadDown]) {p.menu=(p.menu+1)%3;crate::sfx::play("hover");}
    let mut picked=pressed(&[Key::Enter,Key::KeypadEnter,Key::GamepadFaceDown]).then_some(p.menu);
    let leave=if p.leave.is_some(){"再按一次确认离开"}else{"离开训练场"};
    window(ui,|| {
        let (left,top,right,bottom)=(560.0,230.0,1040.0,640.0);
        panel(&ui.get_window_draw_list(),page.p(left,top),page.p(right,bottom),s);
        page.text(800.0,top+30.0,if away{"正在准备场地"}else{"训练中"},GOLD,32.0,0.5,420.0);
        page.text(800.0,top+80.0,if away{"请稍候"}else{"战斗不会暂停"},MUTED,17.0,0.5,420.0);
        ornament(&ui.get_window_draw_list(),page.p(800.0,top+118.0),150.0*s,s);
        for (i,label) in ["继续战斗","重新开始",leave].into_iter().enumerate() {
            let (a,b)=(page.p(left+60.0,top+144.0+i as f32*72.0),page.p(right-60.0,top+200.0+i as f32*72.0));
            let tone=if away&&i==1 {Tone::Disabled}else if p.menu==i {Tone::Primary}else{Tone::Normal};
            if style::button(ui,&format!("training-menu-{i}"),if i==0&&away{"返回"}else{label},a,b,tone,s)&&ready {picked=Some(i);}
            if ui.is_item_hovered()&&ui.io().mouse_delta!=[0.0,0.0] {p.menu=i;}
        }
        if p.leave.is_some() {page.text(800.0,bottom-42.0,"武器、余烬与卢恩会清空",RED,16.0,0.5,420.0);}
        pad::hints(ui,page.p(800.0,bottom+30.0),0.5,&[(Some(pad::MOVE_Y),"选择"),(Some(pad::CONFIRM),"确认"),(Some(pad::BACK),"继续战斗")],24.0*s,16.0*s,MUTED,pad::Tone::Light);
    });
    match picked? {0=>Some(Pick::Close),1 if !away=>Some(Pick::Do(Control::Start)),2=>Some(Pick::Do(Control::Leave)),_=>None}
}
fn window(ui:&Ui,f:impl FnOnce()) {
    ui.window("##tower-training").position([0.0,0.0],Condition::Always).size(ui.io().display_size,Condition::Always)
        .flags(WindowFlags::NO_DECORATION|WindowFlags::NO_BACKGROUND|WindowFlags::NO_MOVE|WindowFlags::NO_NAV|WindowFlags::NO_SCROLL_WITH_MOUSE).build(f);
}

fn full(ui:&Ui,p:&mut Panel,session:&mut Session,icon:&mut dyn FnMut(u32)->Option<TextureId>,ready:bool)->Option<Pick> {
    let page=Page::new(ui);let s=page.s;
    let typing=p.typing||ui.io().want_text_input;
    let once=|keys:&[Key]|ready&&!typing&&keys.iter().any(|k|ui.is_key_pressed_no_repeat(*k));
    let held=|keys:&[Key]|ready&&!typing&&keys.iter().any(|k|ui.is_key_pressed(*k));
    let mut pick=None;
    if once(&[Key::Escape,Key::GamepadFaceRight])||ready&&!typing&&crate::options::pressed(ui,Hotkey::Map) {return Some(Pick::Close);}
    if once(&[Key::Q,Key::GamepadL1]) {p.tab=(p.tab+TAB_COUNT-1)%TAB_COUNT;p.sub=0;p.expansion=false;p.focus=Focus::Grid;crate::sfx::play("hover");}
    if once(&[Key::E,Key::GamepadR1]) {p.tab=(p.tab+1)%TAB_COUNT;p.sub=0;p.expansion=false;p.focus=Focus::Grid;crate::sfx::play("hover");}
    if once(&[Key::R,Key::GamepadFaceUp]) {let next=session.strength.other();session.set_strength(next);crate::sfx::play("hover");}
    if once(&[Key::Space,Key::GamepadFaceLeft]) {pick=Some(Pick::Do(Control::Start));}
    let rows=p.chips(session);let list=p.list(session);
    // 余烬页下方留一块写效果
    let strip=if p.tab==6 {112.0}else{0.0};
    let top=LEFT[1]+74.0+rows.len() as f32*46.0;
    let room=LEFT[3]-36.0-strip-top;let lines=(room/MIN_ROW) as usize;let per=lines*COLS;let row_step=room/lines as f32;let cell_h=row_step-8.0;
    let pages=list.len().div_ceil(per).max(1);
    // ── 光标：筛选行 ↕ 列表（到边自动翻页）↔ 右侧 ──
    let tab=p.tab;p.cursor[tab]=p.cursor[tab].min(list.len().saturating_sub(1));
    if let Focus::Chips(r,c)=p.focus {let r=r.min(rows.len()-1);p.focus=Focus::Chips(r,c.min(rows[r].len()-1));}
    let before=(p.focus,p.cursor[tab]);
    let (up,down,left,right)=(held(&[Key::UpArrow,Key::GamepadDpadUp]),held(&[Key::DownArrow,Key::GamepadDpadDown]),held(&[Key::LeftArrow,Key::GamepadDpadLeft]),held(&[Key::RightArrow,Key::GamepadDpadRight]));
    let cursor=p.cursor[tab];
    match p.focus {
        Focus::Chips(r,c)=>{
            if up&&r>0 {p.focus=Focus::Chips(r-1,c.min(rows[r-1].len()-1));}
            else if down {p.focus=if r+1<rows.len() {Focus::Chips(r+1,c.min(rows[r+1].len()-1))}else{Focus::Grid};}
            else if left&&c>0 {p.focus=Focus::Chips(r,c-1);}
            else if right {p.focus=if c+1<rows[r].len() {Focus::Chips(r,c+1)}else{Focus::Side(0)};}
        },
        Focus::Grid=>{
            if up {if cursor>=COLS {p.cursor[tab]=cursor-COLS;}else{p.focus=Focus::Chips(rows.len()-1,0);}}
            else if down&&!list.is_empty() {if cursor/COLS<(list.len()-1)/COLS {p.cursor[tab]=(cursor+COLS).min(list.len()-1);}}
            else if left&&cursor%COLS>0 {p.cursor[tab]=cursor-1;}
            else if right {if cursor%COLS<COLS-1&&cursor+1<list.len() {p.cursor[tab]=cursor+1;}else{p.focus=Focus::Side(1);}}
        },
        Focus::Side(i)=>{
            if up&&i>0 {p.focus=Focus::Side(i-1);}else if down&&i<2 {p.focus=Focus::Side(i+1);}
            // 第 0 项是强度：左右切换；到最左再按左回到列表
            else if i==0&&right&&session.strength==Strength::Standard {session.set_strength(Strength::Real);}
            else if i==0&&left&&session.strength==Strength::Real {session.set_strength(Strength::Standard);}
            else if left {p.focus=Focus::Grid;}
        },
    }
    let inside=page_hover(&page,ui);
    let wheel=if inside&&ready {ui.io().mouse_wheel}else{0.0};
    let turn=i32::from(held(&[Key::PageDown,Key::GamepadR2])||wheel<0.0)-i32::from(held(&[Key::PageUp,Key::GamepadL2])||wheel>0.0);
    if turn!=0&&!list.is_empty() {
        let to=(p.cursor[tab]/per) as i32+turn;
        if (0..pages as i32).contains(&to) {p.cursor[tab]=(to as usize*per+p.cursor[tab]%per).min(list.len()-1);p.focus=Focus::Grid;}
    }
    if before!=(p.focus,p.cursor[tab]) {crate::sfx::play("hover");}
    let confirm=once(&[Key::Enter,Key::KeypadEnter,Key::GamepadFaceDown]);
    let mut chip=None;let mut cell=None;
    if confirm {match p.focus {
        Focus::Chips(r,c)=>chip=Some(rows[r][c].act),Focus::Grid=>cell=list.get(p.cursor[tab]).copied(),
        Focus::Side(0)=>{let next=session.strength.other();session.set_strength(next);},
        Focus::Side(1)=>pick=Some(Pick::Do(Control::Start)),Focus::Side(_)=>pick=Some(Pick::Do(Control::Leave)),
    }}
    let moved=ui.io().mouse_delta!=[0.0,0.0];
    window(ui,|| {
        let title=page.text(64.0,44.0,"训练场",GOLD,38.0,0.0,400.0);
        page.text(64.0+title+26.0,62.0,"单人练习，不写存档，不记历史",MUTED,17.0,0.0,560.0);
        page.text(1540.0,62.0,crate::map_ui::class_name(session.class()),MUTED,18.5,1.0,300.0);
        panel(&ui.get_window_draw_list(),page.p(LEFT[0],LEFT[1]),page.p(LEFT[2],LEFT[3]),s);
        panel(&ui.get_window_draw_list(),page.p(RIGHT[0],RIGHT[1]),page.p(RIGHT[2],RIGHT[3]),s);
        // ── 分页与搜索 ──
        let x0=LEFT[0]+22.0;
        for (i,label) in TABS.iter().enumerate() {
            let (a,b)=(page.p(x0+i as f32*88.0,LEFT[1]+16.0),page.p(x0+i as f32*88.0+82.0,LEFT[1]+58.0));
            if style::button(ui,&format!("training-tab-{i}"),label,a,b,if p.tab==i{Tone::Primary}else{Tone::Normal},s)&&ready&&p.tab!=i {p.tab=i;p.sub=0;p.expansion=false;p.focus=Focus::Grid;crate::sfx::play("hover");}
        }
        let hint=["搜索对手（中文/拼音）","搜索武器（中文/拼音）","搜索护符（中文/拼音）","搜索法术（中文/拼音）","搜索骨灰（中文/拼音）","搜索道具（中文/拼音）","搜索余烬（中文/拼音）"][tab];
        let search_ids=["##training-search-0","##training-search-1","##training-search-2","##training-search-3","##training-search-4","##training-search-5","##training-search-6"];
        // 换页当帧仍按旧的一页画，下一帧生效
        let (changed,active)=style::search(ui,search_ids[tab],&mut p.query[tab],
            page.p(x0+622.0,LEFT[1]+16.0),page.p(LEFT[2]-22.0,LEFT[1]+58.0),&crate::i18n::t(hint),&format!("共 {} 个",list.len()),s);
        if changed {p.cursor[tab]=0;}
        p.typing=active;
        // ── 筛选 ──
        let editable=session.editable();
        for (r,row) in rows.iter().enumerate() {
            let y=LEFT[1]+72.0+r as f32*46.0;let mut x=x0;
            // 一行放不下时整行按比例收窄
            let widths:Vec<f32>=row.iter().map(|c|(page.width(&c.label,17.0)+30.0).max(44.0)).collect();
            let level_row=matches!(row[0].act,Act::Level(_));
            let extra=if level_row {190.0}else if tab==0 {26.0}else{0.0};
            let room=LEFT[2]-22.0-x0-extra-8.0*(row.len()-1) as f32;let k=(room/widths.iter().sum::<f32>()).min(1.0);
            for (c,item) in row.iter().enumerate() {
                if level_row&&c==0 {x+=page.text(x,y+7.0,"领取时强化",MUTED,17.0,0.0,110.0)+14.0;}
                if level_row&&c==1 {page.text(x+34.0,y+5.0,&format!("+{}",session.level),GOLD,20.0,0.5,64.0);x+=72.0;}
                if level_row&&c==2 {x+=22.0;}
                // 幕与类型之间空开
                if tab==0&&c==ACTS.len() {x+=26.0;}
                let w=widths[c]*k;let focus=p.focus==Focus::Chips(r,c);
                if page.chip(&format!("training-chip-{tab}-{r}-{c}"),&item.label,[x,y],[x+w,y+36.0],item.on,focus,true)&&ready {chip=Some(item.act);}
                x+=w+8.0;
            }
        }
        // ── 列表 ──
        let first=p.cursor[tab]/per*per;
        if list.is_empty() {page.text((LEFT[0]+LEFT[2])*0.5,(top+LEFT[3])*0.5-40.0,if tab==6&&p.held{"还没有携带余烬"}else{"没有符合条件的结果"},MUTED,19.0,0.5,600.0);}
        for (slot,&index) in list.iter().enumerate().skip(first).take(per) {
            let at=slot-first;let (x,y)=(x0+(at%COLS) as f32*COL_STEP,top+(at/COLS) as f32*row_step);
            let (a,b)=(page.p(x,y),page.p(x+CELL_W,y+cell_h));
            ui.set_cursor_screen_pos(a);ui.set_window_font_scale(s);
            if ui.invisible_button(format!("training-cell-{tab}-{index}"),[b[0]-a[0],b[1]-a[1]])&&ready {p.cursor[tab]=slot;p.focus=Focus::Grid;cell=Some(index);}
            let hover=ui.is_item_hovered();if hover&&moved {p.cursor[tab]=slot;p.focus=Focus::Grid;}
            let focus=p.focus==Focus::Grid&&p.cursor[tab]==slot;
            let item_note=|i:&erdtree_tower::rewards::Item,base:&str| {
                if training::is_imported_item(i.id) {format!("{base} · 拓展包")}else{base.to_owned()}
            };
            let (name,note,on,tint)=match tab {
                0=>{
                    let e=&training::opponents()[index];
                    let tag=if e.expansion {format!("第 {} 幕，{} · 拓展包",e.act,training::tier_name(e.tier))}else{format!("第 {} 幕，{}",e.act,training::tier_name(e.tier))};
                    (e.name.clone(),tag,session.target_index()==Some(index),WHITE)
                },
                1=>{let i=training::weapons()[index];(i.name.to_owned(),item_note(i,types::type_name(i.id).unwrap_or("其他")),false,crate::reward_ui::rarity_color(usize::from(crate::reward_ui::item_quality(i.id))))},
                2=>{let i=training::talismans()[index];(i.name.to_owned(),item_note(i,"护符"),false,crate::reward_ui::rarity_color(usize::from(crate::reward_ui::item_quality(i.id))))},
                3=>{let i=training::spells()[index];(i.name.to_owned(),item_note(i,i.kind.label()),false,crate::reward_ui::rarity_color(usize::from(crate::reward_ui::item_quality(i.id))))},
                4=>{let i=training::spirits()[index];(i.name.to_owned(),item_note(i,&format!("骨灰 +{}",session.spirit_level)),false,crate::reward_ui::rarity_color(usize::from(crate::reward_ui::item_quality(i.id))))},
                5=>{let i=training::goods()[index];(i.name.to_owned(),item_note(i,i.kind.label()),false,crate::reward_ui::rarity_color(usize::from(crate::reward_ui::item_quality(i.id))))},
                _=>{let e=embers()[index];let on=session.base.embers.contains(&e);(e.name().to_owned(),crate::reward_ui::ember_class_label(e).unwrap_or_else(||"全职业".into()),on,crate::reward_ui::rarity_color(usize::from(e.quality())))},
            };
            {
                let draw=ui.get_window_draw_list();style::card(&draw,a,b,focus,hover,s);
                if on {
                    draw.add_rect_filled_multicolor(a,b,style::rgba([0.52,0.40,0.18,1.0],0.55),style::rgba([0.3,0.23,0.11,1.0],0.1),style::rgba([0.3,0.23,0.11,1.0],0.1),style::rgba([0.52,0.40,0.18,1.0],0.55));
                    draw.add_rect(a,[a[0]+4.0*s,b[1]],style::rgba(GOLD,1.0)).filled(true).build();
                }
                let c=page.p(x+33.0,y+cell_h*0.5);
                match tab {
                    0=>foe_icon(&draw,c,&training::opponents()[index],s),
                    1=>if let Some(t)=crate::reward_ui::item_icon(training::weapons()[index].id).and_then(&mut *icon) {square(&draw,t,c,25.0*s);},
                    2=>if let Some(t)=crate::reward_ui::item_icon(training::talismans()[index].id).and_then(&mut *icon) {square(&draw,t,c,25.0*s);},
                    3=>if let Some(t)=crate::reward_ui::item_icon(training::spells()[index].id).and_then(&mut *icon) {square(&draw,t,c,25.0*s);},
                    4=>if let Some(t)=crate::reward_ui::item_icon(training::spirits()[index].id).and_then(&mut *icon) {square(&draw,t,c,25.0*s);},
                    5=>if let Some(t)=crate::reward_ui::item_icon(training::goods()[index].id).and_then(&mut *icon) {square(&draw,t,c,25.0*s);},
                    _=>if let Some(t)=crate::reward_ui::ember_icon(embers()[index]).and_then(&mut *icon) {square(&draw,t,c,25.0*s);},
                }
                if on {let c=page.p(x+CELL_W-18.0,y+cell_h*0.5);tick(&draw,c,7.0*s,s);}
            }
            crate::run_screen::clip(a,b,|| {
                page.text(x+66.0,y+cell_h*0.5-21.0,&name,if on{GOLD}else{tint},18.5,0.0,CELL_W-100.0);
                page.text(x+66.0,y+cell_h*0.5+4.0,&note,MUTED,14.5,0.0,CELL_W-100.0);
            });
        }
        if tab==6 {
            let y=LEFT[3]-34.0-strip;
            ui.get_window_draw_list().add_line(page.p(x0,y),page.p(LEFT[2]-22.0,y),style::rgba(GOLD,0.22)).thickness(s).build();
            if let Some(ember)=list.get(p.cursor[tab]).map(|i|embers()[*i]) {
                page.text(x0,y+10.0,ember.name(),GOLD,18.5,0.0,300.0);
                page.wrap(x0,y+37.0,LEFT[2]-22.0,&crate::i18n::t(ember.effect()).replace('\n',"　"),WHITE,16.0);
            }
        }
        if pages>1 {style::dots(&ui.get_window_draw_list(),page.p((LEFT[0]+LEFT[2])*0.5,LEFT[3]-17.0),pages,p.cursor[tab]/per,s);}
        // ── 右侧 ──
        if let Some(chosen)=side(ui,&page,p,session,ready,moved,editable) {pick=Some(chosen);}
        let action_hint=if tab==0 {"选择"}else if tab==6 {"启用 / 关闭"}else{"领取"};
        let items:&[(Option<Input>,&str)]=&[(Some(pad::TABS),"切换分页"),(Some(pad::MOVE),"移动"),
            (Some(Input::new(Pad::Triggers,"PgUp / PgDn")),"翻页"),(Some(pad::CONFIRM),action_hint),(Some(pad::BACK),"关闭")];
        pad::hints(ui,page.p(800.0,862.0),0.5,items,24.0*s,16.0*s,MUTED,pad::Tone::Light);
    });
    if let Some(act)=chip {crate::sfx::play("hover");p.run(act,session);}
    if let Some(index)=cell {crate::sfx::play("hover");if let Some(control)=p.choose(index,session) {pick=Some(Pick::Do(control));}}
    pick
}
fn page_hover(page:&Page<'_>,ui:&Ui)->bool {ui.is_mouse_hovering_rect(page.p(LEFT[0],LEFT[1]),page.p(LEFT[2],LEFT[3]))}
fn square(draw:&hudhook::imgui::DrawListMut<'_>,texture:TextureId,c:[f32;2],r:f32) {draw.add_image(texture,[c[0]-r,c[1]-r],[c[0]+r,c[1]+r]).build();}
fn tick(draw:&hudhook::imgui::DrawListMut<'_>,c:[f32;2],r:f32,s:f32) {
    draw.add_polyline(vec![[c[0]-r,c[1]],[c[0]-r*0.25,c[1]+r*0.7],[c[0]+r,c[1]-r*0.75]],style::rgba(GOLD,1.0)).thickness(2.4*s).build();
}
/// 对手图标：首领有木刻头像的用头像，其余按类型；木刻是深色墨线，垫一块纸色圆底
fn foe_icon(draw:&hudhook::imgui::DrawListMut<'_>,c:[f32;2],enemy:&training::Opponent,s:f32) {
    use erdtree_tower::NodeKind;
    let tint=match enemy.tier {1=>[158,150,132],2=>[170,156,124],3=>[180,158,112],_=>[190,160,104]};
    draw.add_circle(c,22.0*s,ImColor32::from_rgba(tint[0],tint[1],tint[2],255)).filled(true).num_segments(36).build();
    draw.add_circle(c,22.0*s,style::rgba(GOLD,0.6)).thickness(1.2*s).num_segments(36).build();
    if enemy.kind==NodeKind::Boss {
        if !crate::map_art::boss_icon_scaled(draw,c,enemy.lead().name,1.0,0.44*s) {crate::map_art::icon_scaled(draw,c,NodeKind::Boss,1.0,0.44*s);}
    }else{crate::map_art::icon_scaled(draw,c,enemy.kind,1.0,0.66*s);}
}

/// 右侧：当前对手、强度、上一场、开战与离开
fn side(ui:&Ui,page:&Page<'_>,p:&mut Panel,session:&mut Session,ready:bool,moved:bool,editable:bool)->Option<Pick> {
    let s=page.s;let (x0,x1)=(RIGHT[0]+26.0,RIGHT[2]-26.0);let width=x1-x0;let mid=(x0+x1)*0.5;let mut pick=None;
    page.text(x0,RIGHT[1]+18.0,"当前对手",MUTED,16.0,0.0,200.0);
    match session.target() {
        Some(enemy)=>{
            foe_icon(&ui.get_window_draw_list(),page.p(x0+34.0,RIGHT[1]+80.0),enemy,s*1.5);
            page.text(x0+82.0,RIGHT[1]+50.0,&enemy.name,GOLD,27.0,0.0,width-82.0);
            let note=format!("第 {} 幕，{}",enemy.act,training::tier_name(enemy.tier));
            let w=page.text(x0+82.0,RIGHT[1]+90.0,&note,WHITE,17.0,0.0,220.0);
            if enemy.expansion {page.text(x0+82.0+w+14.0,RIGHT[1]+91.0,"拓展包",GOLD,16.0,0.0,80.0);}
            else if enemy.dlc {page.text(x0+82.0+w+14.0,RIGHT[1]+91.0,"DLC",MUTED,16.0,0.0,80.0);}
        },
        None=>{page.text(x0,RIGHT[1]+52.0,"还没有选择",DIM,25.0,0.0,width);page.text(x0,RIGHT[1]+90.0,"在左边挑一个对手",MUTED,17.0,0.0,width);},
    }
    ornament(&ui.get_window_draw_list(),page.p(mid,RIGHT[1]+128.0),width*0.44*s,s);
    // 强度：两格切换
    page.text(x0,RIGHT[1]+142.0,"强度",MUTED,16.0,0.0,200.0);
    let hint=pad::width(ui,STRENGTH,20.0*s)/s;
    pad::badge(ui,page.p(x1-hint,0.0)[0],page.p(0.0,RIGHT[1]+153.0)[1],20.0*s,STRENGTH,pad::Tone::Light,0.75);
    page.text(x1-hint-8.0,RIGHT[1]+143.0,"切换",MUTED,15.0,1.0,140.0);
    let y=RIGHT[1]+172.0;let half=(width-10.0)*0.5;
    for (i,(strength,label)) in [(Strength::Standard,"标准"),(Strength::Real,"实战强度")].into_iter().enumerate() {
        let x=x0+i as f32*(half+10.0);let on=session.strength==strength;
        if page.chip(&format!("training-strength-{i}"),label,[x,y],[x+half,y+42.0],on,p.focus==Focus::Side(0)&&on,editable)&&ready {session.set_strength(strength);crate::sfx::play("hover");}
        if ui.is_item_hovered()&&moved {p.focus=Focus::Side(0);}
    }
    let y=y+54.0;
    match (session.strength,session.target_index()) {
        (Strength::Standard,_)=>{page.wrap(x0,y,x1,"不带层数成长和 Boss 词条，适合熟悉招式。",MUTED,16.0);},
        (Strength::Real,None)=>{page.wrap(x0,y,x1,"与旅程里这类敌人最靠后的一层相同，Boss 另带词条。",MUTED,16.0);},
        (Strength::Real,Some(target))=>{
            let key=(target,session.strength);
            if p.note.as_ref().is_none_or(|(k,_)|*k!=key) {
                let note=session.fight().ok().map(|(run,node)|{let (layer,hp,attack,affixes)=training::strength_note(&run,node);(layer,hp,attack,affixes.iter().map(|a|a.name()).collect())});
                p.note=Some((key,note));
            }
            if let Some((_,Some((layer,hp,attack,affixes))))=&p.note {
                page.text(x0,y,&format!("相当于第 {layer} 层：生命 +{hp:.0}%，攻击 +{attack:.1}%"),WHITE,16.0,0.0,width);
                if !affixes.is_empty() {
                    let names=affixes.iter().map(|n|crate::i18n::t(n)).collect::<Vec<_>>().join(" · ");
                    let w=page.text(x0,y+27.0,"Boss 词条",MUTED,16.0,0.0,130.0);page.text(x0+w+12.0,y+27.0,&names,GOLD,16.0,0.0,width-w-12.0);
                }
            }
        },
    }
    // 上一场
    let y=RIGHT[1]+306.0;ornament(&ui.get_window_draw_list(),page.p(mid,y-14.0),width*0.44*s,s);
    page.text(x0,y+4.0,"上一场",MUTED,16.0,0.0,200.0);
    match &session.report {
        Some(report)=>result(page,ui,report,session.previous.as_ref(),y,x0,x1),
        None=>{page.wrap(x0,y+40.0,x1,"打完后留在场内，这里会显示用时、总伤害和 DPS，可以直接再战或换对手。",DIM,16.0);},
    }
    // 提示、开战、离开
    if let Some((message,failed,_))=&session.message {page.wrap(x0,RIGHT[3]-216.0,x1,message,if *failed{RED}else{GREEN},16.0);}
    let again=session.report.is_some();
    let start=session.target_index().is_some()&&editable;
    let highlight=|p:&Panel,i:usize,a:[f32;2],b:[f32;2]|if p.focus==Focus::Side(i) {ui.get_window_draw_list().add_rect([a[0]-4.0*s,a[1]-4.0*s],[b[0]+4.0*s,b[1]+4.0*s],style::rgba(GOLD,0.9)).thickness(1.8*s).build();};
    let (a,b)=(page.p(x0,RIGHT[3]-152.0),page.p(x1,RIGHT[3]-90.0));
    if style::button_pad(ui,"training-start",if again{"再战"}else{"开始挑战"},Some(START),a,b,if start{Tone::Primary}else{Tone::Disabled},s*1.1)&&ready {pick=Some(Pick::Do(Control::Start));}
    if ui.is_item_hovered()&&moved {p.focus=Focus::Side(1);}
    highlight(p,1,a,b);
    let (a,b)=(page.p(x0,RIGHT[3]-74.0),page.p(x1,RIGHT[3]-26.0));
    if style::button(ui,"training-leave",if p.leave.is_some(){"再按一次确认离开（配装清空）"}else{"离开训练场"},a,b,Tone::Normal,s)&&ready {pick=Some(Pick::Do(Control::Leave));}
    if ui.is_item_hovered()&&moved {p.focus=Focus::Side(2);}
    highlight(p,2,a,b);
    pick
}
/// 上一场成绩：胜负、四项数据，和前一场同样配置的比较
fn result(page:&Page<'_>,ui:&Ui,report:&Report,previous:Option<&Report>,y:f32,x0:f32,x1:f32) {
    let s=page.s;let (label,color)=if report.won {("获胜",GOLD)}else{("倒下",RED)};
    page.text(x1,y-4.0,label,color,26.0,1.0,160.0);
    if let Some(left)=report.left {let w=page.width("倒下",26.0*20.0/20.0);page.text(x1-w-18.0,y+4.0,&format!("敌人剩余 {left}%"),MUTED,16.0,1.0,180.0);}
    let half=(x1-x0-10.0)*0.5;
    let better=|diff:f64|if diff>0.0 {GREEN}else{MUTED};
    // 只有都打赢的两场才比用时；DPS 随时可比
    let time=previous.filter(|q|q.won&&report.won).map(|q|f64::from(q.seconds-report.seconds)).filter(|d|d.abs()>=0.1)
        .map(|d|(if d>0.0 {format!("快 {d:.1} 秒")}else{format!("慢 {:.1} 秒",-d)},better(d)));
    let dps=previous.map(|q|report.dps() as i64-q.dps() as i64).filter(|d|*d!=0)
        .map(|d|(if d>0 {format!("+{}",grouped(d as u64))}else{format!("−{}",grouped(d.unsigned_abs()))},better(d as f64)));
    let cells:[(&str,String,Option<(String,[f32;4])>);4]=[("用时",time_text(report.seconds),time),("DPS",grouped(report.dps()),dps),
        ("总伤害",grouped(report.dealt),None),("承受伤害",grouped(report.taken),None)];
    for (i,(name,value,diff)) in cells.iter().enumerate() {
        let (x,cy)=(x0+(i%2) as f32*(half+10.0),y+38.0+(i/2) as f32*76.0);
        {
            let draw=ui.get_window_draw_list();let (a,b)=(page.p(x,cy),page.p(x+half,cy+68.0));
            draw.add_rect(a,b,ImColor32::from_rgba(10,9,8,170)).filled(true).build();draw.add_rect(a,b,style::rgba(GOLD,0.18)).thickness(s).build();
        }
        page.text(x+14.0,cy+8.0,name,MUTED,15.0,0.0,half-28.0);
        if let Some((text,color))=diff {page.text(x+half-12.0,cy+8.0,text,*color,14.5,1.0,half*0.6);}
        page.text(x+14.0,cy+30.0,value,WHITE,24.0,0.0,half-28.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn levels_step_by_five_and_stop_at_both_ends() {
        assert_eq!(level_step(0,-5),0);assert_eq!(level_step(0,5),5);assert_eq!(level_step(95,5),99);
        assert_eq!(level_step(99,5),99);assert_eq!(level_step(99,-5),95);assert_eq!(level_step(95,-5),90);
    }
    #[test]
    fn numbers_and_times_read_naturally() {
        assert_eq!(grouped(0),"0");assert_eq!(grouped(999),"999");assert_eq!(grouped(1234567),"1,234,567");
        assert_eq!(time_text(12.34),"12.3 秒");assert_eq!(time_text(204.4),"3 分 24 秒");
    }
    #[test]
    fn names_are_found_by_chinese_pinyin_initials_and_english() {
        let keys=Keys::new("黄金河马");
        for query in ["黄金","huangjin","hjhm","golden"] {assert!(keys.hit(query),"{query} {}",keys.english);}
        assert!(!keys.hit("红狼"));
    }
}
