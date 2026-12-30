//! HansFix 死瞳调试页（F8 调试台「死瞳实验」页）：只在调试模式（tower-debug.enable / debug=1）下生效。
//! 原型阶段的冲刺、大招、射击动作替换、拉弓预览、特效试放都已并进正式机制或放弃，r56 删掉，只留：
//! - 记录（勾「记录」时写日志）：手上武器、动作切换、身上特效增减、本机弹体、命中（伤害、失衡值、最近一箭）；
//! - 死瞳标记冷却条的位置调整（存 deadeye-hud.ini）；
//! - 调瞳数（覆盖旅程里的瞳，方便测阶段与冷却）；
//! - 第二阶段箭的追踪参数试调；死瞳标记的实时状态。
//! 记录开关存在日志目录的 deadeye-lab.txt。
use std::{sync::{Mutex,atomic::{AtomicU64,Ordering}},time::{Duration,Instant}};
use eldenring::cs::{ChrAsmHand,EquipParamWeapon,PlayerIns,SoloParamRepository};
use fromsoftware_shared::FromStatic;

struct Lab {
    trace:bool,loaded:bool,lines:u32,
    /// 上一帧的动作、身上特效、手上武器（参数编号, 动作类别）
    anim:i32,effects:Vec<i32>,held:Vec<(u32,u8)>,
    /// 调试台给的瞳（0 = 不覆盖）
    eyes:u32,
    /// 第二阶段箭试调
    tune_stop:f32,tune_rehit:f32,tune_note:String,
    /// 命中记录（新的在上）、最近一支本机弹体（时间、行为编号）
    hits:Vec<String>,last_shot:Option<(Instant,i32)>,
}
static LAB:Mutex<Option<Lab>>=Mutex::new(None);
static RECORDING:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
static LOCAL:AtomicU64=AtomicU64::new(u64::MAX);
/// 调试台点了「给一个死瞳的卢恩」，tick 里发
static GIVE_RUNE:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
static CURRENT_ANIM:AtomicU64=AtomicU64::new(0);
/// 命中记录：扣血观察在别的任务里，先放这里，tick 里写日志
static HIT_LINES:Mutex<Vec<String>>=Mutex::new(Vec::new());
/// 上一帧附近敌人的 (句柄, 血量, 失衡值)
static FOES:Mutex<Vec<(u64,i32,f32)>>=Mutex::new(Vec::new());
/// 一次启动最多写这么多行，免得日志太大
const MAX_LINES:u32=20_000;

fn config_path()->std::path::PathBuf {crate::LOG_PATH.with_file_name("deadeye-lab.txt")}
fn parse_trace(text:&str)->bool {
    text.lines().filter_map(|l|l.split_once('=')).find(|(k,_)|k.trim()=="trace").is_some_and(|(_,v)|matches!(v.trim(),"1"|"true"|"TRUE"|"True"))
}
fn with<R>(f:impl FnOnce(&mut Lab)->R)->Option<R> {
    let mut guard=LAB.lock().ok()?;
    let lab=guard.get_or_insert_with(||Lab{trace:false,loaded:false,lines:0,anim:-1,effects:Vec::new(),held:Vec::new(),eyes:0,
        tune_stop:super::deadeye::STAGE2_STOP,tune_rehit:0.0,tune_note:String::new(),hits:Vec::new(),last_shot:None});
    if !lab.loaded {lab.loaded=true;if let Ok(text)=std::fs::read_to_string(config_path()) {lab.trace=parse_trace(&text);}}
    Some(f(lab))
}
impl Lab {
    fn log(&mut self,line:String) {if self.trace&&self.lines<MAX_LINES {self.lines+=1;crate::log(line);}}
}
fn handle(h:&eldenring::cs::FieldInsHandle)->u64 {super::deadeye_ids::handle_key(h)}
/// 手上两把武器（参数编号, 动作类别）
fn held(player:&PlayerIns)->Vec<(u32,u8)> {
    let Ok(params)=(unsafe {SoloParamRepository::instance()}) else{return Vec::new()};
    let asm=&player.chr_asm;
    [ChrAsmHand::Left,ChrAsmHand::Right].iter().map(|h|asm.equipment_param_ids[asm.equipment.active_weapon_slot(*h) as usize])
        .filter(|v|*v>0).filter_map(|v|params.get::<EquipParamWeapon>(v as u32).map(|r|(v as u32,r.wepmotion_category()))).collect()
}

/// 每帧（runtime）：记录手上武器、动作、身上特效；把调试台的瞳交给正式机制
pub fn tick(player:&mut PlayerIns) {
    if !crate::debug_menu::enabled() {return;}
    let solo=crate::debug_menu::solo();
    if GIVE_RUNE.swap(false,Ordering::AcqRel)&&solo {
        let r=super::items::give(&[((0x40000000|super::deadeye_rune::GOODS) as i32,1,-1)]);
        super::log(format!("DEADEYE_RUNE debug give: {r:?}"));
    }
    let trace=with(|lab|{
        if !solo {lab.eyes=0;}
        super::deadeye::DEBUG_EYES.store(if lab.eyes>0 {lab.eyes as i32} else {-1},Ordering::Relaxed);
        lab.trace
    }).unwrap_or(false);
    RECORDING.store(trace,Ordering::Relaxed);
    if !trace&&!crate::debug_menu::open() {return;}
    let chr=&player.chr_ins;
    LOCAL.store(handle(&chr.field_ins_handle),Ordering::Relaxed);
    let t=&chr.modules.time_act;
    let anim=t.anim_queue.get(t.read_idx as usize).map_or(-1,|a|a.anim_id);
    CURRENT_ANIM.store(anim as u32 as u64,Ordering::Relaxed);
    if !trace {let _=with(drain_hits);return;}
    let weapons=held(player);
    let _=with(|lab|{
        let effects:Vec<i32>={let mut v:Vec<i32>=chr.special_effect.entries().map(|e|e.param_id).collect();v.sort_unstable();v.dedup();v};
        let physics=&chr.modules.physics;
        let (y,falling,touching)=(physics.position.1,physics.is_falling,physics.is_touching_ground);
        let tae=chr.modules.action_request.action_request_queue.current_tae_id;
        if weapons!=lab.held {lab.log(format!("DEADEYE_WEAPONS held={weapons:?}（参数编号, 动作类别）"));lab.held=weapons;}
        if anim!=lab.anim {
            lab.anim=anim;
            lab.log(format!("DEADEYE_ANIM anim={anim} tae={tae} y={y:.3} fall={} touch={}",u8::from(falling),u8::from(touching)));
        }
        if effects!=lab.effects {
            let added:Vec<i32>=effects.iter().filter(|e|!lab.effects.contains(e)).copied().collect();
            let removed:Vec<i32>=lab.effects.iter().filter(|e|!effects.contains(e)).copied().collect();
            lab.effects=effects;
            lab.log(format!("DEADEYE_SPEFFECT add={added:?} remove={removed:?} anim={anim}"));
        }
        drain_hits(lab);
    });
}

/// 弹体钩子里调用（只读）：记录本机玩家的弹体
pub fn observe_spawn(data:&[u8;0x110]) {
    if !crate::debug_menu::enabled()||(!RECORDING.load(Ordering::Relaxed)&&!crate::debug_menu::open()) {return;}
    let owner=u64::from_le_bytes(data[0..8].try_into().unwrap());
    if owner!=LOCAL.load(Ordering::Relaxed) {return;}
    let i=|o:usize|i32::from_le_bytes(data[o..o+4].try_into().unwrap());
    let anim=CURRENT_ANIM.load(Ordering::Relaxed) as u32 as i32;
    let _=with(|lab|{
        lab.log(format!("DEADEYE_BULLET bullet={} behavior={} magic={} goods={} dummy={} anim={anim}",i(0x14),i(0x08),i(0x0c),i(0x18),i(0x1c)));
        lab.last_shot=Some((Instant::now(),i(0x08)));
    });
}

/// 调试台每帧（debug_menu）：附近敌人掉血时记一行（伤害、失衡值变化）
pub fn poll_hits(world:&eldenring::cs::WorldChrMan) {
    if !crate::debug_menu::enabled() {return;}
    if !RECORDING.load(Ordering::Relaxed)&&!crate::debug_menu::open() {
        if let Ok(mut foes)=FOES.try_lock(){foes.clear();}
        return;
    }
    let Some(player)=world.main_player.as_ref() else{return};
    let me=player.chr_ins.field_ins_handle;
    let o=&player.chr_ins.modules.physics.position;let origin=[o.0,o.1,o.2];
    let friends:Vec<eldenring::cs::FieldInsHandle>=world.player_chr_set.characters().map(|p|p.chr_ins.field_ins_handle)
        .chain(world.summon_buddy_chr_set.characters().map(|c|c.field_ins_handle)).chain(std::iter::once(me)).collect();
    let Ok(mut foes)=FOES.try_lock() else{return};
    let mut next=Vec::with_capacity(foes.len());let mut lines=Vec::new();
    for chr in world.chr_sets.iter().flatten().flat_map(|set|set.characters()) {
        if friends.contains(&chr.field_ins_handle)||chr.debug_flags.character_disabled() {continue;}
        let p=&chr.modules.physics.position;
        if (p.0-origin[0]).powi(2)+(p.1-origin[1]).powi(2)+(p.2-origin[2]).powi(2)>80.0*80.0 {continue;}
        let h=handle(&chr.field_ins_handle);
        let (hp,sa,sa_max)=(chr.modules.data.hp,chr.modules.super_armor.sa_durability,chr.modules.super_armor.sa_durability_max);
        if let Some(&(_,hp0,sa0))=foes.iter().find(|f|f.0==h) && hp<hp0 {
            lines.push(format!("目标 {} 伤害 {}（血 {hp0}→{hp}） 失衡值 {sa:.1}/{sa_max:.1} 这一下少了 {:.1}",chr.npc_param_id,hp0-hp,(sa0-sa).max(0.0)));
        }
        if hp>0 {next.push((h,hp,sa));}
    }
    *foes=next;
    if !lines.is_empty()&&let Ok(mut v)=HIT_LINES.try_lock() {v.extend(lines);v.truncate(64);}
}
fn drain_hits(lab:&mut Lab) {
    let lines:Vec<String>={let Ok(mut v)=HIT_LINES.try_lock() else{return};std::mem::take(&mut *v)};
    for line in lines {
        let shot=lab.last_shot.filter(|(t,_)|t.elapsed()<Duration::from_secs(10))
            .map_or("近 10 秒没射箭".into(),|(t,b)|format!("最近一箭 行为 {b} {:.2} 秒前",t.elapsed().as_secs_f32()));
        let line=format!("{line}　{shot}");
        lab.log(format!("DEADEYE_HIT {line}"));
        lab.hits.insert(0,line);lab.hits.truncate(10);
    }
}

/// 调试菜单里的「死瞳实验」页
pub fn draw(ui:&hudhook::imgui::Ui) {
    let _=with(|lab|{
        if ui.checkbox("记录手上武器、动作、身上特效、弹体、命中（写日志）",&mut lab.trace) {
            let _=std::fs::write(config_path(),format!("trace={}\n",u8::from(lab.trace)));
        }
        // 死瞳标记冷却条的位置（按 1920×1080 写，存 deadeye-hud.ini）
        {
            let mut bar=super::deadeye_mark::skill_bar();
            let mut preview=super::deadeye_mark::SKILL_BAR_PREVIEW.load(Ordering::Relaxed);
            if ui.checkbox("死瞳标记冷却条：一直显示（对准左下战技名横条用）",&mut preview) {super::deadeye_mark::SKILL_BAR_PREVIEW.store(preview,Ordering::Relaxed);}
            let mut changed=false;
            changed|=ui.slider("冷却条 左",0.0,1920.0,&mut bar[0]);
            changed|=ui.slider("冷却条 上",0.0,1080.0,&mut bar[1]);
            changed|=ui.slider("冷却条 宽",10.0,800.0,&mut bar[2]);
            changed|=ui.slider("冷却条 高",4.0,120.0,&mut bar[3]);
            if changed {super::deadeye_mark::set_skill_bar(bar);}
            if ui.small_button("保存冷却条位置") {
                let r=super::deadeye_mark::save_skill_bar();
                super::log(format!("DEADEYE skill bar saved {bar:?}: {r:?}"));
            }
        }
        ui.separator();
        ui.text(format!("调试用的瞳：{}（0 = 用旅程里的瞳）",lab.eyes));ui.same_line();
        if ui.small_button("瞳 +1") {lab.eyes=(lab.eyes+1).min(4);} ui.same_line();
        if ui.small_button("清零") {lab.eyes=0;}
        if ui.small_button("给一个死瞳的卢恩") {GIVE_RUNE.store(true,Ordering::Release);}
        ui.separator();
        ui.text("第二阶段箭（直接改参数里的第二阶段弹体行，重启游戏恢复）：");
        ui.slider("离目标多近停止追踪（米，0 = 一直追）",0.0,10.0,&mut lab.tune_stop);
        ui.slider("同一目标再次命中的间隔（秒，0 = 只命中一次）",0.0,5.0,&mut lab.tune_rehit);
        if ui.small_button("写入第二阶段箭") {
            let n=super::deadeye::tune_stage2(lab.tune_stop,lab.tune_rehit);
            lab.tune_note=format!("已改 {n} 行：停止追踪 {:.1} 米，再次命中间隔 {:.1} 秒",lab.tune_stop,lab.tune_rehit);
            let line=lab.tune_note.clone();lab.log(format!("DEADEYE_TUNE {line}"));
        }
        if !lab.tune_note.is_empty() {ui.same_line();ui.text(&lab.tune_note);}
        ui.separator();
        ui.text("死瞳标记：");
        for line in super::deadeye_mark::debug_lines() {ui.text(line);}
        ui.separator();
        ui.text("最近的命中（新的在上）：");
        for h in &lab.hits {ui.text_wrapped(h);}
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trace_setting_defaults_off_and_reads_old_files() {
        assert!(!parse_trace(""));assert!(!parse_trace("dash_mult=3\n"));
        assert!(!parse_trace("trace=0\nult=1\n"));assert!(parse_trace("trace=1"));
    }
}
