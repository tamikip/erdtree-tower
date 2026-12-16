use super::*;
use hudhook::imgui::{Condition, WindowFlags};
const DISPLAY: [f32;2]=[1382.,278.];
const SLOTS: [[f32;2];CORE_MAX_SLOTS]=[[187.,592.],[372.,565.],[535.,536.],[699.,511.],[860.,476.]];
const SLOT_SIZE:f32=134.;
const AMBER_RED:[f32;4]=[0.91,0.55,0.43,1.];

#[derive(Default)]
pub(super) struct Case {
    travel: Option<(u8,usize,bool,f64)>,
}

fn step(idx:usize, delta:isize)->usize {
    (idx as isize + delta).rem_euclid(CORES.len() as isize) as usize
}

fn flight(slot:[f32;2], t:f32)->([f32;2], f32) {
    let k=t*t*(3.-2.*t);
    let x=DISPLAY[0]+(slot[0]-DISPLAY[0])*k;
    let y=DISPLAY[1]+(slot[1]-DISPLAY[1])*k-440.*k*(1.-k);
    ([x,y],305.+(SLOT_SIZE-305.)*k)
}

const LIGHT_ICON: u32 = 991093;
const CLASP_ICON: u32 = 991094;
const CLASP_WIDTH: f32 = 98.;

fn travel_phase(t: f32) -> (f32, f32) {
    let flight = ((t - 0.11) / (0.57 - 0.11)).clamp(0., 1.);
    let impact = ((t - 0.57) / (1. - 0.57)).clamp(0., 1.);
    (flight, impact)
}

fn settle(t: f32) -> f32 {
    1. - 0.16 * (t * 13.).sin() * (1. - t).powi(4)
}

struct Light<'a, 'ui> {
    draw: &'a DrawListMut<'ui>,
    sprite: Option<TextureId>,
    scale: f32,
    tint: [u8; 3],
}

impl Light<'_, '_> {
    fn bloom(&self, [x,y]: [f32;2], radius: [f32;2], color: [u8;3], strength: f32) {
        let Some(tex) = self.sprite else {return};
        if strength < 0.005 {return;}
        let [w,h] = radius.map(|n| n * self.scale);
        self.draw.add_image(tex,[x-w,y-h],[x+w,y+h])
            .col(rgb(color,(255.*strength.min(1.)) as u8)).build();
    }

    fn trail(&self, slot: [f32;2], progress: f32, into: bool, screen: impl Fn(f32,f32)->[f32;2]) {
        let envelope = (progress * 7.).min(1.) * ((1.-progress)*5.).min(1.);
        if envelope <= 0. {return;}
        let mut prev = None;
        for i in 0..36 {
            let k = i as f32 / 36.;
            let t = (progress - k*0.32).max(0.);
            let ([x,y],_) = flight(slot, if into {t} else {1.-t});
            let point = screen(x,y);
            let power = (1.-k).powi(2)*envelope;
            self.bloom(point,[48.,41.],self.tint,0.26*power);
            if let Some(last) = prev {
                self.draw.add_line(last,point,rgb([255,225,152],(185.*power) as u8))
                    .thickness(self.scale*(1.+power*3.)).build();
            }
            prev = Some(point);
            let a = i as f32 * 2.4 + progress * 3.;
            let dust = screen(x+26.*a.cos(),y+a.sin()*(15.+k*65.)-k*36.);
            self.bloom(dust,[12.,12.],self.tint,power);
            self.draw.add_circle(dust,(1.+k)*self.scale,rgb([255,235,182],(240.*power.sqrt()) as u8)).filled(true).build();
        }
    }

    fn burst(&self, [x,y]: [f32;2], t: f32) {
        let fade = (1.-t).powi(2);
        let flash = fade*(1.-t*4.).max(0.);
        self.bloom([x,y],[148.,133.],self.tint,flash*0.9);
        self.bloom([x,y],[210.,19.],[255,237,184],flash);
        for i in 0..40 {
            let seed = (i*17%41) as f32/41.;
            let angle = i as f32 * 2.4;
            let (dy,dx) = angle.sin_cos();
            let dist = 39.+(40.+seed*96.)*(1.-(1.-t).powi(3));
            let at = |r:f32| [x+dx*r*self.scale,y+(dy*r*0.72-52.*t+58.*t*t)*self.scale];
            let head = at(dist);
            self.bloom(head,[14.,14.],self.tint,fade);
            self.draw.add_line(at(dist-(3.+seed*24.)*fade),head,rgb(self.tint,(240.*fade) as u8))
                .thickness(self.scale*(1.+seed)).build();
            self.draw.add_circle(head, self.scale*(1.+seed),rgb([255,239,198],(255.*(1.-t)) as u8)).filled(true).build();
        }
    }
}

fn slot_of(data:&Legacy,id:u8)->Option<usize>{
    data.inscriptions.equipped_cores.iter().position(|v|*v==id)
}

pub(crate) fn draw(ui:&Ui,icon:&mut dyn FnMut(u32)->Option<TextureId>,art:(TextureId,TextureId),
    state:&mut InscriptionState,legacy:&mut Option<((u32,i32),Legacy)>,notice:&mut Option<(String,f64)>,ready:bool) {
    let size=ui.io().display_size;
    let s=(size[0]/1672.).min(size[1]/941.);
    let p=|x:f32,y:f32|[(size[0]-1672.*s)*0.5+x*s,(size[1]-941.*s)*0.5+y*s];
    let now=ui.time();
    let input=ready && !ui.io().want_text_input;
    let pressed=|keys:&[Key]|input && keys.iter().any(|k|ui.is_key_pressed_no_repeat(*k));
    let sprite=icon(LIGHT_ICON);
    let clasp=icon(CLASP_ICON);
    let textures=CORES.each_ref().map(|c|if c.id==1 {Some(art.1)} else {icon(CORE_ICON_BASE+u32::from(c.id)-1)});
    ui.window("##tower-reliquary").position([0.,0.],Condition::Always).size(size,Condition::Always)
        .flags(WindowFlags::NO_DECORATION|WindowFlags::NO_BACKGROUND|WindowFlags::NO_MOVE|WindowFlags::NO_NAV|WindowFlags::NO_SCROLL_WITH_MOUSE)
        .build(||{
        let text=|x:f32,y:f32,word:&str,color:[f32;4],scale:f32,align:f32,max:f32|{
            let label=crate::i18n::t(word);
            ui.set_window_font_scale(scale*s);
            let width=ui.calc_text_size(&label)[0];
            if width>max*s {ui.set_window_font_scale(scale*s*max*s/width);}
            let [w,h]=ui.calc_text_size(&label);
            let [x,y]=p(x,y);
            ui.set_cursor_screen_pos([x-w*align,y-h*0.5]);
            ui.text_colored(color,label);
        };
        let hit=|id:&str,x:f32,y:f32,w:f32,h:f32|{
            ui.set_cursor_screen_pos(p(x-w*0.5,y-h*0.5));
            let click=ui.invisible_button(id,[w*s,h*s]);
            (input && click,ui.is_item_hovered())
        };
        let image=|id:u8,[x,y]:[f32;2],w:f32,light:u8,a:u8|{
            let Some(i)=CORES.iter().position(|c|c.id==id) else {return};
            let draw=ui.get_window_draw_list();
            if let Some(tex)=textures[i] {
                let h=if id==1 {w*363./380.} else {w};
                draw.add_image(tex,p(x-w/2.,y-h/2.),p(x+w/2.,y+h/2.)).col(rgb([light;3],a)).build();
            }else{
                core_gem(&draw,p(x,y),w*s*0.34,CORES[i].accent);
            }
        };
        {
            let draw=ui.get_window_draw_list();
            draw.add_rect([0.,0.],size,rgb([6,5,4],255)).filled(true).build();
            draw.add_image(art.0,p(0.,0.),p(1672.,941.)).build();
            draw.add_rect_filled_multicolor(p(0.,644.),p(1110.,767.),rgb([9,8,6],0),rgb([9,8,6],0),rgb([9,8,6],208),rgb([9,8,6],208));
            draw.add_rect(p(0.,767.),p(1110.,941.),rgb([9,8,6],208)).filled(true).build();
        }
        let Some((_,data))=legacy.as_ref() else{return};
        let before=state.core_idx;
        let scroll=if input {ui.io().mouse_wheel} else {0.};
        if scroll>0. || pressed(&[Key::A,Key::LeftArrow,Key::GamepadDpadLeft,Key::W,Key::UpArrow,Key::GamepadDpadUp]){
            state.core_idx=step(before,-1);
        }else if scroll<0. || pressed(&[Key::D,Key::RightArrow,Key::GamepadDpadRight,Key::S,Key::DownArrow,Key::GamepadDpadDown]){
            state.core_idx=step(before,1);
        }
        let mut toggle=pressed(&[Key::Enter,Key::GamepadFaceDown]);
        let mut upgrade=pressed(&[Key::Space,Key::GamepadFaceUp]);
        let mut choose=|i:usize|{
            if i==before && data.inscriptions.core_level(CORES[i].id)>0 {toggle=true;}
            state.core_idx=i;
        };
        let mut hovered=None;
        for (i,c) in CORES.iter().enumerate(){
            let x=115.+i as f32*97.;
            let (click,over)=hit(&format!("core-{}",c.id),x,820.,94.,102.);
            if click {choose(i);}
            if over {hovered=Some(c.id);}
        }
        for (i,&id) in data.inscriptions.equipped_cores.iter().take(SLOTS.len()).enumerate(){
            let [x,y]=SLOTS[i];
            let (click,over)=hit(&format!("socket-{i}"),x,y,144.,148.);
            if click && let Some(index)=CORES.iter().position(|c|c.id==id) {choose(index);}
            if over {hovered=Some(id);}
        }
        if before!=state.core_idx {crate::sfx::play("hover");*notice=None;}
        let c=&CORES[state.core_idx];
        let id=c.id;
        state.motion.select(Item::Core(id),now);
        let lv=data.inscriptions.core_level(id);
        let slot=slot_of(data,id);
        let count=data.inscriptions.equipped_cores.len();
        let risk=slot.unwrap_or(count)>=CORE_SAFE_SLOTS;
        let cost=data.inscriptions.next_core_cost(id);
        let (leave,hot)=hit("case-back",1530.,837.,127.,54.);
        let (equip,eh)=hit("case-toggle",1246.,837.,139.,54.);
        let (forge,fh)=hit("case-forge",1391.,837.,146.,54.);
        for (x,key,label,on,enabled) in [
            (1246.,pad::CONFIRM,if slot.is_some(){"卸下"}else if risk{"超载装配"}else{"装配"},eh,lv>0),
            (1391.,Input::new(Pad::Y,"Space"),if lv==0{"锻造"}else if cost.is_none(){"已满级"}else{"升级"},fh,cost.is_some()),
            (1530.,pad::BACK,"返回",hot,true)]{
            let scale=if crate::i18n::t(label).len()>10 {0.68}else{0.86};
            pad::label_in(ui,p(x-65.,814.),p(x+65.,860.),Some(key),label,if !enabled{DIM}else if on{GOLD}else{WHITE},scale*s,pad::Tone::Outline);
        }
        if leave {state.mode=1;*notice=None;crate::sfx::play("close");return;}
        toggle|=equip && lv>0;
        upgrade|=forge && cost.is_some();
        if upgrade||toggle {
            if upgrade {upgrade_core_action(&mut state.motion,id,legacy,notice,now);}
            else {toggle_core_action(&mut state.motion,id,legacy,notice,now);}
            if state.motion.sample(Item::Core(id),now).is_some() {
                let after=slot_of(&legacy.as_ref().unwrap().1,id);
                if slot!=after {
                    state.case.travel=after.or(slot).map(|i|(id,i,after.is_some(),now));
                }
            }
        }
        let data=&legacy.as_ref().unwrap().1;
        let ins=&data.inscriptions;
        let slot=slot_of(data,id);
        let count=ins.equipped_cores.len();
        let risk=slot.unwrap_or(count)>=CORE_SAFE_SLOTS;
        let lv=ins.core_level(id);
        let flying=state.case.travel.and_then(|(item,index,into,at)|{
            let t=(now-at) as f32;
            (t<1. && index<SLOTS.len()).then_some((item,index,into,t))
        });
        if let Some(i)=slot && let Some(&[x,y])=SLOTS.get(i) {
            let reveal=match flying {
                Some((v,_,true,t)) if v==id => ((t-0.66)/0.26).clamp(0.,1.),
                _=>1.,
            };
            if reveal>0. {
                let draw=ui.get_window_draw_list();
                let h=y-89.-(1.-reveal).powi(2)*11.;
                let r=CLASP_WIDTH*0.5;
                let tint=if i>=CORE_SAFE_SLOTS {[255,119,45]}else{[255,213,126]};
                let light=Light{draw:&draw,sprite,scale:s,tint};
                let pulse=0.5+0.5*(now as f32*2.4).sin();
                light.bloom(p(x,h),[66.,37.],tint,reveal*(0.24+0.18*pulse));
                if let Some(tex)=clasp {
                    draw.add_image(tex,p(x-r,h-r),p(x+r,h+r)).col(rgb([255;3],(255.*reveal) as u8)).build();
                    let sweep=((now%3.8) as f32-0.65)*76.;
                    if sweep.abs()<42. {
                        let power=reveal*(1.-(sweep/42.).powi(2));
                        light.bloom(p(x+sweep,h-sweep.abs()*0.16),[10.,7.],[255,243,191],power);
                    }
                } else {
                    draw.add_circle(p(x,h),4.*s,rgba(GOLD,reveal)).filled(true).build();
                }
            }
        }
        for (i,&item) in ins.equipped_cores.iter().take(SLOTS.len()).enumerate(){
            if flying.is_some_and(|(v,_,into,_)|into && v==item){continue;}
            let [x,y]=SLOTS[i];
            let active=id==item;
            if active || hovered==Some(item) {
                let draw=ui.get_window_draw_list();
                let accent=if i>=CORE_SAFE_SLOTS{[198,77,32]}else{[221,175,90]};
                glow(&draw,p(x,y),54.*s,accent,140);
            }
            image(item,[x,y],if active{SLOT_SIZE}else{SLOT_SIZE-9.},if active{255}else{211},255);
        }
        for (i,v) in CORES.iter().enumerate(){
            let x=115.+i as f32*97.;
            let active=v.id==id;
            let level=ins.core_level(v.id);
            let light=if active||hovered==Some(v.id){255}else if level==0{107}else{201};
            if active {
                let draw=ui.get_window_draw_list();
                glow(&draw,p(x,820.),37.*s,v.accent,160);
                crate::law_ui::ornament(&draw,p(x,864.),44.*s,s);
            }
            image(v.id,[x,816.],if active{79.}else{62.},light,255);
            if let Some(n)=slot_of(data,v.id) {
                let color=if n>=CORE_SAFE_SLOTS {AMBER_RED}else{GOLD};
                ui.get_window_draw_list().add_circle(p(x+32.,791.),3.6*s,rgba(color,1.)).filled(true).build();
            }
        }
        let pulse=state.motion.sample(Item::Core(id),now);
        let peak=pulse.map_or(0.,|(_,t)|(t*std::f32::consts::PI).sin()*(1.-t));
        let hover=(now as f32*1.7).sin()*3.;
        let hero=[DISPLAY[0],DISPLAY[1]+hover];
        let alpha=match flying {
            Some((v,_,into,t)) if v==id => ((t-if into {0.45}else{0.50})*1600.).clamp(0.,255.) as u8,
            _=>255,
        };
        image(id,hero,305.*(state.motion.zoom(now)+peak*0.1),if lv>0{255}else{165},alpha);
        if let Some((beat,t))=pulse && flying.is_none() {
            sparks(&ui.get_window_draw_list(),p(hero[0],hero[1]),108.*s,beat,t);
        }
        text(1382.,89.,"黄金树核心",GOLD,1.02,0.5,151.);
        text(1382.,497.,c.name,WHITE,1.74,0.5,386.);
        text(1368.,546.,&format!("Lv. {lv}"),MUTED,1.,1.,152.);
        let diamond=|x:f32,y:f32,r:f32,color:[f32;4],filled:bool|{
            let draw=ui.get_window_draw_list();
            let points=vec![p(x,y-r*1.3),p(x+r,y),p(x,y+r*1.3),p(x-r,y)];
            if filled{draw.add_polyline(points,rgba(color,1.)).filled(true).build();}
            else{outline(&draw,points,rgba(color,0.85),s);}
        };
        for n in 0..CORE_MAX_LEVEL {diamond(1397.+23.*f32::from(n),546.,5.6,GOLD,n<lv);}
        let effect=c.effect_at(lv.max(1));
        let (stat,value)=effect.split_once(' ').unwrap_or((&effect,""));
        let row=|y:f32,name:&str,value:&str,color:[f32;4]|{
            diamond(1206.,y,4.,color,true);
            text(1230.,y,name,color,1.08,0.,192.);
            text(1560.,y,value,color,1.18,1.,133.);
        };
        row(613.,stat,value,if lv>0{WHITE}else{MUTED});
        let over=ins.overload_slots();
        let risk_color=if risk||over>0 {AMBER_RED}else{MUTED};
        let penalty=if risk && slot.is_none() && count<CORE_MAX_SLOTS {over+1}else{over};
        let taken=((1.+OVERLOAD_DAMAGE_PERCENT as f32/100.).powi(i32::from(penalty))-1.)*100.;
        let amount=if penalty<2 {format!("+{taken:.0}%")}else{format!("+{taken:.2}%")};
        row(674.,if penalty>over{"装配后承伤"}else{"超载承伤"},&amount,risk_color);
        let status=if slot.is_some(){"已装配"}else if lv==0{"未锻造"}else{"未装配"};
        text(1197.,748.,status,MUTED,0.90,0.,124.);
        for i in 0..CORE_MAX_SLOTS {
            let color=if slot==Some(i){WHITE}else if i>=CORE_SAFE_SLOTS{AMBER_RED}else{GOLD};
            diamond(1338.+i as f32*22.,747.,if slot==Some(i){7.}else{5.},color,i<count);
        }
        text(1566.,748.,&format!("超载槽  {over} / 2"),risk_color,0.88,1.,120.);
        let balance=data.training_balance();
        text(78.,747.,&format!("传承点  {balance}"),GOLD,0.98,0.,270.);
        if let Some(cost)=ins.next_core_cost(id) {
            let label=if lv==0{format!("锻造解锁（{cost} 传承点）")}else{format!("升级至 Lv.{}（{cost} 传承点）",lv+1)};
            text(1034.,747.,&label,if balance>=cost{GOLD}else{AMBER_RED},0.92,1.,340.);
        }
        if let Some((msg,at))=notice && now-*at<2.3 {
            text(550.,707.,msg,WHITE,0.96,0.5,955.);
        }else if lv<CORE_MAX_LEVEL {
            text(551.,747.,&format!("Lv.{}   {}",lv+1,crate::i18n::t(c.effect_at(lv+1))),MUTED,0.88,0.5,280.);
        }
        pad::hints(ui,p(75.,900.),0.,&[(Some(pad::MOVE_X),"选择"),(Some(Input::new(Pad::Triggers,"PgUp / PgDn")),"总览 / 特质树 / 核心"),(Some(pad::TABS),"切换分页")],21.*s,15.*s,MUTED,pad::Tone::Outline);
        if let Some((item,i,into,t))=flying {
            let (progress,impact)=travel_phase(t);
            let ([x,y],mut w)=flight(SLOTS[i],if into{progress}else{1.-progress});
            let tint=if i>=CORE_SAFE_SLOTS{[255,102,43]}else{[255,193,86]};
            let lift=(t/0.11).min(1.);
            let charge=(lift*std::f32::consts::PI).sin().max(0.);
            w*=settle(impact)+0.08*charge;
            let center=p(x,y);
            {
                let draw=ui.get_window_draw_list();
                let light=Light{draw:&draw,sprite,scale:s,tint};
                light.trail(SLOTS[i],progress,into,p);
                light.bloom(center,[w*0.92,w*0.9],tint,(0.58+charge*0.38)*(1.-impact));
                if into {
                    let [sx,sy]=SLOTS[i];
                    light.bloom(p(sx,sy),[154.,128.],tint,progress.powi(2)*(1.-impact).powi(2));
                }
            }
            image(item,[x,y],w,255,if into{255}else{((1.-progress.powi(5))*255.)as u8});
            let draw=ui.get_window_draw_list();
            let light=Light{draw:&draw,sprite,scale:s,tint};
            light.bloom(p(x-w*0.16,y-w*0.18),[w*0.56,13.],[255,232,170],charge);
            if into && t>=0.57 {light.burst(center,impact);}
        }
    });
}

#[test]
#[ignore = "offline ImGui frame export; run alone"]
fn render_reliquary_preview() {
    use hudhook::imgui::{Context,FontSource,FontConfig,FontGlyphRanges};
    let dir=std::path::PathBuf::from(std::env::var("ERDTREE_UI_PREVIEW").unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    let mut ctx=Context::create();
    ctx.set_ini_filename(None);
    ctx.io_mut().display_size=[1920.,1080.];
    ctx.io_mut().delta_time=1./60.;
    let font=std::fs::read("../scene-assets/fonts/TowerSerif-Regular.otf").unwrap();
    ctx.fonts().add_font(&[FontSource::TtfData{data:&font,size_pixels:20.,config:Some(FontConfig{glyph_ranges:FontGlyphRanges::chinese_full(),..Default::default()})}]);
    let atlas=ctx.fonts().build_rgba32_texture();
    std::fs::write(dir.join("font.rgba"),atlas.data).unwrap();
    std::fs::write(dir.join("font.size"),format!("{} {}",atlas.width,atlas.height)).unwrap();
    crate::oath_art::preview();
    let art=crate::oath_art::reliquary().unwrap();
    let mut sample=Legacy::default();
    for id in [3,6,2,1,1] {sample.inscriptions.upgrade_core(id,10000).unwrap();}
    sample.inscriptions.toggle_core(1).unwrap();
    let mut legacy=Some(((0,0),sample));
    if std::env::var_os("ERDTREE_TREE_PREVIEW").is_some() {
        let mut state=InscriptionState{mode:1,col:2,..Default::default()};
        for frame in 0..18 {
            let ui=ctx.frame();
            ui.window("##tree-preview").position([0.,0.],Condition::Always).size([1920.,1080.],Condition::Always)
                .flags(WindowFlags::NO_DECORATION|WindowFlags::NO_BACKGROUND).build(||{
                    super::draw(ui,&mut |id|Some(TextureId::new(id as usize+1)),&mut state,&mut legacy,&mut None,false,1.2,0.,0.);
                });
            let data=ctx.render();
            if frame==17 {crate::reward_ui::write_frame(&dir.join("tree.draw"),data,1920,1080);}
        }
        return;
    }
    let mut state=InscriptionState{mode:2,..Default::default()};
    for frame in 0..=66 {
        let ui=ctx.frame();
        if frame==1 {
            state.motion.start(Item::Core(1),Beat::Overload,ui.time());
            state.case.travel=Some((1,3,true,ui.time()));
        }
        draw(ui,&mut |id|Some(TextureId::new(id as usize+1)),art,&mut state,&mut legacy,&mut None,false);
        let data=ctx.render();
        assert!(data.total_vtx_count>0);
        if frame==66 || frame==19 || std::env::var_os("ERDTREE_RELIC_ANIMATION").is_some() && frame%2==0 {
            crate::reward_ui::write_frame(&dir.join(format!("relic-{frame}.draw")),data,1920,1080);
        }
    }
}

#[test]
fn clasp_is_transparent_and_keeps_clear_of_adjacent_slots() {
    let bytes=std::fs::read(format!("../scene-assets/reward-icons/{CLASP_ICON}.rgba")).unwrap();
    assert_eq!(bytes.len(),160*160*4);
    assert_eq!(bytes[3],0);
    assert!(bytes[4*(80*160+80)+3]>230);
    for slots in SLOTS.windows(2) {
        assert!(slots[1][0]-slots[0][0]>CLASP_WIDTH);
    }
}

#[test]
fn landing_follows_flight_and_fades_at_rest() {
    assert_eq!(travel_phase(0.),(0.,0.));
    assert_eq!(travel_phase(0.57),(1.,0.));
    assert_eq!(travel_phase(1.),(1.,1.));
    let (mid,impact)=travel_phase(0.34);
    assert!((mid-0.5).abs()<0.001 && impact==0.);
    assert!(travel_phase(0.78).1>0.4);
    assert_eq!(settle(0.),1.);
    assert!(settle(0.12)<1.);
    assert_eq!(settle(1.),1.);
}

#[test]
fn carousel_and_flight_cover_all_cores() {
    assert_eq!(step(0, -1), CORES.len()-1);
    assert_eq!(step(CORES.len()-1, 1), 0);
    for slot in SLOTS {
        assert_eq!(flight(slot, 0.0).0, DISPLAY);
        let (end, width) = flight(slot, 1.0);
        assert_eq!(end, slot);
        assert_eq!(width, SLOT_SIZE);
    }
}
