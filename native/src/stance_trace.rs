use std::sync::Mutex;
use std::sync::atomic::{AtomicU32,Ordering};
use std::time::{Duration,Instant};
use eldenring::cs::{ChrIns,FieldInsHandle,WorldChrMan};

static LINES:AtomicU32=AtomicU32::new(0);
static LAST:Mutex<Vec<(FieldInsHandle,Instant)>>=Mutex::new(Vec::new());

static HIT_LINES:AtomicU32=AtomicU32::new(0);

fn rates(chr:&ChrIns)->Vec<(i32,f32)> {
    chr.special_effect.entries().filter_map(|e|{
        // Inspect the active row, including effects created by Seamless after loading.
        let row=unsafe {e.param_data?.as_ref()};
        let rate=row.sa_receive_damage_rate();
        (row.state_info()==282 || rate!=1.0).then_some((e.param_id,rate))
    }).take(16).collect()
}

pub fn hits(chr:&ChrIns,previous:Option<f32>,group:&[(FieldInsHandle,(f32,f32))],now:f32,recover:f32) {
    if !super::diagnostics::verbose() || HIT_LINES.fetch_add(1,Ordering::Relaxed)>=400 {return;}
    let armor=&chr.modules.super_armor;
    let samples:Vec<_>=group.iter().map(|h|h.1).collect();
    super::log(format!("STANCE_TRACE hit npc={} count={} prev={previous:?} snapshots_bonus={samples:?} raw={now:.3} final={:.3} recover={recover:.2}->{:.2} broken={} receive={:?}",
        chr.npc_param_id,group.len(),armor.sa_durability,armor.recover_time,armor.poise_broken_state,rates(chr)));
}

pub fn observe(world:&WorldChrMan,handles:&[FieldInsHandle]) {
    if !super::diagnostics::verbose()||LINES.load(Ordering::Relaxed)>=400 {return;}
    let Ok(mut last)=LAST.try_lock() else{return};
    let now=Instant::now();
    for handle in handles {
        if last.iter().any(|(h,t)|h==handle&&now.duration_since(*t)<Duration::from_secs(3)) {continue;}
        let Some(chr)=world.chr_ins_by_handle(handle) else{continue};
        if chr.modules.data.hp<=0 {continue;}
        last.retain(|(h,_)|h!=handle);
        if last.len()>64 {last.clear();}
        last.push((*handle,now));
        let (armor,tough)=(&chr.modules.super_armor,&chr.modules.toughness);
        let effects:Vec<i32>=chr.special_effect.entries().map(|e|e.param_id).take(16).collect();
        if LINES.fetch_add(1,Ordering::Relaxed)<400 {
            super::log(format!("STANCE_TRACE npc={} model={} hp={}/{} sa={:.1}/{:.1} sa_recover={:.2} broken={} toughness={:.1}/{:.1} t_recover={:.2} effects={effects:?} receive={:?}",
                chr.npc_param_id,chr.npc_id,chr.modules.data.hp,chr.modules.data.max_hp,armor.sa_durability,armor.sa_durability_max,armor.recover_time,armor.poise_broken_state,
                tough.toughness,tough.toughness_max,tough.recover_time,rates(chr)));
        }
    }
}
