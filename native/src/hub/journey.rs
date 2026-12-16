use std::{fs,io,path::Path,sync::Mutex};
use crate::{loadout::kit::Kit,suspension::atomic_write};
use eldenring::cs::PlayerGameData;
use erdtree_tower::{Run,suspension::Snapshot};
use super::slot_path;

type Owner=(u32,i32);
#[derive(Clone,Copy)]
struct Selection {owner:Owner,current:u8,next:u8,restore:bool,failed:bool}
static SELECTED:Mutex<Option<Selection>>=Mutex::new(None);
fn root()->&'static Path{crate::LOG_PATH.parent().unwrap()}
pub(crate) fn read(dir:&Path,owner:Owner)->io::Result<(u8,u8)>{
    let text=match fs::read_to_string(slot_path(dir,owner,"journey",1)){
        Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok((1,1)),
        other=>other?,
    };
    let mut slots=text.split_whitespace().map(|v|v.parse::<u8>().ok());
    match (slots.next(),slots.next(),slots.next()){
        (Some(Some(a @ 1..=10)),Some(Some(b @ 1..=10)),None)=>Ok((a,b)),
        _=>Err(io::Error::other("旅程槽位记录损坏")),
    }
}
pub(super) fn choose(dir:&Path,owner:Owner,from:u8,to:u8)->Result<(),String>{
    if !(1..=10).contains(&from)||!(1..=10).contains(&to){return Err("无效存档位".into());}
    atomic_write(&slot_path(dir,owner,"journey",1),&format!("{from} {to}"))
}
pub(crate) fn bind(owner:Owner)->io::Result<()>{
    let mut state=SELECTED.lock().unwrap();
    if state.is_some_and(|s|s.owner==owner){return Ok(());}
    let (previous,current)=read(root(),owner)?;
    let dir=slot_path(root(),owner,"json",current);
    fs::create_dir_all(dir.parent().unwrap())?;
    *state=Some(Selection{owner,current,next:current,restore:previous!=current,failed:false});
    Ok(())
}
fn selection(owner:Owner)->Option<Selection>{SELECTED.lock().unwrap().filter(|s|s.owner==owner)}
pub(crate) fn active(owner:Owner)->u8{selection(owner).map_or(1,|s|s.current)}
pub(super) fn pending(owner:Owner)->bool{selection(owner).is_some_and(|s|s.current!=s.next)}
pub(super) fn restoring(owner:Owner)->bool{selection(owner).is_some_and(|s|s.restore)}

fn load(owner:Owner,slot:u8,run:&Run)->Result<Kit,String>{
    let text=fs::read_to_string(slot_path(root(),owner,"kit",slot)).map_err(|_|"找不到本局装备快照")?;
    let kit=Kit::decode(&text,owner,slot)?;
    kit.validate(run)?;
    Ok(kit)
}
pub(super) fn schedule(owner:Owner,target:u8,run:Option<&Run>,data:&PlayerGameData)->Result<(),String>{
    let current=selection(owner).ok_or("当前角色未绑定")?.current;
    if owner.0!=data.character_id||!(1..=10).contains(&target){return Err("角色或槽位不匹配".into());}
    if target!=current {
        if super::path(owner,"party-award").exists()||super::path(owner,"reconnect").exists(){
            return Err("请先完成联机领奖或重连，再暂退切换。".into());
        }
        let file=|ext|slot_path(root(),owner,ext,target);
        if file("paused").try_exists().map_err(|e|e.to_string())? {
            let text=fs::read_to_string(file("paused")).map_err(|e|e.to_string())?;
            load(owner,target,&Snapshot::decode(&text,owner)?)?;
        } else if ["autosave","json","reset","party-award","pause-tmp","reconnect"].iter().any(|ext|file(ext).exists()){
            return Err("目标槽位有未完成的旅程记录，已停止切换".into());
        }
        if let Some(run)=run {
            if !super::path(owner,"paused").exists(){return Err("请先继续旅程并用 F6 暂退，再切换存档位。".into());}
            let kit=Kit::capture(data,owner,current,run)?;
            let text=serde_json::to_string(&kit).map_err(|e|e.to_string())?;
            Kit::decode(&text,owner,current)?.validate(run)?;
            let path=slot_path(root(),owner,"kit",current);
            atomic_write(&path,&text)?;
            load(owner,current,run)?;
            crate::suspension::save(owner,run)?;
        }
    }
    choose(root(),owner,current,target)?;
    if let Some(s)=SELECTED.lock().unwrap().as_mut(){s.next=target;}
    Ok(())
}
pub(super) fn restore(owner:Owner,run:Option<&Run>,data:&mut PlayerGameData)->Result<(),String>{
    let state=selection(owner).ok_or("当前角色未绑定")?;
    if state.failed{return Err("旅程装备恢复中止，已保留快照。请退出并重启游戏。".into());}
    if let Some(run)=run {
        let (previous,_)=read(root(),owner).map_err(|e|e.to_string())?;
        let result=load(owner,state.current,run).and_then(|kit|{
            kit.restore(data)?;
            kit.verify(&Kit::capture(data,owner,state.current,run)?)
        });
        if let Err(error)=result {
            if let Some(s)=SELECTED.lock().unwrap().as_mut(){s.failed=true;}
            crate::log(format!("JOURNEY_SLOT restore error: {error}"));
            choose(root(),owner,state.current,previous)?;
            crate::suspension::notice(format!("装备恢复失败：{error}。请正常退出并重启，将返回原槽位。"));
            return Err(error);
        }
    } else if super::path(owner,"paused").exists()||super::path(owner,"json").exists(){
        return Err("未能读取目标旅程，停止重置角色".into());
    }
    choose(root(),owner,state.current,state.current)?;
    if let Some(s)=SELECTED.lock().unwrap().as_mut(){s.restore=false;s.failed=false;}
    crate::log(format!("JOURNEY_SLOT selected={} resume={}",state.current,run.is_some()));
    Ok(())
}
