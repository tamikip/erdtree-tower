// 旅程档案：往期旅程（最近的整局记录，可打开当时的结算页）、图鉴（誓约、余烬、Boss、词条的解锁情况）
// 与职业传承（局外养成：每个职业单独的熟练度，升级解锁可替换默认开局护符的护符）。
// 键盘 J、路线图边栏“档案”、苦难律法界面的按钮或手柄 View 键打开；Q / E 或 LB / RB 切换分页。
use erdtree_tower::{Class,contracts::Kind,embers::Ember,journal::{self,Codex,Outcome,Record},legacy::{self as heritage,Legacy}};
use hudhook::imgui::{Condition,ImColor32,Key,StyleVar,TextureId,Ui,WindowFlags};
use crate::law_ui::{ornament,panel};
use crate::run_screen::{oath_badge,wrapped};

pub enum ArchiveAction {Close,Open(Record)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Item {Oath(usize),Ember(usize),Boss(usize),Affix(usize)}
/// 往期旅程只列最近的这么多局
const LIMIT:usize=100;
const CANVAS_HEIGHT:f32=900.0;
// ImGui 子窗口会乘上父窗口的字号倍率。父级沿用 1080p 的倍率，由子窗口按当前分辨率缩放。
const CHILD_PARENT_SCALE:f32=1080.0/CANVAS_HEIGHT;
const TAB_FONT_SCALE:f32=1.1;
const ROMAN:[&str;4]=["","I","II","III"];
const GOLD:[f32;4]=[0.94,0.82,0.56,1.0];const WHITE:[f32;4]=[0.96,0.94,0.87,1.0];const MUTED:[f32;4]=[0.78,0.75,0.67,1.0];
const DIM:[f32;4]=[0.65,0.62,0.55,1.0];const RED:[f32;4]=[0.92,0.47,0.38,1.0];const BOON:[f32;4]=[0.86,0.8,0.64,1.0];
pub struct Archive {records:Vec<Record>,codex:Codex,endings_done:usize,ending_line:String,bosses:Vec<(u8,&'static str,String)>,affixes:Vec<String>,tab:usize,selected:usize,focus:usize,follow:bool,opened:Option<f64>,now:u64,
    /// 职业传承：角色存档与读到的数据；class 是选中的职业，talent 是选中的开局护符，column 0 为职业列表、1 为护符列表
    legacy:Option<((u32,i32),Legacy)>,class:usize,talent:usize,column:usize,notice:Option<(String,f64)>,
    /// 称号页：已解锁的称号编号（按全部旅程档案算）、选中的行
    titles:Vec<u8>,title_row:usize,
    weapon_row:usize,weapon_group:usize,appearance:crate::transmog_ui::Page,rune_row:usize,
    inscription:crate::inscription_ui::InscriptionState,
    /// 键位页：正在等待按键录制的功能项（Some 时屏蔽 Q/E/Esc 翻页与关闭）
    key_listen:Option<erdtree_tower::options::Hotkey>}
impl Archive {
    pub fn progression(records:Vec<Record>)->Self {
        let mut archive=Self::new(records);
        archive.tab=2;
        archive.column=0;
        archive
    }
    pub fn new(records:Vec<Record>)->Self {
        let codex=journal::codex(&records);
        let ending_names:Vec<&str>=erdtree_tower::ending::Ending::ALL.iter().filter(|&&e|records.iter().any(|r|!r.debug&&r.effective_ending()==Some(e))).map(|e|e.name()).collect();
        let endings_done=ending_names.len();
        let ending_line=if ending_names.is_empty(){"结局收集 0 / 3".to_owned()}else{format!("结局收集 {endings_done} / 3（{}）",ending_names.join(" · "))};
        let owner=crate::legacy::owner();
        let unlocks=owner.map(crate::cosmetic_unlocks::Unlocks::load).unwrap_or_default();
        let titles=erdtree_tower::titles::TITLES.iter().map(|t|t.id).filter(|id|unlocks.title(*id,&records)).collect();
        let recent:Vec<Record>=records.into_iter().rev().take(LIMIT).collect();
        let bosses=crate::enemies::codex_bosses(erdtree_tower::dlc::enemies_allowed());
        let mut affixes:Vec<String>=crate::reward_ui::affix_names().to_vec();
        for (name,_) in &codex.affixes {if !affixes.contains(name) {affixes.push(name.clone());}}
        let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0,|t|t.as_secs());
        let legacy=owner.map(|owner|(owner,crate::legacy::load(owner)));
        let class=recent_class(&recent).and_then(|c|Class::PLAYABLE.iter().position(|x|*x==c)).unwrap_or(0);
        Self{records:recent,codex,endings_done,ending_line,bosses,affixes,tab:0,selected:0,focus:0,follow:true,opened:None,now,legacy,class,talent:0,column:1,notice:None,titles,title_row:0,weapon_row:1,weapon_group:0,appearance:Default::default(),rune_row:0,inscription:Default::default(),key_listen:None}
    }
    fn unlocked(&self,item:Item)->bool {
        match item {
            Item::Oath(i)=>self.codex.oaths[i].1>0,
            Item::Ember(i)=>self.codex.embers[i].1>0,
            Item::Boss(i)=>self.codex.boss(self.bosses[i].1).is_some(),
            Item::Affix(i)=>self.codex.affix(&self.affixes[i])>0,
        }
    }
}
/// 传承页默认选中最近一局的职业
fn recent_class(records:&[Record])->Option<Class> {records.first().map(|r|r.class)}
/// “3 小时前”之类的相对时间
fn ago(now:u64,time:u64)->String {
    if time==0 {return String::new();}
    let secs=now.saturating_sub(time);
    match secs {0..60=>"刚刚".into(),60..3600=>format!("{} 分钟前",secs/60),3600..86400=>format!("{} 小时前",secs/3600),_=>format!("{} 天前",secs/86400)}
}
/// 图鉴布局（画布单位，相对内容区左上角）：分区标题与每个条目的位置
struct Layout {headings:Vec<(&'static str,f32,usize,usize)>,items:Vec<(Item,[f32;4])>,height:f32}
fn layout(archive:&Archive)->Layout {
    let mut out=Layout{headings:vec![],items:vec![],height:0.0};let mut y=0.0;
    let sections:[(&str,usize,usize,f32,f32,fn(usize)->Item);4]=[
        ("誓约",Kind::ALL.len(),5,192.0,64.0,Item::Oath),("余烬",Ember::ALL.len(),6,160.0,118.0,Item::Ember),
        ("Boss",archive.bosses.len(),4,244.0,54.0,Item::Boss),("词条",archive.affixes.len(),4,244.0,46.0,Item::Affix)];
    for (title,count,columns,w,h,make) in sections {
        let unlocked=(0..count).filter(|&i|archive.unlocked(make(i))).count();
        out.headings.push((title,y,unlocked,count));y+=40.0;
        for i in 0..count {out.items.push((make(i),[(i%columns) as f32*(w+8.0),y+(i/columns) as f32*(h+8.0),w,h]));}
        y+=count.div_ceil(columns) as f32*(h+8.0)+18.0;
    }
    out.height=y;out
}
/// 方向键在图鉴里移动：只看大致在该方向上的条目（主轴位移不小于副轴的一半），取主轴最近、副轴偏差加倍计的那个
fn step(items:&[(Item,[f32;4])],from:usize,dx:f32,dy:f32)->usize {
    let center=|r:&[f32;4]|[r[0]+r[2]*0.5,r[1]+r[3]*0.5];
    let Some((_,rect))=items.get(from) else{return 0};let c=center(rect);
    items.iter().enumerate().filter(|(i,_)|*i!=from).filter_map(|(i,(_,r))|{
        let d=[center(r)[0]-c[0],center(r)[1]-c[1]];
        let (main,side)=if dx!=0.0 {(d[0]*dx,d[1].abs())}else{(d[1]*dy,d[0].abs())};
        (main>1.0&&main*2.0>=side).then_some((i,main+side*2.0))
    }).min_by(|a,b|a.1.total_cmp(&b.1)).map_or(from,|(i,_)|i)
}
pub fn draw(ui:&Ui,archive:&mut Archive,icon:&mut dyn FnMut(u32)->Option<TextureId>)->Option<ArchiveAction> {
    let size=ui.io().display_size;let s=(size[0]/1600.0).min(size[1]/CANVAS_HEIGHT);
    let (ox,oy)=((size[0]-1600.0*s)*0.5,(size[1]-CANVAS_HEIGHT*s)*0.5);let p=|x:f32,y:f32|[ox+x*s,oy+y*s];
    let background=ui.get_background_draw_list();crate::oath_art::background(&background,size);
    let shade=|a:u8|ImColor32::from_rgba(0,0,0,a);
    background.add_rect_filled_multicolor([0.0,0.0],size,shade(90),shade(90),shade(170),shade(170));drop(background);
    let opened=*archive.opened.get_or_insert(ui.time());let ready=ui.time()-opened>=0.3;
    let listening = archive.tab==8 && archive.key_listen.is_some();
    if listening {
        if ui.is_key_pressed_no_repeat(Key::Escape) {
            archive.key_listen=None;
            crate::sfx::play("close");
        } else if let Some(captured)=crate::options::capture_pressed(ui) {
            if let Some(hk)=archive.key_listen.take() {
                match crate::options::set_key(hk,captured) {
                    Ok(clashes)=>{
                        let short=erdtree_tower::options::short_key_label(captured);
                        let msg=if clashes.is_empty() {
                            format!("已将「{}」设为 {short}（立即生效）",hk.title())
                        } else {
                            format!("已将「{}」设为 {short}（与「{}」按键相同）",hk.title(),clashes.join("」「"))
                        };
                        archive.notice=Some((msg,ui.time()));
                        crate::sfx::play("confirm");
                    }
                    Err(e)=>{archive.notice=Some((e,ui.time()));crate::sfx::play("close");}
                }
            }
        }
    }
    let pressed=|keys:&[Key]|ready&&!listening&&!ui.io().want_text_input&&keys.iter().any(|k|ui.is_key_pressed(*k));
    let pressed_once=|keys:&[Key]|ready&&!listening&&!ui.io().want_text_input&&keys.iter().any(|k|ui.is_key_pressed_no_repeat(*k));
    let mut action=None;
    let back=ready&&!listening&&!ui.io().want_text_input&&[Key::Escape,Key::GamepadFaceRight,Key::GamepadBack].iter().any(|k|ui.is_key_pressed_no_repeat(*k));
    if back && archive.tab==7 && archive.inscription.mode==2 && archive.legacy.is_some() && crate::oath_art::reliquary().is_some() {
        archive.inscription.mode=1;
        archive.notice=None;
        crate::sfx::play("close");
    } else if back || (ready&&!listening&&!ui.io().want_text_input&&crate::options::pressed(ui,erdtree_tower::options::Hotkey::Archive)) {action=Some(ArchiveAction::Close);}
    if pressed_once(&[Key::E,Key::GamepadR1]) {archive.tab=(archive.tab+1)%TABS.len();archive.key_listen=None;archive.follow=true;}
    if pressed_once(&[Key::Q,Key::GamepadL1]) {archive.tab=(archive.tab+TABS.len()-1)%TABS.len();archive.key_listen=None;archive.follow=true;}
    let layout=layout(archive);
    if archive.tab==0 {
        let count=archive.records.len();
        if count>0 {
            if pressed(&[Key::UpArrow,Key::W,Key::GamepadDpadUp]) {archive.selected=archive.selected.saturating_sub(1);archive.follow=true;}
            if pressed(&[Key::DownArrow,Key::S,Key::GamepadDpadDown]) {archive.selected=(archive.selected+1).min(count-1);archive.follow=true;}
            if pressed_once(&[Key::Enter,Key::GamepadFaceDown]) {action=Some(ArchiveAction::Open(archive.records[archive.selected].clone()));}
        }
    } else if archive.tab==2 {
        legacy_keys(archive,&pressed,&pressed_once,ui.time());
    } else if archive.tab==3 {
        let count=erdtree_tower::titles::listed(&archive.titles).count();
        if count>0 {
            if pressed(&[Key::UpArrow,Key::W,Key::GamepadDpadUp]) {archive.title_row=archive.title_row.saturating_sub(1);archive.follow=true;}
            if pressed(&[Key::DownArrow,Key::S,Key::GamepadDpadDown]) {archive.title_row=(archive.title_row+1).min(count-1);archive.follow=true;}
            if pressed_once(&[Key::Enter,Key::GamepadFaceDown]) {wear(archive,archive.title_row,ui.time());}
        }
    } else if archive.tab==4 {
        if pressed_once(&[Key::Tab,Key::GamepadFaceLeft]) {set_weapon_class(archive,(archive.class+1)%Class::PLAYABLE.len());}
        let groups=WEAPON_GROUPS.len();
        if pressed_once(&[Key::PageUp,Key::GamepadL2]) {set_weapon_group(archive,(archive.weapon_group+groups-1)%groups);}
        if pressed_once(&[Key::PageDown,Key::GamepadR2]) {set_weapon_group(archive,(archive.weapon_group+1)%groups);}
        let rows=weapon_rows(archive.weapon_group);let mut index=rows.iter().position(|r|*r==archive.weapon_row).unwrap_or(0);
        if pressed(&[Key::LeftArrow,Key::A,Key::GamepadDpadLeft]) {index=index.saturating_sub(1);}
        if pressed(&[Key::RightArrow,Key::D,Key::GamepadDpadRight]) {index=(index+1).min(rows.len()-1);}
        if pressed(&[Key::UpArrow,Key::W,Key::GamepadDpadUp]) {index=index.saturating_sub(3);}
        if pressed(&[Key::DownArrow,Key::S,Key::GamepadDpadDown]) {index=(index+3).min(rows.len()-1);}
        archive.weapon_row=rows[index];
        if pressed_once(&[Key::Enter,Key::GamepadFaceDown]) {train_weapon(archive,false,ui.time());}
        if pressed_once(&[Key::Space,Key::GamepadFaceUp]) {train_weapon(archive,true,ui.time());}
    } else if archive.tab==5 {
        // Appearance navigation and search are handled inside its panel.
    } else if archive.tab==6 {
        // 0 = 不携带（标题右侧），1..=6 = 3×2 卡片
        let r=archive.rune_row.min(heritage::GREAT_RUNES.len());
        if pressed(&[Key::UpArrow,Key::W,Key::GamepadDpadUp]) {archive.rune_row=if r>3{r-3}else{0};}
        if pressed(&[Key::DownArrow,Key::S,Key::GamepadDpadDown]) {archive.rune_row=if r==0{1}else if r<=3{r+3}else{r};}
        if pressed(&[Key::LeftArrow,Key::A,Key::GamepadDpadLeft])&&r>=1&&(r-1)%3>0 {archive.rune_row=r-1;}
        if pressed(&[Key::RightArrow,Key::D,Key::GamepadDpadRight])&&r>=1&&(r-1)%3<2 {archive.rune_row=r+1;}
        if pressed_once(&[Key::Enter,Key::GamepadFaceDown]) {choose_great_rune(archive,archive.rune_row,ui.time());}
    } else if archive.tab==7 {
        if ready && !ui.io().want_text_input {crate::inscription_ui::handle_input(ui,&mut archive.inscription,&mut archive.legacy,&mut archive.notice);}
    } else if archive.tab==8 {
        // Keybind tab handles mouse clicks and live key capture above.
    } else {
        for (keys,dx,dy) in [(&[Key::LeftArrow,Key::A,Key::GamepadDpadLeft][..],-1.0,0.0),(&[Key::RightArrow,Key::D,Key::GamepadDpadRight][..],1.0,0.0),
            (&[Key::UpArrow,Key::W,Key::GamepadDpadUp][..],0.0,-1.0),(&[Key::DownArrow,Key::S,Key::GamepadDpadDown][..],0.0,1.0)] {
            if pressed(keys) {archive.focus=step(&layout.items,archive.focus,dx,dy);archive.follow=true;}
        }
    }
    if archive.tab==7 && archive.inscription.mode==2 && archive.legacy.is_some() && let Some(art)=crate::oath_art::reliquary() {
        crate::inscription_ui::reliquary::draw(ui,icon,art,&mut archive.inscription,&mut archive.legacy,&mut archive.notice,ready);
        return action;
    }
    let moved=ui.io().mouse_delta!=[0.0,0.0];
    ui.window("旅程档案##archive").position([0.0,0.0],Condition::Always).size(size,Condition::Always)
        .flags(WindowFlags::NO_DECORATION|WindowFlags::NO_BACKGROUND|WindowFlags::NO_MOVE|WindowFlags::NO_NAV|WindowFlags::NO_SCROLL_WITH_MOUSE).build(|| {
        let text=|x:f32,y:f32,value:&str,color:[f32;4],scale:f32,align:f32| {
            ui.set_window_font_scale(scale*s);ui.set_cursor_screen_pos([ox+x*s-ui.calc_text_size(crate::i18n::t(value))[0]*align,oy+y*s]);ui.text_colored(color,crate::i18n::t(value));
        };
        {
            let title=crate::fancy_text::title_font().map(|font|ui.push_font(font));
            text(800.0,26.0,"旅 程 档 案",GOLD,if title.is_some(){1.9*20.0/32.0}else{1.9},0.5);
        }
        // 分页标签
        let tab_step=(1440.0/TABS.len() as f32).min(160.0);
        for (i,label) in TABS.into_iter().enumerate() {
            let x=800.0-(TABS.len()-1) as f32*tab_step*0.5+i as f32*tab_step;let active=archive.tab==i;
            ui.set_cursor_screen_pos(p(x-tab_step*0.5,92.0));ui.set_window_font_scale(s);
            if ui.invisible_button(format!("tab-{i}"),[tab_step*s,40.0*s])&&ready {archive.tab=i;archive.follow=true;}
            let hover=ui.is_item_hovered();
            text(x,98.0,label,if active{GOLD}else if hover{WHITE}else{MUTED},TAB_FONT_SCALE,0.5);
            if active {ui.get_window_draw_list().add_rect(p(x-42.0,130.0),p(x+42.0,132.0),ImColor32::from_rgba(214,180,112,230)).filled(true).build();}
        }
        let draw=ui.get_window_draw_list();ornament(&draw,p(800.0,150.0),420.0*s,s);drop(draw);
        match archive.tab {
            0=>history(ui,archive,icon,&mut action,moved,ready,s,ox,oy),
            1=>codex(ui,archive,&layout,icon,moved,s,ox,oy),
            2=>legacy(ui,archive,icon,moved,ready,s,ox,oy),
            3=>titles(ui,archive,moved,ready,s,ox,oy),
            4=>weapons(ui,archive,icon,ready,s,ox,oy),
            5=>crate::transmog_ui::draw(ui,&mut archive.appearance,icon,ready,s,ox,oy),
            6=>great_runes(ui,archive,icon,moved,ready,s,ox,oy),
            7=>{
                crate::inscription_ui::draw(ui,icon,&mut archive.inscription,&mut archive.legacy,&mut archive.notice,ready,s,ox,oy);
                if let Some((msg,at))=&archive.notice && ui.time()-at<3.2 {
                    text(800.0,814.0,msg,GOLD,0.88,0.5);
                }
            }
            _=>keybinds_tab(ui,archive,ready,s,ox,oy),
        }
        archive.follow=false;
        // 底部：操作提示与返回
        use crate::pad::{self,Input,Pad};
        let pages=Input::new(Pad::Triggers,"PgUp / PgDn");
        let hint:&[(Option<Input>,&str)]=match archive.tab {
            0=>&[(Some(pad::MOVE_Y),"选择"),(Some(pad::CONFIRM),"查看结算"),(Some(pad::TABS),"切换分页")],
            1=>&[(Some(pad::MOVE),"选择"),(None,"鼠标悬停查看"),(Some(pad::TABS),"切换分页")],
            2=>&[(Some(pad::MOVE_Y),"选择"),(Some(Input::new(Pad::DpadX,"→")),"护符列表"),(Some(pad::CONFIRM),"选用"),(None,"每个职业单独计算，下一局生效")],
            3=>&[(Some(pad::MOVE_Y),"选择"),(Some(pad::CONFIRM),"佩戴 / 摘下"),(None,"联机时队友头顶的名牌会显示你的称号")],
            4=>&[(Some(Input::new(Pad::X,"Tab")),"切换职业"),(Some(pages),"分类"),(Some(pad::MOVE),"选择"),(Some(pad::CONFIRM),"开关"),(Some(Input::new(Pad::Y,"Space")),"升级")],
            5 if !crate::transmog::unlocked()=>&[(None,erdtree_tower::transmog::LOCKED_REASON)],
            5=>&[(Some(Input::new(Pad::Sticks,"")),"切换部位"),(Some(pages),"翻页"),(None,"点击防具立即幻化 · 外观按角色保存")],
            6=>&[(Some(pad::MOVE),"选择"),(Some(pad::CONFIRM),"选用"),(None,"开局自动装备，搭配卢恩弯弧触发大卢恩恩惠")],
            7=>crate::inscription_ui::hints(&archive.inscription),
            _=>&[(None,"点击右侧键帽录制新按键 · 立即生效并自动保存到 tower-options.ini"),(Some(pad::TABS),"切换分页")],
        };
        pad::hints(ui,p(60.0,856.0),0.0,hint,22.0*s,15.0*s,DIM,pad::Tone::Outline);
        let pos=p(1220.0,822.0);let extent=[320.0*s,60.0*s];
        ui.set_cursor_screen_pos(pos);ui.set_window_font_scale(s);
        if ui.invisible_button("archive-close",extent)&&ready {action=Some(ArchiveAction::Close);}
        crate::oath_art::button(&ui.get_window_draw_list(),pos,[pos[0]+extent[0],pos[1]+extent[1]],if ui.is_item_hovered(){255}else{215});
        crate::pad::label_in(ui,pos,[pos[0]+extent[0],pos[1]+extent[1]],Some(crate::pad::BACK),"返回",GOLD,s,crate::pad::Tone::Outline);
    });
    action
}
#[allow(clippy::too_many_arguments)]
fn history(ui:&Ui,archive:&mut Archive,icon:&mut dyn FnMut(u32)->Option<TextureId>,action:&mut Option<ArchiveAction>,moved:bool,ready:bool,s:f32,ox:f32,oy:f32) {
    const SUMMARY_FONT_SCALE:f32=0.9;
    let p=|x:f32,y:f32|[ox+x*s,oy+y*s];
    let text=|pos:[f32;2],value:&str,color:[f32;4],scale:f32,align:f32| {
        ui.set_window_font_scale(scale*s);ui.set_cursor_screen_pos([pos[0]-ui.calc_text_size(crate::i18n::t(value))[0]*align,pos[1]]);ui.text_colored(color,crate::i18n::t(value));
    };
    let codex=&archive.codex;
    let summary=if codex.runs==0 {"还没有完整的旅程记录".to_string()} else {
        format!("共 {} 局  ·  登顶 {} 次  ·  最远 第 {} 幕第 {} 层{}",codex.runs,codex.wins,codex.deepest.0,codex.deepest.1,if codex.best_law>0{format!("  ·  律法最高 {} 分",codex.best_law)}else{String::new()})
    };
    text(p(800.0,172.0),&summary,MUTED,SUMMARY_FONT_SCALE,0.5);
    if archive.records.is_empty() {text(p(800.0,460.0),"结束一局旅程后，记录会出现在这里",DIM,1.0,0.5);return;}
    ui.set_cursor_screen_pos(p(200.0,210.0));
    let _padding=ui.push_style_var(StyleVar::WindowPadding([0.0,0.0]));
    ui.set_window_font_scale(SUMMARY_FONT_SCALE*CHILD_PARENT_SCALE);
    ui.child_window("archive-history").size([1200.0*s,590.0*s]).build(|| {
        let origin=ui.cursor_screen_pos();let (row,gap)=(76.0*s,8.0*s);
        if archive.follow {
            let (top,bottom)=(archive.selected as f32*(row+gap),archive.selected as f32*(row+gap)+row);let (scroll,view)=(ui.scroll_y(),ui.window_size()[1]);
            if top<scroll {ui.set_scroll_y(top);} else if bottom>scroll+view {ui.set_scroll_y(bottom-view);}
        }
        let width=ui.window_size()[0]-14.0*s;
        for (i,record) in archive.records.iter().enumerate() {
            let min=[origin[0],origin[1]+i as f32*(row+gap)];let max=[min[0]+width,min[1]+row];
            ui.set_cursor_screen_pos(min);ui.set_window_font_scale(s);
            let clicked=ui.invisible_button(format!("record-{i}"),[width,row]);
            let hover=ui.is_item_hovered();
            if hover&&moved {archive.selected=i;}
            if clicked&&ready {*action=Some(ArchiveAction::Open(record.clone()));}
            let selected=archive.selected==i;
            let draw=ui.get_window_draw_list();
            draw.add_rect(min,max,if selected{ImColor32::from_rgba(46,38,25,238)}else if hover{ImColor32::from_rgba(32,27,19,226)}else{ImColor32::from_rgba(18,16,12,214)}).filled(true).rounding(4.0*s).build();
            draw.add_rect(min,max,if selected{ImColor32::from_rgba(214,180,112,220)}else{ImColor32::from_rgba(171,143,87,60)}).rounding(4.0*s).thickness(if selected{1.6*s}else{s}).build();
            let (label,color)=if let Some(e)=record.effective_ending() {
                (e.badge(),e.accent_rgb())
            } else {
                match record.result {Outcome::Won=>("登顶",(214,172,96)),Outcome::Dead=>("倒下",(204,92,72)),Outcome::Ended=>("暂离",(140,130,110))}
            };
            let (pill_min,pill_max)=([min[0]+14.0*s,min[1]+22.0*s],[min[0]+92.0*s,min[1]+54.0*s]);
            draw.add_rect(pill_min,pill_max,ImColor32::from_rgba(color.0,color.1,color.2,50)).filled(true).rounding(16.0*s).build();
            draw.add_rect(pill_min,pill_max,ImColor32::from_rgba(color.0,color.1,color.2,220)).rounding(16.0*s).thickness(1.3*s).build();
            drop(draw);
            text([min[0]+53.0*s,min[1]+26.0*s],label,[f32::from(color.0)/255.0,f32::from(color.1)/255.0,f32::from(color.2)/255.0,1.0],0.86,0.5);
            text([min[0]+104.0*s,min[1]+12.0*s],&format!("{}  ·  第 {} 幕第 {} 层",crate::map_ui::class_name(record.class),record.act,record.layer),WHITE,1.0,0.0);
            let law=if record.law.is_empty(){"无苦难律法".to_string()}else{format!("律法 {} 分 · {}",record.law.score(),record.law.grade().unwrap_or("普通"))};
            text([min[0]+104.0*s,min[1]+44.0*s],&format!("{law}  ·  种子 {}",record.seed),MUTED,0.82,0.0);
            // 誓约名与余烬徽记
            let oaths:Vec<_>=record.oaths.iter().map(|o|format!("{} {}",o.kind.name(),ROMAN[usize::from(o.level.min(3))]).trim().to_owned()).collect();
            let mut line=crate::i18n::t(if oaths.is_empty(){"没有誓约".to_string()}else{oaths.join(" · ")});
            ui.set_window_font_scale(0.84*s);
            while ui.calc_text_size(crate::i18n::t(&line))[0]>380.0*s&&line.chars().count()>4 {let keep=line.chars().count()-2;line=line.chars().take(keep).collect::<String>();line.push('…');line=line.replace("……","…");}
            text([min[0]+520.0*s,min[1]+12.0*s],&line,if oaths.is_empty(){DIM}else{BOON},0.84,0.0);
            for (n,ember) in record.embers.iter().take(10).enumerate() {
                let at=[min[0]+(520.0+n as f32*30.0)*s,min[1]+42.0*s];
                if let Some(texture)=crate::reward_ui::ember_icon(*ember).and_then(&mut *icon) {ui.get_window_draw_list().add_image(texture,at,[at[0]+26.0*s,at[1]+26.0*s]).build();}
            }
            if record.embers.is_empty() {text([min[0]+520.0*s,min[1]+46.0*s],"没有余烬",DIM,0.8,0.0);}
            let right=max[0]-18.0*s;
            let mut when=ago(archive.now,record.time);if record.debug {when=format!("调试  ·  {when}");}
            text([right,min[1]+12.0*s],&when,MUTED,0.82,1.0);
            let fatal=journal::review(record).fatal;
            let (verdict,color)=match record.result {
                Outcome::Won=>match record.ending {
                    Some(erdtree_tower::ending::Ending::PromisedConsort)=> ("真结局 · 约定之世".to_string(),[0.96,0.88,0.60,1.0]),
                    Some(erdtree_tower::ending::Ending::Nightlord)=> ("真结局 · 永夜降临".to_string(),[0.49,0.66,1.0,1.0]),
                    _=>("三幕全部通关".to_string(),GOLD),
                },
                Outcome::Dead=>(fatal.and_then(|f|f.enemies.first().cloned()).map_or("倒在途中".into(),|name|format!("倒在 {name} 面前")),RED),
                Outcome::Ended=>("中途结算".into(),MUTED),
            };
            text([right,min[1]+44.0*s],&verdict,color,0.82,1.0);
        }
        ui.set_cursor_screen_pos([origin[0],origin[1]+archive.records.len() as f32*(row+gap)]);ui.dummy([1.0,1.0]);
        // 鼠标滚轮之外，手柄右摇杆在其他地方时也滚动
        let wheel=ui.io().mouse_wheel;
        if wheel!=0.0&&!ui.is_window_hovered() {ui.set_scroll_y((ui.scroll_y()-wheel*60.0*s).clamp(0.0,ui.scroll_max_y()));}
    });
    ui.set_window_font_scale(SUMMARY_FONT_SCALE*s);
}
#[allow(clippy::too_many_arguments)]
fn codex(ui:&Ui,archive:&mut Archive,layout:&Layout,icon:&mut dyn FnMut(u32)->Option<TextureId>,moved:bool,s:f32,ox:f32,oy:f32) {
    let p=|x:f32,y:f32|[ox+x*s,oy+y*s];
    let text=|pos:[f32;2],value:&str,color:[f32;4],scale:f32,align:f32| {
        ui.set_window_font_scale(scale*s);ui.set_cursor_screen_pos([pos[0]-ui.calc_text_size(crate::i18n::t(value))[0]*align,pos[1]]);ui.text_colored(color,crate::i18n::t(value));
    };
    archive.focus=archive.focus.min(layout.items.len().saturating_sub(1));
    ui.set_cursor_screen_pos(p(70.0,176.0));
    let _padding=ui.push_style_var(StyleVar::WindowPadding([0.0,0.0]));
    ui.set_window_font_scale(TAB_FONT_SCALE*CHILD_PARENT_SCALE);
    ui.child_window("archive-codex").size([1014.0*s,624.0*s]).build(|| {
        let origin=ui.cursor_screen_pos();let at=|x:f32,y:f32|[origin[0]+x*s,origin[1]+y*s];
        if archive.follow && let Some((_,r))=layout.items.get(archive.focus) {
            let (top,bottom,scroll,view)=((r[1]-44.0)*s,(r[1]+r[3]+12.0)*s,ui.scroll_y(),ui.window_size()[1]);
            if top<scroll {ui.set_scroll_y(top.max(0.0));} else if bottom>scroll+view {ui.set_scroll_y(bottom-view);}
        }
        for (title,y,unlocked,total) in &layout.headings {
            text(at(0.0,*y+6.0),title,GOLD,1.05,0.0);
            ui.same_line();ui.set_window_font_scale(0.82*s);ui.text_colored(MUTED,crate::i18n::t(format!("  {unlocked} / {total}")));
            let end=ui.item_rect_max();
            ui.get_window_draw_list().add_rect_filled_multicolor([end[0]+12.0*s,end[1]-9.0*s],[origin[0]+996.0*s,end[1]-8.0*s],
                ImColor32::from_rgba(214,180,112,150),ImColor32::from_rgba(214,180,112,0),ImColor32::from_rgba(214,180,112,0),ImColor32::from_rgba(214,180,112,150));
        }
        for (index,(item,r)) in layout.items.iter().enumerate() {
            let (min,max)=(at(r[0],r[1]),at(r[0]+r[2],r[1]+r[3]));
            let lit=archive.unlocked(*item);let focused=index==archive.focus;
            if moved&&ui.is_window_hovered()&&ui.is_mouse_hovering_rect(min,max) {archive.focus=index;}
            let draw=ui.get_window_draw_list();
            draw.add_rect(min,max,if focused{ImColor32::from_rgba(46,38,25,238)}else if lit{ImColor32::from_rgba(24,21,15,220)}else{ImColor32::from_rgba(14,13,11,210)}).filled(true).rounding(4.0*s).build();
            draw.add_rect(min,max,if focused{ImColor32::from_rgba(236,200,128,235)}else if lit{ImColor32::from_rgba(171,143,87,90)}else{ImColor32::from_rgba(90,80,62,70)}).rounding(4.0*s).thickness(if focused{1.8*s}else{s}).build();
            drop(draw);
            let name_color=if lit{WHITE}else{DIM};
            match *item {
                Item::Oath(i)=>{
                    let (kind,taken,best)=archive.codex.oaths[i];
                    oath_badge(ui,at(r[0]+30.0,r[1]+32.0),17.0*s,if lit{ROMAN[usize::from(best.min(3))]}else{""},lit,s);
                    text(at(r[0]+58.0,r[1]+10.0),if lit{kind.name()}else{"？？？"},name_color,0.95,0.0);
                    text(at(r[0]+58.0,r[1]+36.0),&if lit{format!("立誓 {taken} 次")}else{"未解锁".into()},MUTED,0.76,0.0);
                },
                Item::Ember(i)=>{
                    let (ember,taken)=archive.codex.embers[i];let cx=r[0]+r[2]*0.5;
                    if let Some(texture)=crate::reward_ui::ember_icon(ember).and_then(&mut *icon) {
                        let tint=if lit{255}else{38};
                        ui.get_window_draw_list().add_image(texture,at(cx-32.0,r[1]+8.0),at(cx+32.0,r[1]+72.0)).col(ImColor32::from_rgba(tint,tint,tint,255)).build();
                    }
                    let name=if lit{ember.name()}else{"？？？"};ui.set_window_font_scale(0.84*s);
                    let fit=((r[2]-10.0)*s/ui.calc_text_size(crate::i18n::t(name))[0]).min(1.0);
                    text(at(cx,r[1]+76.0),name,name_color,0.84*fit,0.5);
                    text(at(cx,r[1]+97.0),&if lit{format!("获得 {taken} 次")}else{"未解锁".into()},MUTED,0.74,0.5);
                },
                Item::Boss(i)=>{
                    let (act,key,name)=&archive.bosses[i];
                    let stats=archive.codex.boss(key);
                    let label=if lit{name.as_str()}else{"？？？"};ui.set_window_font_scale(0.9*s);
                    let fit=((r[2]-20.0)*s/ui.calc_text_size(crate::i18n::t(label))[0]).min(1.0);
                    text(at(r[0]+12.0,r[1]+7.0),label,name_color,0.9*fit,0.0);
                    let act=if *act==4{"终幕结局".to_owned()}else if *act>0{format!("第 {act} 幕")}else{String::new()};
                    let line=stats.map_or(if act.is_empty(){"未遇见".into()}else{format!("{act} · 未遇见")},|(seen,won)|format!("{act}{}击败 {won} / 交手 {seen}",if act.is_empty(){""}else{" · "}));
                    text(at(r[0]+12.0,r[1]+31.0),&line,MUTED,0.74,0.0);
                },
                Item::Affix(i)=>{
                    let name=&archive.affixes[i];let runs=archive.codex.affix(name);
                    text(at(r[0]+12.0,r[1]+12.0),if lit{name}else{"？？？"},name_color,0.88,0.0);
                    text(at(r[0]+r[2]-12.0,r[1]+15.0),&if lit{format!("{runs} 局")}else{"未获得".into()},MUTED,0.74,1.0);
                },
            }
        }
        ui.set_cursor_screen_pos(at(0.0,layout.height));ui.dummy([1.0,1.0]);
        let wheel=ui.io().mouse_wheel;
        if wheel!=0.0&&!ui.is_window_hovered() {ui.set_scroll_y((ui.scroll_y()-wheel*60.0*s).clamp(0.0,ui.scroll_max_y()));}
    });
    ui.set_window_font_scale(TAB_FONT_SCALE*s);
    // 右侧：总览与选中条目的详情
    let draw=ui.get_window_draw_list();panel(&draw,p(1104.0,176.0),p(1530.0,800.0),s);drop(draw);
    let c=&archive.codex;
    text(p(1130.0,196.0),&format!("旅程 {} 局  ·  登顶 {} 次",c.runs,c.wins),WHITE,0.95,0.0);
    let deepest=if c.runs==0{"尚无记录".to_string()}else{format!("最远 第 {} 幕第 {} 层{}",c.deepest.0,c.deepest.1,if c.best_law>0{format!(" · 律法最高 {} 分",c.best_law)}else{String::new()})};
    text(p(1130.0,226.0),&deepest,MUTED,0.84,0.0);
    text(p(1130.0,252.0),&archive.ending_line,if archive.endings_done==3{GOLD}else{BOON},0.80,0.0);
    let draw=ui.get_window_draw_list();ornament(&draw,p(1317.0,268.0),180.0*s,s);drop(draw);
    let right=ox+1508.0*s;
    let Some(&(item,_))=layout.items.get(archive.focus) else{return};
    let lit=archive.unlocked(item);
    let hint=|ui:&Ui,y:f32,unlock:&str| {
        text(p(1130.0,y),"尚未解锁",DIM,1.05,0.0);
        wrapped(ui,p(1130.0,y+36.0),right,unlock,MUTED,0.86*s);
    };
    match item {
        Item::Oath(i)=>{
            let (kind,taken,best)=c.oaths[i];
            oath_badge(ui,p(1160.0,320.0),26.0*s,if lit{ROMAN[usize::from(best.min(3))]}else{""},lit,s);
            if !lit {hint(ui,300.0,"在幕间立下这条誓约后解锁");return;}
            text(p(1202.0,300.0),kind.name(),GOLD,1.2,0.0);
            text(p(1202.0,334.0),&format!("最高等级 {} · 立誓 {taken} 次",ROMAN[usize::from(best.min(3))]),MUTED,0.84,0.0);
            wrapped(ui,p(1130.0,380.0),right,&erdtree_tower::localization::inline(&kind.boon_at(best.max(1))),BOON,0.92*s);
        },
        Item::Ember(i)=>{
            let (ember,taken)=c.embers[i];
            if let Some(texture)=crate::reward_ui::ember_icon(ember).and_then(&mut *icon) {
                let tint=if lit{255}else{38};
                ui.get_window_draw_list().add_image(texture,p(1130.0,292.0),p(1226.0,388.0)).col(ImColor32::from_rgba(tint,tint,tint,255)).build();
            }
            if !lit {hint(ui,410.0,"在普通战或精英战的奖励里选择这枚余烬后解锁");return;}
            text(p(1244.0,312.0),ember.name(),GOLD,1.15,0.0);
            text(p(1244.0,348.0),&format!("获得 {taken} 次{}",crate::reward_ui::ember_class_label(ember).map_or(String::new(),|l|format!(" · {l}"))),MUTED,0.84,0.0);
            wrapped(ui,p(1130.0,410.0),right,&erdtree_tower::localization::inline(&ember.effect()),BOON,0.92*s);
        },
        Item::Boss(i)=>{
            let (act,key,name)=&archive.bosses[i];
            let Some((seen,won))=c.boss(key) else{hint(ui,300.0,"在 Boss 战中遇到后解锁");return;};
            text(p(1130.0,300.0),name,GOLD,1.15,0.0);
            if *act>0 {text(p(1130.0,338.0),&format!("第 {act} 幕 Boss"),MUTED,0.84,0.0);}
            text(p(1130.0,380.0),&format!("交手 {seen} 次  ·  击败 {won} 次"),WHITE,0.95,0.0);
            text(p(1130.0,412.0),&format!("胜率 {}%",won*100/seen.max(1)),BOON,0.9,0.0);
        },
        Item::Affix(i)=>{
            let name=&archive.affixes[i];let runs=c.affix(name);
            if !lit {hint(ui,300.0,"获得带有这条词条的武器或防具后解锁");return;}
            text(p(1130.0,300.0),name,GOLD,1.15,0.0);
            text(p(1130.0,338.0),&format!("出现在 {runs} 局旅程中"),MUTED,0.84,0.0);
            wrapped(ui,p(1130.0,380.0),right,"武器与防具的前缀决定品质与词条数量：品质越高，词条越多、数值越大。",BOON,0.88*s);
        },
    }
    text(p(1130.0,764.0),"只统计非调试旅程，整局结束后计入",DIM,0.76,0.0);
}

const TABS:[&str;9]=["往期旅程","图鉴","传承","称号","武器偏好","防具幻化","大卢恩","铭刻","键位"];

fn keybinds_tab(ui:&Ui,archive:&mut Archive,ready:bool,s:f32,ox:f32,oy:f32) {
    use erdtree_tower::options::Hotkey;
    let p=|x:f32,y:f32|[ox+x*s,oy+y*s];
    let text=|x:f32,y:f32,value:&str,color:[f32;4],scale:f32,align:f32| {
        ui.set_window_font_scale(scale*s);
        let t=crate::i18n::t(value);
        ui.set_cursor_screen_pos([ox+x*s-ui.calc_text_size(&t)[0]*align,oy+y*s]);
        ui.text_colored(color,&t);
    };
    let left_col:[Hotkey;8]=[
        Hotkey::Map, Hotkey::Archive, Hotkey::Build, Hotkey::Chat,
        Hotkey::Suspend, Hotkey::Settle, Hotkey::Recover, Hotkey::Debug,
    ];
    let right_col:[Hotkey;7]=[
        Hotkey::PossessToggle, Hotkey::PossessPrev, Hotkey::PossessNext, Hotkey::PossessSkill,
        Hotkey::FoolCycle, Hotkey::FoolSummon, Hotkey::Skip,
    ];
    let draw_panel=|x0:f32,title:&str,items:&[Hotkey],archive:&mut Archive| {
        {
            let draw=ui.get_window_draw_list();
            panel(&draw,p(x0,172.0),p(x0+724.0,782.0),s);
        }
        text(x0+24.0,186.0,title,GOLD,1.02,0.0);
        for (i,&hk) in items.iter().enumerate() {
            let y=224.0+i as f32*67.0;
            let is_listening=archive.key_listen==Some(hk);
            let cur_short=crate::options::short_label(hk);
            let unset=crate::options::label(hk)=="None";
            {
                let draw=ui.get_window_draw_list();
                let bg=if is_listening {ImColor32::from_rgba(62,48,22,220)}else{ImColor32::from_rgba(20,18,14,175)};
                let bd=if is_listening {ImColor32::from_rgba(244,206,118,240)}else{ImColor32::from_rgba(166,142,96,72)};
                draw.add_rect(p(x0+18.0,y),p(x0+706.0,y+58.0),bg).filled(true).rounding(4.0*s).build();
                draw.add_rect(p(x0+18.0,y),p(x0+706.0,y+58.0),bd).rounding(4.0*s).thickness(s).build();
            }
            text(x0+32.0,y+8.0,hk.title(),if is_listening{GOLD}else{WHITE},0.94,0.0);
            text(x0+32.0,y+33.0,hk.hint(),DIM,0.72,0.0);

            // 清除按钮
            let clear_x=x0+474.0;
            ui.set_cursor_screen_pos(p(clear_x,y+13.0));
            ui.set_window_font_scale(s);
            let clear_clicked=!unset&&ui.invisible_button(format!("hk-clr-{}",hk.id()),[60.0*s,32.0*s])&&ready;
            let clear_hover=!unset&&ui.is_item_hovered();
            if !unset {
                let draw=ui.get_window_draw_list();
                draw.add_rect(p(clear_x,y+13.0),p(clear_x+60.0,y+45.0),if clear_hover{ImColor32::from_rgba(92,38,32,220)}else{ImColor32::from_rgba(32,26,22,190)}).filled(true).rounding(4.0*s).build();
                draw.add_rect(p(clear_x,y+13.0),p(clear_x+60.0,y+45.0),ImColor32::from_rgba(186,120,104,if clear_hover{220}else{90})).rounding(4.0*s).thickness(s).build();
                drop(draw);
                text(clear_x+30.0,y+19.0,"清除",if clear_hover{WHITE}else{MUTED},0.74,0.5);
            }
            if clear_clicked {
                archive.key_listen=None;
                if let Ok(_)=crate::options::set_key(hk,"None") {
                    archive.notice=Some((format!("已清除「{}」的按键绑定",hk.title()),ui.time()));
                    crate::sfx::play("close");
                }
            }

            // 录制键帽按钮
            let btn_x=x0+544.0;
            ui.set_cursor_screen_pos(p(btn_x,y+11.0));
            ui.set_window_font_scale(s);
            let clicked=ui.invisible_button(format!("hk-set-{}",hk.id()),[148.0*s,36.0*s])&&ready;
            let hover=ui.is_item_hovered();
            {
                let draw=ui.get_window_draw_list();
                let fill=if is_listening{ImColor32::from_rgba(104,78,28,245)}else if hover{ImColor32::from_rgba(52,44,28,235)}else{ImColor32::from_rgba(28,25,20,230)};
                let rim=if is_listening{ImColor32::from_rgba(255,222,138,255)}else if hover{ImColor32::from_rgba(232,196,122,220)}else{ImColor32::from_rgba(176,148,98,135)};
                draw.add_rect(p(btn_x,y+11.0),p(btn_x+148.0,y+47.0),fill).filled(true).rounding(4.0*s).build();
                draw.add_rect(p(btn_x,y+11.0),p(btn_x+148.0,y+47.0),rim).rounding(4.0*s).thickness(if is_listening{1.6}else{1.0}*s).build();
            }
            let btn_lbl=if is_listening{"请按键…"}else{cur_short};
            text(btn_x+74.0,y+18.0,btn_lbl,if is_listening{GOLD}else if unset{DIM}else{WHITE},0.88,0.5);
            if clicked {
                archive.key_listen=if is_listening{None}else{Some(hk)};
                crate::sfx::play("hover");
            }
        }
    };
    draw_panel(60.0,"通用与联机按键",&left_col,archive);
    draw_panel(816.0,"愚者变身 / 影牌与调试按键",&right_col,archive);

    // 右栏底部：恢复全部默认按钮
    let rx=816.0+474.0;
    let ry=722.0;
    ui.set_cursor_screen_pos(p(rx,ry));
    ui.set_window_font_scale(s);
    let reset_clicked=ui.invisible_button("hk-reset-all",[218.0*s,40.0*s])&&ready;
    let reset_hover=ui.is_item_hovered();
    {
        let draw=ui.get_window_draw_list();
        draw.add_rect(p(rx,ry),p(rx+218.0,ry+40.0),if reset_hover{ImColor32::from_rgba(78,58,28,235)}else{ImColor32::from_rgba(32,27,20,220)}).filled(true).rounding(4.0*s).build();
        draw.add_rect(p(rx,ry),p(rx+218.0,ry+40.0),ImColor32::from_rgba(216,180,108,if reset_hover{240}else{140})).rounding(4.0*s).thickness(s).build();
    }
    text(rx+109.0,ry+10.0,"恢复全部默认键位",if reset_hover{GOLD}else{WHITE},0.84,0.5);
    if reset_clicked {
        archive.key_listen=None;
        match crate::options::reset_all_keys() {
            Ok(())=>{archive.notice=Some(("已将全部键位恢复为默认设置（立即生效）".into(),ui.time()));crate::sfx::play("confirm");}
            Err(e)=>{archive.notice=Some((e,ui.time()));crate::sfx::play("close");}
        }
    }
    if let Some((msg,at))=&archive.notice && ui.time()-at<4.0 {
        text(800.0,796.0,msg,GOLD,0.88,0.5);
    }
}
pub fn title_style(style:erdtree_tower::titles::Style)->crate::fancy_text::Style {
    use crate::fancy_text::Effect;use erdtree_tower::titles::Style as T;
    let (color,accent)=style.colors();let rgb=|c:u32|[(c>>16) as u8,(c>>8) as u8,c as u8];
    let effect=match style {T::Ash|T::Frost=>Effect::Pulse,T::Gold|T::Moon=>Effect::Shimmer,T::Ember=>Effect::Wave,T::Blood=>Effect::Jitter,T::Star=>Effect::Gradient};
    crate::fancy_text::Style{color:rgb(color),accent:rgb(accent),effect,glow:style!=T::Ash}
}
/// 戴上第 row 个称号；已经戴着时摘下
fn wear(archive:&mut Archive,row:usize,now:f64) {
    let Some(title)=erdtree_tower::titles::listed(&archive.titles).nth(row) else{return;};
    let Some((owner,_))=archive.legacy else{archive.notice=Some(("载入角色后才能佩戴称号".into(),now));return;};
    if !archive.titles.contains(&title.id) {archive.notice=Some((format!("尚未解锁：{}",title.unlock),now));return;}
    let id=if crate::name_tags::worn()==title.id {0}else{title.id};
    archive.notice=Some((match crate::name_tags::choose(owner,id) {Ok(())=>if id==0 {"已摘下称号".into()}else{format!("已佩戴「{}」",title.text)},Err(error)=>error},now));
}
#[allow(clippy::too_many_arguments)]
fn titles(ui:&Ui,archive:&mut Archive,moved:bool,ready:bool,s:f32,ox:f32,oy:f32) {
    let p=|x:f32,y:f32|[ox+x*s,oy+y*s];
    let text=|x:f32,y:f32,value:&str,color:[f32;4],scale:f32,align:f32| {
        ui.set_window_font_scale(scale*s);ui.set_cursor_screen_pos([ox+x*s-ui.calc_text_size(crate::i18n::t(value))[0]*align,oy+y*s]);ui.text_colored(color,crate::i18n::t(value));
    };
    let worn=crate::name_tags::worn();
    let listed:Vec<_>=erdtree_tower::titles::listed(&archive.titles).collect();
    text(800.0,176.0,&format!("已解锁 {} / {}",archive.titles.len(),listed.len()),MUTED,0.9,0.5);
    ui.set_cursor_screen_pos(p(396.0,210.0));
    let _padding=ui.push_style_var(StyleVar::WindowPadding([0.0,0.0]));
    ui.set_window_font_scale(CHILD_PARENT_SCALE);
    ui.child_window("archive-titles").size([824.0*s,558.0*s]).build(|| {
        let origin=ui.cursor_screen_pos();
        let (row_h,gap)=(50.0*s,6.0*s);
        if archive.follow && !listed.is_empty() {
            let row=archive.title_row.min(listed.len()-1);
            let (top,bottom)=(row as f32*(row_h+gap),row as f32*(row_h+gap)+row_h);
            let (scroll,view)=(ui.scroll_y(),ui.window_size()[1]);
            if top<scroll {ui.set_scroll_y(top);} else if bottom>scroll+view {ui.set_scroll_y(bottom-view);}
        }
        for (row,title) in listed.iter().enumerate() {
            let min=[origin[0]+4.0*s,origin[1]+row as f32*(row_h+gap)];
            let max=[min[0]+800.0*s,min[1]+row_h];
            let lit=archive.titles.contains(&title.id);
            ui.set_cursor_screen_pos(min);ui.set_window_font_scale(s);
            if ui.invisible_button(format!("title-{row}"),[800.0*s,row_h])&&ready {archive.title_row=row;wear(archive,row,ui.time());}
            if ui.is_item_hovered()&&moved {archive.title_row=row;}
            let focus=archive.title_row==row;
            let draw=ui.get_window_draw_list();
            draw.add_rect(min,max,ImColor32::from_rgba(24,20,16,if focus{220}else{150})).filled(true).rounding(6.0*s).build();
            if focus||worn==title.id {draw.add_rect(min,max,ImColor32::from_rgba(214,180,112,if worn==title.id{240}else{140})).rounding(6.0*s).thickness(if worn==title.id{2.5}else{1.5}*s).build();}
            drop(draw);
            let text_at=|pos:[f32;2],value:&str,color:[f32;4],scale:f32,align:f32| {
                ui.set_window_font_scale(scale*s);ui.set_cursor_screen_pos([pos[0]-ui.calc_text_size(crate::i18n::t(value))[0]*align,pos[1]]);ui.text_colored(color,crate::i18n::t(value));
            };
            if lit {crate::fancy_text::draw(crate::fancy_text::Layer::Window,[min[0]+28.0*s,min[1]+11.0*s],27.0*s,title.text,&title_style(title.style),ui.time() as f32,1.0);}
            else {text_at([min[0]+28.0*s,min[1]+12.0*s],"？？？",DIM,1.1,0.0);}
            text_at([min[0]+240.0*s,min[1]+15.0*s],title.unlock,if lit{WHITE}else{MUTED},0.86,0.0);
            let (note,color)=if worn==title.id {("佩戴中",GOLD)}else if lit {(title.style.name(),MUTED)}else{("未解锁",DIM)};
            text_at([min[0]+776.0*s,min[1]+15.0*s],note,color,0.86,1.0);
        }
        ui.set_cursor_screen_pos([origin[0],origin[1]+listed.len() as f32*(row_h+gap)]);ui.dummy([1.0,1.0]);
        let wheel=ui.io().mouse_wheel;
        if wheel!=0.0&&!ui.is_window_hovered() {ui.set_scroll_y((ui.scroll_y()-wheel*60.0*s).clamp(0.0,ui.scroll_max_y()));}
    });
    ui.set_window_font_scale(s);
    if let Some((notice,at))=&archive.notice {if ui.time()-at<3.0 {text(800.0,780.0,notice,GOLD,0.9,0.5);}}
}
/// 传承页的按键：职业列表上下切换职业，右移进入护符列表，上下选择、A 选用
use crate::weapon_ui::{WEAPON_GROUPS,WeaponAction,weapon_rows};
fn set_weapon_class(archive:&mut Archive,index:usize) {
    archive.class=index;archive.follow=true;archive.notice=None;
}
fn set_weapon_group(archive:&mut Archive,group:usize) {archive.weapon_group=group;archive.weapon_row=weapon_rows(group)[0];}
fn train_weapon(archive:&mut Archive,upgrade:bool,now:f64) {
    let Some((owner,_))=archive.legacy.as_ref() else {archive.notice=Some(("请先载入角色".into(),now));return;};
    let owner=*owner;let mut data=crate::legacy::load(owner);
    let selected=archive.weapon_row.checked_sub(1).and_then(|i|erdtree_tower::weapon_training::TYPES.get(i)).map(|&(id,_)|id);
    let class=Class::PLAYABLE[archive.class];
    let result=selected.ok_or("请先选择要升级的武器类型").and_then(|kind|
        if upgrade {data.upgrade_training_for(class,kind)}else{data.training.toggle_for(class,kind)});
    let result=result.map_err(str::to_owned).and_then(|_|crate::legacy::save(owner,&data));
    let message=match result {
        Ok(())=>{archive.legacy=Some((owner,data));if upgrade {"升级成功，下一局生效"}else{"偏好已保存，下一局生效"}.to_string()},
        Err(error)=>error,
    };
    archive.notice=Some((message,now));
}
#[allow(clippy::too_many_arguments)]
fn weapons(ui:&Ui,archive:&mut Archive,icon:&mut dyn FnMut(u32)->Option<TextureId>,ready:bool,s:f32,ox:f32,oy:f32) {
    let Some((_,data))=archive.legacy.clone() else {
        ui.set_window_font_scale(s);ui.set_cursor_screen_pos([ox+600.0*s,oy+430.0*s]);ui.text_colored(DIM,crate::i18n::t("载入角色后才能设置武器偏好"));return;
    };
    let now=ui.time();
    let notice=archive.notice.as_ref().filter(|(_,at)|now-at<4.0).map(|(message,_)|message.clone());
    match crate::weapon_ui::draw(ui,&data,Class::PLAYABLE[archive.class],archive.weapon_group,archive.weapon_row,notice.as_deref(),icon,ready,s,ox,oy) {
        Some(WeaponAction::Class(index))=>set_weapon_class(archive,index),
        Some(WeaponAction::Group(group))=>set_weapon_group(archive,group),
        Some(WeaponAction::Row(row))=>archive.weapon_row=row,
        Some(WeaponAction::Upgrade)=>train_weapon(archive,true,now),
        Some(WeaponAction::Toggle)=>train_weapon(archive,false,now),
        None=>{},
    }
}
fn legacy_keys(archive:&mut Archive,pressed:&dyn Fn(&[Key])->bool,pressed_once:&dyn Fn(&[Key])->bool,now:f64) {
    if archive.legacy.is_none() {return;}
    let (left,right,up,down)=(pressed(&[Key::LeftArrow,Key::A,Key::GamepadDpadLeft]),pressed(&[Key::RightArrow,Key::D,Key::GamepadDpadRight]),
        pressed(&[Key::UpArrow,Key::W,Key::GamepadDpadUp]),pressed(&[Key::DownArrow,Key::S,Key::GamepadDpadDown]));
    if archive.column==0 {
        if up||down {archive.follow=true;}
        if up {archive.class=(archive.class+Class::PLAYABLE.len()-1)%Class::PLAYABLE.len();}
        if down {archive.class=(archive.class+1)%Class::PLAYABLE.len();}
        if right||pressed_once(&[Key::Enter,Key::GamepadFaceDown]) {archive.column=1;}
    } else {
        if left {archive.column=0;archive.follow=true;}
        if up {archive.talent=archive.talent.saturating_sub(1);}
        if down {archive.talent=(archive.talent+1).min(4);}
        if pressed_once(&[Key::Enter,Key::GamepadFaceDown]) {choose(archive,archive.talent,now);}
    }
}
fn choose(archive:&mut Archive,index:usize,now:f64) {
    let class=Class::PLAYABLE[archive.class];let talisman=heritage::talismans(class)[index];
    let Some((owner,legacy))=&mut archive.legacy else{return};
    let result=legacy.get_mut(class).choose(class,talisman).map_err(str::to_owned).and_then(|_|crate::legacy::save(*owner,legacy));
    let name=crate::reward_ui::talisman_description(talisman).0;
    archive.notice=Some((match result {Ok(())=>format!("下一局以「{name}」开局"),Err(error)=>error},now));
}
/// 熟练度进度条
fn bar(ui:&Ui,min:[f32;2],max:[f32;2],fill:f32,s:f32) {
    let draw=ui.get_window_draw_list();
    draw.add_rect(min,max,ImColor32::from_rgba(56,50,40,230)).filled(true).rounding(3.0*s).build();
    if fill>0.0 {draw.add_rect_filled_multicolor(min,[min[0]+(max[0]-min[0])*fill.min(1.0),max[1]],ImColor32::from_rgba(150,110,60,255),ImColor32::from_rgba(222,180,98,255),ImColor32::from_rgba(222,180,98,255),ImColor32::from_rgba(150,110,60,255));}
}
const CLASS_STEP:f32=90.0;
const CLASS_VIEW:f32=6.0*CLASS_STEP;
fn class_scroll(selected:usize,scroll:f32)->f32 {
    let top=selected as f32*CLASS_STEP;
    scroll.clamp((top+CLASS_STEP-CLASS_VIEW).max(0.0),top)
}

#[allow(clippy::too_many_arguments)]
fn legacy(ui:&Ui,archive:&mut Archive,icon:&mut dyn FnMut(u32)->Option<TextureId>,moved:bool,ready:bool,s:f32,ox:f32,oy:f32) {
    let p=|x:f32,y:f32|[ox+x*s,oy+y*s];
    let text=|x:f32,y:f32,value:&str,color:[f32;4],scale:f32,align:f32| {
        ui.set_window_font_scale(scale*s);ui.set_cursor_screen_pos([ox+x*s-ui.calc_text_size(crate::i18n::t(value))[0]*align,oy+y*s]);ui.text_colored(color,crate::i18n::t(value));
    };
    let Some((_,data))=archive.legacy.clone() else {
        text(800.0,460.0,"载入角色后才能查看职业传承",DIM,1.0,0.5);return;
    };
    let now=ui.time();
    // 标题固定，只滚动职业和熟练度。
    let draw=ui.get_window_draw_list();panel(&draw,p(70.0,176.0),p(430.0,800.0),s);drop(draw);
    text(250.0,190.0,"职  业",GOLD,1.05,0.5);
    {
        use hudhook::imgui::StyleColor;
        let _padding=ui.push_style_var(StyleVar::WindowPadding([0.0,0.0]));
        let _width=ui.push_style_var(StyleVar::ScrollbarSize(12.0*s));
        let _rounding=ui.push_style_var(StyleVar::ScrollbarRounding(3.0*s));
        let _colors=[
            ui.push_style_color(StyleColor::ChildBg,[0.0;4]),
            ui.push_style_color(StyleColor::ScrollbarBg,[0.18,0.15,0.11,0.65]),
            ui.push_style_color(StyleColor::ScrollbarGrab,[0.62,0.48,0.25,0.85]),
            ui.push_style_color(StyleColor::ScrollbarGrabHovered,[0.82,0.66,0.36,1.0]),
            ui.push_style_color(StyleColor::ScrollbarGrabActive,GOLD),
        ];
        ui.set_window_font_scale(1.0);
        ui.set_cursor_screen_pos(p(84.0,225.0));
        ui.child_window("##legacy-classes").size([338.0*s,CLASS_VIEW*s])
            .content_size([0.0,Class::PLAYABLE.len() as f32*CLASS_STEP*s])
            .flags(WindowFlags::NO_NAV).build(|| {
                let scroll=ui.scroll_y()/s;
                if archive.follow {ui.set_scroll_y(class_scroll(archive.class,scroll)*s);}
                for (i,class) in Class::PLAYABLE.iter().enumerate() {
                    let y=245.0+i as f32*CLASS_STEP-scroll;let entry=data.get(*class);let (level,into,need)=entry.progress();
                    let (min,max)=(p(88.0,y),p(404.0,y+50.0));
                    ui.set_cursor_screen_pos(min);ui.set_window_font_scale(s);
                    if ui.invisible_button(format!("class-{i}"),[max[0]-min[0],max[1]-min[1]])&&ready {archive.class=i;archive.column=0;ui.set_scroll_y(class_scroll(i,scroll)*s);}
                    let selected=archive.class==i;let hover=ui.is_item_hovered();
                    let draw=ui.get_window_draw_list();
                    if selected||hover {draw.add_rect(min,max,if selected{ImColor32::from_rgba(46,38,25,238)}else{ImColor32::from_rgba(30,26,19,220)}).filled(true).rounding(4.0*s).build();}
                    if selected {draw.add_rect(min,max,if archive.column==0{ImColor32::from_rgba(236,200,128,235)}else{ImColor32::from_rgba(171,143,87,140)}).rounding(4.0*s).thickness(1.5*s).build();}
                    drop(draw);
                    text(104.0,y+6.0,crate::map_ui::class_name(*class),if selected{GOLD}else{WHITE},0.95,0.0);
                    let unlocked=heritage::UNLOCKS.iter().filter(|l|level>=**l).count();
                    text(388.0,y+7.0,&format!("Lv {level} · 护符 {}/{}",unlocked+1,heritage::UNLOCKS.len()+1),if unlocked>0{BOON}else{MUTED},0.8,1.0);
                    bar(ui,p(104.0,y+36.0),p(388.0,y+40.0),if need==0{1.0}else{into as f32/need as f32},s);
                }
            });
    }
    // 右上：选中职业的熟练度与当前开局护符
    let class=Class::PLAYABLE[archive.class];let entry=data.get(class);let (level,into,need)=entry.progress();
    let chosen=entry.chosen(class);
    let draw=ui.get_window_draw_list();panel(&draw,p(450.0,176.0),p(1530.0,300.0),s);drop(draw);
    text(478.0,190.0,crate::map_ui::class_name(class),GOLD,1.5,0.0);
    text(478.0,240.0,&format!("熟练度 Lv {level}{}",if need==0{"（已满级）".to_string()}else{format!("  ·  {into} / {need}")}),WHITE,0.92,0.0);
    bar(ui,p(478.0,272.0),p(1000.0,278.0),if need==0{1.0}else{into as f32/need as f32},s);
    text(1500.0,196.0,"下一局的开局护符",MUTED,0.84,1.0);
    text(1500.0,224.0,&crate::reward_ui::talisman_description(chosen).0,GOLD,1.2,1.0);
    if let Some((message,at))=&archive.notice && now-at<2.5 {text(1500.0,264.0,message,BOON,0.84,1.0);}
    // 可选的开局护符：职业默认护符与四枚按熟练度解锁的护符
    for (i,talisman) in heritage::talismans(class).into_iter().enumerate() {
        let y=316.0+i as f32*96.0;let (min,max)=(p(450.0,y),p(1530.0,y+88.0));
        ui.set_cursor_screen_pos(min);ui.set_window_font_scale(s);
        let clicked=ui.invisible_button(format!("talisman-{i}"),[max[0]-min[0],max[1]-min[1]]);
        if ui.is_item_hovered()&&moved {archive.talent=i;archive.column=1;}
        if clicked&&ready {archive.talent=i;archive.column=1;choose(archive,i,now);}
        let required=heritage::unlock_level(i);let locked=level<required;let picked=talisman==chosen;let focused=archive.column==1&&archive.talent==i;
        let draw=ui.get_window_draw_list();
        draw.add_rect(min,max,if focused{ImColor32::from_rgba(46,38,25,238)}else if locked{ImColor32::from_rgba(14,13,11,210)}else{ImColor32::from_rgba(22,19,14,226)}).filled(true).rounding(4.0*s).build();
        draw.add_rect(min,max,if focused{ImColor32::from_rgba(236,200,128,235)}else if picked{ImColor32::from_rgba(214,180,112,170)}else{ImColor32::from_rgba(90,80,62,90)}).rounding(4.0*s).thickness(if focused||picked{1.8*s}else{s}).build();
        draw.add_rect(p(468.0,y+12.0),p(532.0,y+76.0),ImColor32::from_rgba(0,0,0,150)).filled(true).rounding(4.0*s).build();
        if let Some(texture)=crate::reward_ui::talisman_icon(talisman).and_then(&mut *icon) {
            let tint=if locked{60}else{255};
            draw.add_image(texture,p(470.0,y+14.0),p(530.0,y+74.0)).col(ImColor32::from_rgba(tint,tint,tint,255)).build();
        }
        drop(draw);
        let (name,info)=crate::reward_ui::talisman_description(talisman);
        text(552.0,y+12.0,&name,if locked{DIM}else if picked{GOLD}else{WHITE},1.05,0.0);
        let info=info.lines().next().unwrap_or("").to_owned();
        wrapped(ui,p(552.0,y+44.0),ox+1330.0*s,&info,if locked{DIM}else{BOON},0.84*s);
        let (status,color)=if picked {("已选用",GOLD)} else if locked {(if i==0 {""}else{"未解锁"},RED)} else if focused {("选用  [A]",GOLD)} else {("",MUTED)};
        if !status.is_empty() {text(1506.0,y+16.0,status,color,0.9,1.0);}
        let unlock=if i==0 {"默认".to_string()}else{format!("熟练度 Lv {required} 解锁")};
        text(1506.0,y+50.0,&unlock,if locked{RED}else{DIM},0.78,1.0);
    }
}
fn great_rune_choice(row:usize)->Option<&'static heritage::GreatRune> {row.checked_sub(1).and_then(|i|heritage::GREAT_RUNES.get(i))}
fn choose_great_rune(archive:&mut Archive,row:usize,now:f64) {
    let Some((owner,_))=archive.legacy.as_ref() else {archive.notice=Some(("载入角色后才能选择大卢恩".into(),now));return;};
    let owner=*owner;
    let chosen=great_rune_choice(row);
    let id=chosen.map_or(0,|r|r.id);
    let mut data=crate::legacy::load(owner);
    let result=data.choose_great_rune(id).map_err(str::to_owned).and_then(|_|crate::legacy::save(owner,&data));
    archive.notice=Some((match result {
        Ok(())=>{
            archive.legacy=Some((owner,data));
            match chosen {Some(r)=>format!("下一局将携带并装备「{}」",r.name),None=>"下一局不携带大卢恩".into()}
        },
        Err(error)=>error,
    },now));
}
#[allow(clippy::too_many_arguments)]
/// 大卢恩：6 枚大卢恩排成 3×2 卡片（GPT 绘制的卢恩图，贴图 991060+序号），「不携带」放在标题右侧
const GREAT_RUNE_ICON_BASE:u32=991060;
fn great_rune_accent(id:u32)->[u8;3] {
    match id {191=>[236,196,104],192=>[222,96,72],193=>[196,166,108],194=>[232,112,52],195=>[204,42,52],196=>[222,86,86],_=>[200,180,130]}
}
fn great_runes(ui:&Ui,archive:&mut Archive,icon:&mut dyn FnMut(u32)->Option<TextureId>,moved:bool,ready:bool,s:f32,ox:f32,oy:f32) {
    let p=|x:f32,y:f32|[ox+x*s,oy+y*s];
    let text=|x:f32,y:f32,value:&str,color:[f32;4],scale:f32,align:f32| {
        ui.set_window_font_scale(scale*s);ui.set_cursor_screen_pos([ox+x*s-ui.calc_text_size(crate::i18n::t(value))[0]*align,oy+y*s]);ui.text_colored(color,crate::i18n::t(value));
    };
    let Some((_,data))=archive.legacy.clone() else {
        text(800.0,460.0,"载入角色后才能选择大卢恩",DIM,1.0,0.5);return;
    };
    let current=heritage::great_rune(data.great_rune).map_or("不携带大卢恩",|r|r.name);
    text(160.0,176.0,"下一局开局装备：",MUTED,0.9,0.0);
    ui.set_window_font_scale(0.9*s);let w=ui.calc_text_size(crate::i18n::t("下一局开局装备："))[0]/s;
    text(160.0+w,176.0,current,GOLD,0.9,0.0);
    // 不携带
    {
        let (x,y,w,h)=(1240.0,168.0,200.0,38.0);
        ui.set_cursor_screen_pos(p(x,y));ui.set_window_font_scale(s);
        if ui.invisible_button("great-rune-0",[w*s,h*s])&&ready {archive.rune_row=0;choose_great_rune(archive,0,ui.time());}
        if ui.is_item_hovered()&&moved {archive.rune_row=0;}
        let (focus,on)=(archive.rune_row==0,data.great_rune==0);
        let draw=ui.get_window_draw_list();
        draw.add_rect(p(x,y),p(x+w,y+h),ImColor32::from_rgba(24,20,16,if focus{230}else{170})).filled(true).rounding(4.0*s).build();
        draw.add_rect(p(x,y),p(x+w,y+h),ImColor32::from_rgba(214,180,112,if on{240}else if focus{150}else{50})).rounding(4.0*s).thickness(if on{2.0}else{1.2}*s).build();
        drop(draw);
        text(x+w*0.5,y+9.0,"不携带大卢恩",if on{GOLD}else if focus{WHITE}else{MUTED},0.82,0.5);
    }
    for (i,rune) in heritage::GREAT_RUNES.iter().enumerate() {
        let row=i+1;let (x,y,w,h)=(160.0+(i%3) as f32*440.0,222.0+(i/3) as f32*290.0,400.0,270.0);
        ui.set_cursor_screen_pos(p(x,y));ui.set_window_font_scale(s);
        if ui.invisible_button(format!("great-rune-{row}"),[w*s,h*s])&&ready {archive.rune_row=row;choose_great_rune(archive,row,ui.time());}
        if ui.is_item_hovered()&&moved {archive.rune_row=row;}
        let (focus,on)=(archive.rune_row==row,data.great_rune==rune.id);
        let ac=great_rune_accent(rune.id);
        let draw=ui.get_window_draw_list();
        draw.add_rect_filled_multicolor(p(x,y),p(x+w,y+h),ImColor32::from_rgba(24,20,15,232),ImColor32::from_rgba(24,20,15,232),ImColor32::from_rgba(10,9,7,240),ImColor32::from_rgba(10,9,7,240));
        // 卢恩背后的光晕
        let glow=if on{1.0}else if focus{0.75}else{0.45};
        for (k,r) in [(0,92.0),(1,70.0),(2,50.0)] {
            draw.add_circle(p(x+w*0.5,y+100.0),r*s,ImColor32::from_rgba(ac[0],ac[1],ac[2],((10+k*8) as f32*glow) as u8)).filled(true).num_segments(40).build();
        }
        if let Some(tex)=icon(GREAT_RUNE_ICON_BASE+i as u32) {
            let light=if on||focus{255}else{185};
            draw.add_image(tex,p(x+w*0.5-82.0,y+18.0),p(x+w*0.5+82.0,y+182.0)).col(ImColor32::from_rgba(light,light,light,255)).build();
        } else {
            let (cx,cy,r)=(x+w*0.5,y+100.0,52.0);
            draw.add_polyline(vec![p(cx,cy-r),p(cx+r*0.7,cy),p(cx,cy+r),p(cx-r*0.7,cy)],ImColor32::from_rgba(ac[0],ac[1],ac[2],200)).filled(true).build();
        }
        let border=if on {ImColor32::from_rgba(214,180,112,245)} else if focus {ImColor32::from_rgba(214,180,112,150)} else {ImColor32::from_rgba(214,180,112,40)};
        draw.add_rect(p(x,y),p(x+w,y+h),border).thickness(if on{2.4}else{1.2}*s).build();
        draw.add_rect(p(x,y),p(x+w,y+4.0),ImColor32::from_rgba(ac[0],ac[1],ac[2],if on{240}else{110})).filled(true).build();
        if on {
            // 已选用：顶部角标
            draw.add_polyline(vec![p(x+w-86.0,y),p(x+w,y),p(x+w,y+30.0),p(x+w-86.0,y+30.0),p(x+w-74.0,y+15.0)],ImColor32::from_rgba(150,118,58,240)).filled(true).build();
        }
        drop(draw);
        if on {text(x+w-38.0,y+6.0,"已选用",[0.12,0.09,0.05,1.0],0.72,0.5);}
        text(x+w*0.5,y+192.0,rune.name,if on{GOLD}else if focus{WHITE}else{MUTED},1.04,0.5);
        text(x+w*0.5,y+224.0,rune.summary,if on{[0.86,0.8,0.64,1.0]}else{DIM},0.76,0.5);
        if focus&&!on {text(x+w*0.5,y+248.0,"点击或按确认选用",MUTED,0.62,0.5);}
    }
    if let Some((notice,at))=&archive.notice {if ui.time()-at<3.0 {text(800.0,806.0,notice,GOLD,0.9,0.5);}}
}
#[cfg(test)]
mod tests {
    #[test]
    fn class_scroll_reveals_last_row_and_wraps_back_to_first() {
        let last=Class::PLAYABLE.len()-1;
        let bottom=class_scroll(last,0.0);
        assert!(bottom>0.0);
        assert_eq!(bottom+CLASS_VIEW,(last+1) as f32*CLASS_STEP);
        assert_eq!(class_scroll(last-1,bottom),bottom);
        assert_eq!(class_scroll(0,bottom),0.0);
    }
    use super::*;
    #[test]
    fn weapon_categories_cover_every_type_once_and_have_icons() {
        let mut rows=Vec::new();
        for group in 0..WEAPON_GROUPS.len() {
            let current=weapon_rows(group);assert!(!current.is_empty()&&current.len()<=12);
            rows.extend(current);
        }
        rows.sort_unstable();
        assert_eq!(rows,(1..=erdtree_tower::weapon_training::TYPES.len()).collect::<Vec<_>>());
        for &(kind,name) in erdtree_tower::weapon_training::TYPES {
            assert!(crate::reward_ui::weapon_type_icon(kind).is_some(),"{name} missing icon");
        }
        let mut archive=Archive::new(vec![]);
        for group in 0..WEAPON_GROUPS.len(){set_weapon_group(&mut archive,group);assert!(weapon_rows(group).contains(&archive.weapon_row));}
    }
    #[test]
    fn great_rune_list_starts_with_none_and_covers_all_runes() {
        assert!(great_rune_choice(0).is_none());
        for (row,rune) in heritage::GREAT_RUNES.iter().enumerate() {assert_eq!(great_rune_choice(row+1).unwrap().id,rune.id);}
        assert!(great_rune_choice(heritage::GREAT_RUNES.len()+1).is_none());
    }
    #[test]
    fn progression_opens_legacy_with_class_focus_without_changing_archive_default() {
        let archive=Archive::new(vec![]);
        let progression=Archive::progression(vec![]);
        assert_eq!(archive.tab,0);
        assert_eq!((progression.tab,progression.column),(2,0));
        assert_eq!(progression.class,archive.class);
    }
    #[test]
    fn relative_times_read_naturally() {
        assert_eq!(ago(1000,0),"");
        assert_eq!((ago(1000,990),ago(4000,1000),ago(20_000,1000),ago(100_000,1000)),("刚刚".into(),"50 分钟前".into(),"5 小时前".into(),"1 天前".into()));
    }
    #[test]
    fn codex_navigation_moves_between_neighbours() {
        let items=vec![(Item::Oath(0),[0.0,0.0,100.0,50.0]),(Item::Oath(1),[108.0,0.0,100.0,50.0]),(Item::Oath(2),[0.0,58.0,100.0,50.0]),(Item::Ember(0),[0.0,140.0,80.0,80.0])];
        assert_eq!((step(&items,0,1.0,0.0),step(&items,0,0.0,1.0),step(&items,2,0.0,1.0),step(&items,1,0.0,1.0)),(1,2,3,2));
        assert_eq!(step(&items,0,-1.0,0.0),0,"no neighbour keeps the focus");
    }
}
