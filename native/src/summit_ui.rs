// 登顶选择：打赢第 3 幕 Boss、进入传送门后，选结算还是继续深入（联机时只在房主屏幕上出现，替全队决定）。
// 与联机提示、试炼完成同一套视觉（notice_ui）：压暗原画背景、金边面板、居中大标题；两张选项卡左右并排，默认选中继续深入。
use hudhook::imgui::{Condition,ImColor32,Key,Ui,WindowFlags};

const AMBER:[f32;4]=[0.91,0.71,0.29,1.0];const WHITE:[f32;4]=[0.93,0.92,0.88,1.0];const MUTED:[f32;4]=[0.62,0.6,0.55,1.0];
/// 面板与选项卡的尺寸（1600×900 画布）
/// 联机时底部多一行说明，面板高一些
const PANEL:[f32;2]=[1000.0,556.0];const PARTY_EXTRA:f32=40.0;const CARD:[f32;2]=[420.0,286.0];const GAP:f32=32.0;
/// 误触保护：打开后这么久才接受按键（秒）
const GUARD:f64=0.6;

struct Choice {label:&'static str,lead:&'static str,notes:&'static [&'static str]}
/// 0 结算，1 继续深入（界面里的下标与返回值一致）
const CHOICES:[Choice;2]=[
    Choice{label:"结算",lead:"结束旅程，返回大赐福",notes:&["以登顶成绩结算这一局","装备与余烬不会带入下一局"]},
    Choice{label:"继续深入",lead:"领取 Boss 奖励，进入第 4 幕",notes:&["每幕缩短为 8 层，敌人逐幕变强","每打通一幕，评分 +10","抵达第 5、10、15、20 幕解锁称号"]},
];
fn col(c:[f32;4],a:f32)->ImColor32 {ImColor32::from_rgba((c[0]*255.0) as u8,(c[1]*255.0) as u8,(c[2]*255.0) as u8,(c[3]*a.clamp(0.0,1.0)*255.0) as u8)}
fn fade(c:[f32;4],k:f32)->[f32;4] {[c[0],c[1],c[2],c[3]*k.clamp(0.0,1.0)]}
fn ease(elapsed:f64,start:f64,len:f64)->f32 {let t=((elapsed-start)/len).clamp(0.0,1.0) as f32;1.0-(1.0-t).powi(3)}

/// 画一帧；选好后返回 true（继续深入）或 false（结算）。party 时说明是替全队选
pub fn draw(ui:&Ui,opened:f64,focus:&mut usize,party:bool)->Option<bool> {
    let size=ui.io().display_size;let s=(size[0]/1600.0).min(size[1]/900.0);
    let (ox,oy)=((size[0]-1600.0*s)*0.5,(size[1]-900.0*s)*0.5);let p=|x:f32,y:f32|[ox+x*s,oy+y*s];
    let now=ui.time();let t=now-opened;let ready=t>=GUARD;
    let background=ui.get_background_draw_list();crate::oath_art::background(&background,size);
    background.add_rect([0.0,0.0],size,ImColor32::from_rgba(13,13,12,(120.0+80.0*ease(t,0.0,0.3)) as u8)).filled(true).build();
    drop(background);
    let pressed=|keys:&[Key]|ready&&keys.iter().any(|k|ui.is_key_pressed_no_repeat(*k));
    let before=*focus;*focus=(*focus).min(1);
    if pressed(&[Key::LeftArrow,Key::GamepadDpadLeft]) {*focus=0;}
    if pressed(&[Key::RightArrow,Key::GamepadDpadRight]) {*focus=1;}
    let mut picked=pressed(&[Key::Enter,Key::KeypadEnter,Key::GamepadFaceDown]).then_some(*focus);
    ui.window("##tower-summit").position([0.0,0.0],Condition::Always).size(size,Condition::Always)
        .flags(WindowFlags::NO_DECORATION|WindowFlags::NO_BACKGROUND|WindowFlags::NO_MOVE|WindowFlags::NO_NAV|WindowFlags::NO_SCROLL_WITH_MOUSE).build(|| {
        // 22 像素及以上用标题宋体，其余用正文宋体（与 notice_ui 相同）
        let font_for=|px:f32|->(Option<hudhook::imgui::FontStackToken<'_>>,f32) {
            if px>=22.0 {if let Some(font)=crate::fancy_text::title_font() {return (Some(ui.push_font(font)),32.0);}}
            (None,20.0)
        };
        let text=|x:f32,y:f32,value:&str,color:[f32;4],px:f32,align:f32,width:f32| {
            if color[3]<=0.01 {return;}
            let value=crate::i18n::t(value);let (_font,base)=font_for(px);
            ui.set_window_font_scale(px/base*s);let w=ui.calc_text_size(&value)[0]/s;
            // 英文更长：放不下时缩小字号，最多缩到 65%
            let k=if w>width {(width/w).max(0.65)}else{1.0};
            ui.set_window_font_scale(px*k/base*s);
            ui.set_cursor_screen_pos([ox+x*s-ui.calc_text_size(&value)[0]*align,oy+(y+px*(1.0-k)*0.5)*s]);ui.text_colored(color,&value);
        };
        let a=ease(t,0.0,0.3);let rise=(1.0-ease(t,0.0,0.4))*18.0;
        let height=PANEL[1]+if party{PARTY_EXTRA}else{0.0};
        let (left,top)=(800.0-PANEL[0]*0.5,450.0-height*0.5+rise);let (right,bottom)=(left+PANEL[0],top+height);
        {
            let draw=ui.get_window_draw_list();
            draw.add_rect(p(left+8.0,top+10.0),p(right+8.0,bottom+12.0),ImColor32::from_rgba(0,0,0,(120.0*a) as u8)).filled(true).build();
            crate::law_ui::panel(&draw,p(left,top),p(right,bottom),s);
            draw.add_rect_filled_multicolor(p(left,top),p(right,top+150.0),col(AMBER,0.18*a),col(AMBER,0.18*a),col(AMBER,0.0),col(AMBER,0.0));
            crate::law_ui::ornament(&draw,p(800.0,top+100.0),190.0*s*ease(t,0.1,0.4),s);
        }
        text(800.0,top+34.0,"登顶",fade(AMBER,a),46.0,0.5,PANEL[0]-80.0);
        text(800.0,top+122.0,"三幕全部打通。这一局已经算登顶，继续深入后倒下也不会丢",fade(WHITE,a),19.0,0.5,PANEL[0]-80.0);
        let y0=top+176.0;let x0=800.0-(CARD[0]*2.0+GAP)*0.5;
        for (i,choice) in CHOICES.iter().enumerate() {
            let k=ease(t,0.15+i as f64*0.1,0.35);
            let (cx,cy)=(x0+i as f32*(CARD[0]+GAP),y0+(1.0-k)*16.0);
            ui.set_cursor_screen_pos(p(cx,cy));ui.set_window_font_scale(s);
            if ui.invisible_button(format!("##summit-{i}"),[CARD[0]*s,CARD[1]*s])&&ready {*focus=i;picked=Some(i);}
            if ui.is_item_hovered()&&ui.io().mouse_delta!=[0.0,0.0] {*focus=i;}
            let on=*focus==i;
            {
                let draw=ui.get_window_draw_list();
                crate::archive_style::card(&draw,p(cx,cy),p(cx+CARD[0],cy+CARD[1]),on,ui.is_item_hovered(),s);
                draw.add_rect(p(cx,cy),p(cx+5.0,cy+CARD[1]),col(AMBER,if on{0.95}else{0.25}*k)).filled(true).build();
            }
            let inner=CARD[0]-60.0;
            text(cx+32.0,cy+26.0,choice.label,fade(if on{AMBER}else{WHITE},k),32.0,0.0,inner);
            text(cx+32.0,cy+78.0,choice.lead,fade(WHITE,k),20.0,0.0,inner);
            {let draw=ui.get_window_draw_list();draw.add_line(p(cx+32.0,cy+118.0),p(cx+CARD[0]-28.0,cy+118.0),col(WHITE,0.14*k)).thickness(s).build();}
            for (row,note) in choice.notes.iter().enumerate() {
                let y=cy+138.0+row as f32*40.0;
                {let draw=ui.get_window_draw_list();let c=p(cx+37.0,y+11.0);let d=4.0*s;
                    draw.add_polyline(vec![[c[0],c[1]-d],[c[0]+d,c[1]],[c[0],c[1]+d],[c[0]-d,c[1]]],col(AMBER,if on{0.9}else{0.45}*k)).filled(true).build();}
                text(cx+54.0,y,note,fade(if on{WHITE}else{MUTED},k),18.0,0.0,inner-22.0);
            }
        }
        use crate::pad::{self,Tone};
        pad::hints(ui,p(800.0,top+504.0),0.5,&[(Some(pad::MOVE_X),"选择"),(Some(pad::CONFIRM),"确认")],26.0*s,17.0*s,fade(MUTED,a),Tone::Light);
        if party {text(800.0,bottom-50.0,"由房主替全队决定，队友正在等待",fade(MUTED,a),16.0,0.5,PANEL[0]-80.0);}
    });
    if *focus!=before {crate::sfx::play("hover");}
    if picked.is_some() {crate::sfx::play("confirm");}
    picked.map(|i|i==1)
}
