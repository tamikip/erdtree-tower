use super::{Ordering, PACKET, STICK, STEP, Step};
use eldenring::cs::{ChrInsExt, FieldInsHandle, ItemCategory, ItemId, PlayerGameData, SoloParamRepository, SpEffectParam, WorldChrMan};
use erdtree_tower::weapon_rolls::{self, HitStatus, WeaponPrefix};
use fromsoftware_shared::FromStatic;
use std::{sync::{LazyLock, OnceLock},time::Instant};

pub static ENABLED: LazyLock<bool> = LazyLock::new(|| std::env::var("TOWER_TEST_SCENARIO").as_deref()==Ok("plague"));
static START: OnceLock<Instant> = OnceLock::new();
pub fn active()->bool { START.get().is_some() }

fn equip(data:&mut PlayerGameData)->Result<(),String> {
    let (id,key)=erdtree_tower::affixes::CATALOG.iter().find_map(|i|{
        let spec=weapon_rolls::weapon_spec(i.id)?;
        if spec.tier!=3 || !matches!(spec.base_id,2000000|2010000) || weapon_rolls::hit_status(i.id).is_some(){return None;}
        weapon_rolls::debug_identity(i.id,Some(WeaponPrefix::PlagueBurst),&[],42).map(|key|(i.id,key))
    }).ok_or("no plague sword")?;
    crate::card_affixes::grant(data,id,Some(key),|data|crate::items::give_at_level(data,id,-1,Some(0)))?;
    let function=crate::items::checked_function(0x249160,&[0x40,0x53,0x55,0x56,0x57,0x41,0x56,0x48,0x81,0xec,0x90,0,0,0])?;
    crate::loadout::equip(data,1,Some(ItemId::new(ItemCategory::Weapon,id).map_err(|e|e.to_string())?),function)?;
    crate::log(format!("LIVE_TEST plague equipped id={id}"));
    Ok(())
}

pub fn tick(world:&mut WorldChrMan,foes:&[(FieldInsHandle,u8,u8)]) {
    if !*ENABLED || !STEP.lock().is_ok_and(|s|matches!(*s,Step::Room(1,_,_))){return;}
    let Some(&(handle,_,0))=foes.first() else{return};
    let Some(player)=world.main_player.as_ref() else{return};
    let ta=&player.chr_ins.modules.time_act;
    let anim=ta.anim_queue.get(ta.read_idx as usize).map_or(-1,|a|a.anim_id);
    let pos=player.chr_ins.modules.physics.position;
    let me=player.chr_ins.field_ins_handle;
    let tier=crate::dark_mechanics::weapon_trait_tier(player,weapon_rolls::PLAGUE_BURST_KIND);
    let Some(m)=world.chr_cam.map(|c|unsafe {c.as_ref()}.pers_cam.matrix) else{return};
    let Ok(repo)=(unsafe{SoloParamRepository::instance()}) else{return};
    let Some(dummy)=world.chr_ins_by_handle_mut(&handle) else{return};
    let ms=START.get_or_init(Instant::now).elapsed().as_millis() as u32;
    static LAST:super::AtomicU32=super::AtomicU32::new(u32::MAX);
    let last=LAST.swap(ms,Ordering::Relaxed);
    let b=dummy.modules.physics.position;
    let (x,z)=(b.0-pos.0,b.2-pos.2);
    let d=x.hypot(z);
    let hp=dummy.modules.data.hp;
    let max=dummy.modules.data.max_hp;
    let effects:Vec<_>=dummy.special_effect.entries().filter_map(|e|{
        let row=repo.get::<SpEffectParam>(e.param_id as u32)?;
        matches!(row.state_info(),2|5).then_some((e.param_id,row.state_info(),row.change_hp_rate(),row.change_hp_point(),e.removal_timer))
    }).collect();
    if ms/1000!=last/1000 || hp<5000 {
        crate::log(format!("LIVE_TEST plague ms={ms} d={d:.2} anim={anim} y={:.2} tier={tier:?} hp={hp}/{max} mine={} status={effects:?} last_by={}",pos.1-b.1,dummy.last_hit_by==me,dummy.last_hit_by));
    }
    if last<18900 && ms>=18900 {
        crate::log("LIVE_TEST plague poison phase");
    }
    for (at,status) in [(5500,HitStatus::Poison),(13500,HitStatus::Rot),(19000,HitStatus::Poison)] {
        if (at..at+1000).contains(&ms) && last/250!=ms/250 && effects.is_empty() {
            let row=weapon_rolls::buildup_row(status,750).unwrap();
            dummy.apply_speffect(row as i32,false);
            crate::log(format!("LIVE_TEST plague buildup ms={ms} status={status:?} row={row}"));
        }
    }
    if last==u32::MAX {
        crate::log(format!("LIVE_TEST plague me={me} target={handle}"));
    }
    if last<9000 && ms>=9000 {dummy.remove_speffect(9899532);}
    if d>3.0 && ms<3500 && last/500!=ms/500 {
        let p=&mut world.main_player.as_mut().unwrap().chr_ins.modules.physics;
        let result=crate::spirits::landing::move_native(p,[b.0+1.6,b.1+0.12,b.2]);
        crate::log(format!("LIVE_TEST plague approach {pos:?}->{b:?} {result:?}"));
    }
    if last<9000 && ms>=9000 {
        let data=unsafe{world.main_player.as_mut().unwrap().player_game_data.as_mut()};
        if let Err(e)=equip(data){crate::log(format!("LIVE_TEST preparation failed {e}"));}
    }
    let scale=30000.0/d.max(0.1);
    let right=((m.0.0*x+m.0.2*z)*scale) as i16;
    let ahead=((m.2.0*x+m.2.2*z)*scale) as i16;
    STICK.store((right as u16 as u32)|((ahead as u32)<<16),Ordering::Release);
    let attack=[4000,7000,12000,15500,21300,24500].into_iter().any(|at|(at..at+160).contains(&ms));
    let forward=if ms<26000 && d>1.05 {0x80000000}else{0};
    PACKET.store(((ms/30+1)<<16)|forward|if attack{0x200}else if (10500..10640).contains(&ms){0x8000}else{0},Ordering::Release);
    if last<27000 && ms>=27000 {crate::log("LIVE_TEST plague complete");}
}
