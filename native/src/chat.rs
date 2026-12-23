use std::{collections::VecDeque,sync::{Arc,Mutex,Weak},time::{Duration,Instant}};
use hudhook::imgui::{Condition,Key,Ui,StyleColor};
use erdtree_tower::{localization,party_game::Config};

const LIMIT:usize=120;
const CHAT_SCALE:f32=1.2;
fn preview_line(line:&str)->std::borrow::Cow<'_,str>{
    match line.char_indices().nth(33){
        Some((end,_)) if line[end..].chars().nth(1).is_some()=>format!("{}…",&line[..end]).into(),
        _=>line.into(),
    }
}
const INTERVAL:Duration=Duration::from_millis(650);
enum Source {Off,Preview(Arc<Mutex<Channel>>),Party(Weak<Mutex<Channel>>)}
static CURRENT:Mutex<Source>=Mutex::new(Source::Off);

impl Source {
    fn update(&mut self,party:Option<&Arc<Mutex<Channel>>>,preview:bool){
        if let Some(channel)=party{*self=Self::Party(Arc::downgrade(channel));}
        else if !preview{*self=Self::Off;}
        else if !matches!(self,Self::Preview(_)){
            *self=Self::Preview(Arc::new(Mutex::new(Channel{preview:true,..Default::default()})));
        }
    }
    fn channel(&self)->Option<Arc<Mutex<Channel>>>{
        match self{Self::Off=>None,Self::Preview(c)=>Some(c.clone()),Self::Party(c)=>c.upgrade()}
    }
}

fn tr(zh:&'static str,tw:&'static str,en:&'static str)->&'static str{
    if localization::english(){en}else if localization::traditional(){tw}else{zh}
}

pub fn publish(channel:Option<&Arc<Mutex<Channel>>>,preview:bool) {
    if let Ok(mut slot)=CURRENT.lock(){
        slot.update(channel,preview);
    }
}

pub fn clean(text:&str)->String {
    text.chars().filter(|c|!c.is_control()&&!matches!(*c,'\u{061c}'|'\u{200b}'..='\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2060}'..='\u{206f}'|'\u{feff}'))
        .take(LIMIT).collect::<String>().trim().to_owned()
}

pub fn line(config:&Config,id:u64,text:&str)->String {
    let role=if id==config.player{tr("我","我","Me").into()}
        else if id==config.host{tr("房主","房主","Host").into()}
        else{format!("{} {:04}",tr("队友","隊友","Ally"),id%10000)};
    let name=if id==config.player{String::new()}else{
        crate::seamless::player_name(id).map(|s|clean(&s).chars().take(18).collect()).unwrap_or_default()
    };
    format!("[{role}] {name}  {text}")
}

#[derive(Default)]
pub struct Channel {
    preview:bool,
    pub pending:Option<String>,
    lines:VecDeque<(Instant,String)>,
    last:Vec<(u64,Instant)>,
    sent:Option<Instant>,
}
impl Channel {
    pub fn failed(&mut self){self.push(tr("队伍消息发送失败","隊伍訊息傳送失敗","Party message failed to send").into());}
    pub fn push(&mut self,line:String){
        if self.lines.len()>=50{self.lines.pop_front();}
        self.lines.push_back((Instant::now(),line));
    }
    pub fn accept(&mut self,id:u64,line:&str)->bool{
        self.last.retain(|(_,at)|at.elapsed()<INTERVAL);
        if self.last.len()>=16||self.last.iter().any(|(p,_)|*p==id){return false;}
        self.last.push((id,Instant::now()));
        self.push(line.to_owned());
        true
    }
    fn seed_preview(&mut self){
        if self.preview&&self.lines.is_empty(){
            self.push(tr("[房主] 阿树  门口集合，等大家到齐再开","[房主] 阿樹  門口集合，等大家到齊再開","[Host] Ash  Meet at the gate. Wait for everyone.").into());
            self.push(tr("[队友] 夜雨  收到","[隊友] 夜雨  收到","[Ally] Rain  On my way.").into());
        }
    }
    fn submit(&mut self,text:String)->bool{
        if self.pending.is_some()||self.sent.is_some_and(|t|t.elapsed()<INTERVAL){return false;}
        if self.preview{self.push(format!("[{}]  {text}",tr("我","我","Me")));}
        else{self.pending=Some(text);}
        self.sent=Some(Instant::now());
        true
    }
}

#[derive(Default)]
pub struct Panel {
    session:Weak<Mutex<Channel>>,
    open:bool,
    draft:String,
    focus:bool,
    notice:Option<Instant>,
    newest:Option<Instant>,
}
fn anchor([w,h]:[f32;2])->[f32;2]{[w*0.995,h*0.5]}

impl Panel {
    pub fn blur(&mut self){
        self.open=false;self.draft.clear();crate::input::chat_capture(false);
    }
    pub fn draw(&mut self,ui:&Ui)->bool{
        let current=CURRENT.lock().ok().and_then(|source|source.channel());
        let Some(channel)=current else{
            if self.open{crate::input::chat_capture(false);}
            *self=Self::default();
            return false;
        };
        let weak=Arc::downgrade(&channel);
        if !self.session.ptr_eq(&weak){
            *self=Self{session:weak,..Default::default()};
            crate::input::chat_capture(false);
        }
        self.draw_session(ui,channel,crate::input::foreground())
    }
    fn draw_session(&mut self,ui:&Ui,channel:Arc<Mutex<Channel>>,foreground:bool)->bool{
        let io=ui.io();
        if !foreground{
            self.blur();
            return false;
        }
        let chat_hk=erdtree_tower::options::Hotkey::Chat;
        let opening=!self.open&&!io.want_text_input&&!io.key_ctrl&&!io.key_alt&&crate::options::label(chat_hk)!="None"&&ui.is_key_pressed_no_repeat(crate::options::key(chat_hk));
        if opening{self.open=true;self.focus=true;self.notice=None;}
        let active=self.open;
        crate::input::chat_capture(active);
        if active&&!hudhook::ime_composing()&&ui.is_key_pressed_no_repeat(Key::Escape){
            self.open=false;self.draft.clear();return true;
        }
        let Ok(mut c)=channel.lock() else{self.blur();return false;};
        if opening{c.seed_preview();}
        let preview=c.preview;
        let lines:Vec<_>=c.lines.iter().rev().take(if active{50}else{3})
            .take_while(|(time,_)|active||time.elapsed()<Duration::from_secs(8)).cloned().collect();
        drop(c);
        if !active&&lines.is_empty(){return false;}
        let [w,h]=io.display_size;
        let unit=ui.text_line_height_with_spacing();
        let width=(unit*20.).min(w*0.55);
        let position=anchor(io.display_size);
        let _bg=ui.push_style_color(StyleColor::WindowBg,[0.045,0.049,0.046,0.91]);
        let _border=ui.push_style_color(StyleColor::Border,[0.72,0.60,0.36,0.66]);
        let gold=[0.93,0.81,0.53,1.0];
        if !active {
            ui.window("##party-notice").position(position,Condition::Always).position_pivot([1.,0.5])
                .size([width,0.],Condition::Always).always_auto_resize(true).no_inputs().focus_on_appearing(false)
                .title_bar(false).movable(false).save_settings(false).bg_alpha(0.75).build(||{
                    ui.set_window_font_scale(CHAT_SCALE);
                    let chat_key=crate::options::short_label(erdtree_tower::options::Hotkey::Chat);
                    let header=if preview{
                        format!("{}  ·  {chat_key} {}",tr("单机预览","單機預覽","Preview"),tr("回复","回覆","to reply"))
                    }else{
                        format!("{}  ·  {chat_key} {}",tr("队伍","隊伍","Party"),tr("回复","回覆","to reply"))
                    };
                    ui.text_colored(gold,&header);
                    for (_,line) in lines.iter().rev(){ui.text_wrapped(preview_line(line));}
                });
            return false;
        }
        let height=(unit*13.).min(h*0.55);
        ui.window("##party-chat").position(position,Condition::Always).position_pivot([1.,0.5])
            .size([width,height],Condition::Always).focused(opening).title_bar(false).resizable(false)
            .movable(false).save_settings(false).scroll_bar(false).build(||{
                ui.set_window_font_scale(CHAT_SCALE);
                ui.text_colored(gold,if preview{tr("队伍聊天  ·  单机预览","隊伍聊天  ·  單機預覽","Party chat  ·  Preview")}else{tr("队伍聊天","隊伍聊天","Party chat")});
                ui.same_line();
                ui.text_disabled(format!("  {}/{}",self.draft.chars().count(),LIMIT));
                ui.separator();
                let bottom=ui.frame_height_with_spacing()+ui.text_line_height_with_spacing();
                ui.child_window("##chat-history").size([0.,-bottom]).build(||{
                    let follow=ui.scroll_max_y()-ui.scroll_y()<unit;
                    for (_,line) in lines.iter().rev(){ui.text_wrapped(line);}
                    let newest=lines.first().map(|(time,_)|*time);
                    if newest.is_some()&&(opening||follow&&self.newest!=newest){ui.set_scroll_here_y_with_ratio(1.);}
                    self.newest=newest;
                });
                if self.focus{ui.set_keyboard_focus_here();self.focus=false;}
                ui.set_next_item_width(-1.);
                let send=ui.input_text("##party-message",&mut self.draft).enter_returns_true(true).build();
                if ui.is_item_active(){hudhook::set_ime_position(ui.item_rect_min()[0],ui.item_rect_max()[1]);}
                else{self.focus=true;}
                if let Some((end,_))=self.draft.char_indices().nth(LIMIT){self.draft.truncate(end);}
                if send&&!hudhook::ime_composing(){
                    let text=clean(&self.draft);
                    if text.is_empty()||channel.lock().is_ok_and(|mut c|c.submit(text)){
                        self.open=false;self.draft.clear();
                    }else{self.notice=Some(Instant::now());self.focus=true;}
                }
                ui.set_window_font_scale(1.05);
                if self.notice.is_some_and(|t|t.elapsed()<INTERVAL){
                    ui.text_colored(gold,tr("发送过快，请稍候","傳送過快，請稍候","Please wait before sending again"));
                }else{
                    ui.text_disabled(tr("Enter 发送    Esc 取消    滚轮查看记录","Enter 傳送    Esc 取消    滾輪查看記錄","Enter send    Esc cancel    Scroll for history"));
                }
            });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_preview_preserves_full_message(){
        let msg="集合".repeat(60);
        let brief=preview_line(&msg);
        assert!(brief.ends_with('…')&&brief.chars().count()<=34);
        assert_eq!(msg.chars().count(),120);
        assert_eq!(preview_line("马上到"),"马上到");
    }
    #[test]
    fn solo_preview_is_private_and_never_replaces_party(){
        let mut source=Source::Off;
        source.update(None,false);
        assert!(source.channel().is_none());
        source.update(None,true);
        let solo=source.channel().unwrap();
        {
            let mut c=solo.lock().unwrap();
            assert!(c.lines.is_empty());
            c.seed_preview();
            c.seed_preview();
            assert_eq!(c.lines.len(),2);
            assert!(c.submit("收到".into()));
            assert!(c.pending.is_none());
            assert!(c.lines.back().unwrap().1.ends_with("收到"));
        }
        source.update(None,true);
        assert!(Arc::ptr_eq(&solo,&source.channel().unwrap()));
        let party=Arc::new(Mutex::new(Channel::default()));
        source.update(Some(&party),true);
        assert!(Arc::ptr_eq(&party,&source.channel().unwrap()));
        let mut real=party.lock().unwrap();
        real.seed_preview();
        assert!(real.lines.is_empty());
        assert!(real.submit("集合".into()));
        assert_eq!(real.pending.as_deref(),Some("集合"));
        source.update(None,true);
        assert!(!Arc::ptr_eq(&solo,&source.channel().unwrap()));
    }
    #[test]
    #[ignore = "requires exclusive ImGui context"]
    fn chat_input_and_cancel() {
        let mut ctx=hudhook::imgui::Context::create();
        ctx.set_ini_filename(None);
        ctx.io_mut().display_size=[1280.,720.];
        ctx.fonts().build_rgba32_texture();
        let mut panel=Panel::default();
        let channel=Arc::new(Mutex::new(Channel::default()));
        let mut frame=|key:Key,down:bool,text:&str|{
            ctx.io_mut().add_key_event(key,down);
            for c in text.chars(){ctx.io_mut().add_input_character(c);}
            let active=panel.draw_session(ctx.frame(),channel.clone(),true);
            ctx.render();
            active
        };
        assert!(frame(Key::T,true,"t"));
        for _ in 0..3{assert!(frame(Key::T,false,""));}
        assert!(frame(Key::T,false,"集合"));
        assert!(frame(Key::Enter,true,""));
        assert!(!frame(Key::Enter,false,""));
        assert_eq!(channel.lock().unwrap().pending.take().as_deref(),Some("集合"));
        frame(Key::Enter,false,"");
        assert!(frame(Key::T,true,"t"));
        for _ in 0..3{frame(Key::T,false,"");}
        frame(Key::T,false,"取消");
        assert!(frame(Key::Escape,true,""));
        assert!(!frame(Key::Escape,false,""));
        assert!(channel.lock().unwrap().pending.is_none());
        *channel.lock().unwrap()=Channel{preview:true,..Default::default()};
        frame(Key::Escape,false,"");
        assert!(frame(Key::T,true,"t"));
        for _ in 0..3{frame(Key::T,false,"");}
        assert_eq!(channel.lock().unwrap().lines.len(),2);
        frame(Key::T,false,"马上到");
        assert!(frame(Key::Enter,true,""));
        assert!(!frame(Key::Enter,false,""));
        assert!(channel.lock().unwrap().lines.back().unwrap().1.ends_with("马上到"));
        assert!(channel.lock().unwrap().pending.is_none());
        panel.open=true;panel.draft="草稿".into();
        panel.blur();
        assert!(!panel.open&&panel.draft.is_empty());
    }
    #[test]
    fn right_center_anchor_keeps_half_percent_margin(){
        for [w,h] in [[1280.,720.],[1920.,1080.],[3440.,1440.]] {
            let [x,y]=anchor([w,h]);
            assert!((w-x-w*0.005).abs()<0.001);
            assert_eq!(y,h/2.);
        }
    }
    #[test]
    fn bounded_single_line_unicode() {
        assert_eq!(clean("  集合\n\u{202e}A\0 "), "集合A");
        assert_eq!(clean(&"哈".repeat(121)).chars().count(),120);
        assert!(clean("\r\n\t").is_empty());
    }
    #[test]
    fn rate_limit_is_per_sender_and_history_is_bounded() {
        let mut channel=Channel::default();
        assert!(channel.accept(2,"集合"));
        assert!(!channel.accept(2,"刷屏"));
        assert!(channel.accept(3,"收到"));
        for _ in 0..80 {channel.push("队伍".into());}
        assert_eq!(channel.lines.len(),50);
    }
}
