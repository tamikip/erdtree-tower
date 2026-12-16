use crate::{archive_style::{self as style,GOLD,MUTED,WHITE,Tone},hub::slot_path,i18n::t};
use erdtree_tower::{Run,Phase,suspension::Snapshot};
use hudhook::imgui::{Condition,Key,Ui,WindowFlags};
use std::{fs,path::Path};

fn describe(root:&Path,owner:(u32,i32),slot:u8)->(String,String) {
    let file=|ext|slot_path(root,owner,ext,slot);
    let empty=||(t("暂无旅程"),String::new());
    if file("reset").exists(){return (t("等待重置"),String::new());}
    for ext in ["paused","autosave","json","pause-tmp"] {
        let path=file(ext);
        if !path.exists(){continue;}
        let Ok(text)=fs::read_to_string(path) else{return (t("无法读取"),String::new())};
        let result=if ext=="json"{Run::decode(&text)}else{Snapshot::decode(&text,owner)};
        let Ok(run)=result else{return (t("无法读取"),String::new())};
        if matches!(run.phase,Phase::Dead|Phase::Won){return empty();}
        let title=format!("{}   ·   {} {}   /   {} {}",t(crate::map_ui::class_name(run.class)),t("幕"),run.act,t("层"),run.reached_layer.max(1));
        return (title,format!("{}   {}",t("种子"),run.initial_seed.unwrap_or(run.seed)));
    }
    empty()
}

pub struct Manager {
    owner:(u32,i32),active:u8,next:u8,focus:u8,rows:[(String,String);10],opened:Option<f64>,
}
impl Manager {
    pub fn new(owner:(u32,i32),active:u8)->Self {
        let root=crate::LOG_PATH.parent().unwrap();
        let next=crate::hub::journey::read(root,owner).map_or(active,|(_,target)|target);
        Self{owner,active,next,focus:next,rows:std::array::from_fn(|i|describe(root,owner,i as u8+1)),opened:None}
    }
    pub fn draw(&mut self,ui:&Ui)->bool {
        let size=ui.io().display_size;
        let s=(size[0]/1600.).min(size[1]/900.);
        let p=|x:f32,y:f32|[size[0]*0.5+(x-800.)*s,size[1]*0.5+(y-450.)*s];
        let ready=ui.time()-*self.opened.get_or_insert(ui.time())>0.3;
        let press=|a,b|ready&&(ui.is_key_pressed_no_repeat(a)||ui.is_key_pressed_no_repeat(b));
        if press(Key::UpArrow,Key::GamepadDpadUp){self.focus=(self.focus+7)%10+1;}
        if press(Key::DownArrow,Key::GamepadDpadDown){self.focus=(self.focus+1)%10+1;}
        if press(Key::LeftArrow,Key::GamepadDpadLeft)||press(Key::RightArrow,Key::GamepadDpadRight){self.focus=((self.focus-1)^1)+1;}
        let mut close=press(Key::Escape,Key::GamepadFaceRight);
        let mut apply=press(Key::Enter,Key::GamepadFaceDown);
        crate::oath_art::background(&ui.get_background_draw_list(),size);
        ui.window("##journey-slots").position([0.,0.],Condition::Always).size(size,Condition::Always)
            .flags(WindowFlags::NO_DECORATION|WindowFlags::NO_BACKGROUND|WindowFlags::NO_MOVE|WindowFlags::NO_NAV).build(||{
            let line=|y,text:&str,color,scale|style::centered(ui,text,p(100.,y),p(1500.,y+42.),color,scale,s);
            line(40.,"旅程存档管理",GOLD,1.65);
            line(96.,"同一角色可保留十局旅程。每局独立保存等级和装备，局外养成共享。",WHITE,1.);
            for (i,(title,seed)) in self.rows.iter().enumerate(){
                let id=i as u8+1;
                let x=156.+(i%2) as f32*656.;let y=166.+(i/2) as f32*106.;
                let (min,max)=(p(x,y),p(x+632.,y+88.));
                ui.set_cursor_screen_pos(min);
                if ui.invisible_button(format!("slot-{id}"),[632.*s,88.*s])&&ready{self.focus=id;}
                style::card(&ui.get_window_draw_list(),min,max,self.focus==id,ui.is_item_hovered(),s);
                style::centered(ui,&format!("{id:02}"),min,p(x+90.,y+88.),GOLD,1.5,s);
                style::centered(ui,title,p(x+90.,y+8.),p(x+488.,y+46.),WHITE,1.04,s);
                style::centered(ui,seed,p(x+90.,y+46.),p(x+488.,y+80.),MUTED,0.86,s);
                let badge=if id==self.active{"当前"}else if id==self.next{"下次启动"}else{""};
                style::centered(ui,badge,p(x+488.,y),max,GOLD,0.92,s);
            }
            line(700.,"联机请先全队暂退，重启后各自载入对应进度再组队。",MUTED,1.);
            apply|=style::button_pad(ui,"switch-slot","下次启动使用选中槽位",Some(crate::pad::CONFIRM),p(440.,774.),p(894.,834.),Tone::Primary,s);
            close|=style::button_pad(ui,"exit-slots","返回",Some(crate::pad::BACK),p(916.,774.),p(1160.,834.),Tone::Normal,s);
        });
        if ready&&apply&&!close {
            if let Ok(mut request)=super::SLOT.lock(){*request=Some((self.owner,self.focus));}
            return true;
        }
        close
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn journey_slot_preview_only_reads_selected_character_and_never_rewrites_files(){
        let root=std::env::temp_dir().join(format!("tower-slots-{}",crate::party::random_entropy().unwrap()));
        let owner=(42,1);let path=slot_path(&root,owner,"paused",10);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let run=Run::new(31245,erdtree_tower::Class::Hero);
        let text=Snapshot::encode(owner,&run).unwrap();
        fs::write(&path,&text).unwrap();
        assert!(describe(&root,owner,10).1.contains("31245"));
        assert!(describe(&root,owner,1).1.is_empty());
        assert!(describe(&root,(42,2),10).1.is_empty());
        assert_eq!(fs::read_to_string(path).unwrap(),text);
        fs::remove_dir_all(root).unwrap();
    }
}
