use eldenring::cs::{CSSessionManager,ChrInsExt,FieldInsHandle,LobbyState,NpcParam,NpcThinkParam,SoloParamRepository,SpEffectParam,WorldChrMan};
use fromsoftware_shared::FromStatic;
pub const GROWTH_FIRST:i32=9640000;
/// 无尽模式第 4 幕起动态写入生命/攻击倍率的常驻敌人效果行（TowerScalingAssets 写入 regulation.bin）
pub const ENDLESS_EFFECT:i32=GROWTH_FIRST+20;
const TIER_FIRST:i32=9641000;
const ACT3_WEAK_TIER:i32=TIER_FIRST+12*10;
const ACT3_ELITE_TIER:i32=TIER_FIRST+14*10;
const ACT3_BOSS_TIER:i32=TIER_FIRST+16*10;

// 只调整塔专用行，原值校验避免重复缩放或覆盖其他版本的改动。
const POOL_HP:&[(u32,u32,u32)]=&[
    (957800095,2585,1680), // 巨型熊
    (957900095,5236,1833), // 魔像巨人（戟）
    (957901095,2442,1832), // 魔像巨人（大弓）
    (950000109,2447,1835), // 死亡仪式鸟
    (950000219,2713,2035), // 腐败树灵
    (950000319,2834,2126), // 老将尼奥
];
const POOL_TIERS:[u32;4]=[950000196,950000061,950400000,950810000];
/// NPC、原始 HP、原区域效果、第四幕单人满层目标 HP（不含律法与词条）。
const NIGHTLORDS:&[(u32,u32,i32,u32)]=&[
    (75000084,12500,20007070,45000), // 格拉狄乌斯
    (75110010,25000,20007020,50000), // 艾德雷
    (75610000,22500,20007100,45000), // 利普拉
    (75802010,22500,20007100,60000), // 布德奇冥
    (49010010,24000,7120,55000),     // 卡莉果
    (76000010,17500,7140,50000),     // 弗格尔
    (76100010,15000,7140,50000),     // 史柴格斯
    (76200000,15000,7140,45000),     // 哈尔莫尼亚
    (75200020,27500,7070,20000),     // 格诺斯塔
    (75300010,32500,7070,30000),     // 弗堤士
    (75210000,27500,7120,15000),     // 亚尼姆斯
];
const OTHER_BOSS_TIERS:&[(u32,i32,i32)]=&[
    (76600000,7140,9641090),        // 巨型污秽尸体
    (21202056,7200,ACT3_BOSS_TIER), // “腐败女神”玛莲妮亚（二阶段）
    (47200070,7160,ACT3_BOSS_TIER), // “初始之王”葛孚雷（一阶段）
];
/// 火山官邸变体蛇人与岩浆史莱姆继承了原版 fireDamageCutRate=0.0（100% 火焰免疫），导致火系流派直伤归零；
/// 统一改为 0.4（保留 60% 高火抗但不再免疫）。
const FIRE_IMMUNE_ROWS:[u32;3]=[
    939501138, // 蛇人（熔岩鞭）
    939504038, // 巨型脑袋蛇人法师
    955000000, // 岩浆史莱姆
];
const FIRE_IMMUNE_CUT_RATE:f32=0.4;
fn balance_fire_immunity_row(id:u32,row:&mut eldenring::param::NPC_PARAM_ST)->bool {
    if !FIRE_IMMUNE_ROWS.contains(&id) || row.fire_damage_cut_rate() > 0.01 {return false;}
    row.set_fire_damage_cut_rate(FIRE_IMMUNE_CUT_RATE);
    true
}
/// 夜王/污秽尸体 NpcThinkParam 脱战或视野过窄修补（同时覆盖基础版与拓展包）：
/// - 利普拉（75600020）原表 backhomeDist=30/backhomeBattleDist=12 导致玩家稍远就强制脱战回位；
/// - 卡莉果（49000002）原表 eye_ang=20/20、backhome=60/70；
/// - 艾德雷（75110001）原表 backhome=60/70；
/// - 污秽尸体（76500000/76510000/76600000）原表 eye_dist=11~30、backhome=30/12~20。
const NIGHTLORD_THINKS:[u32;6]=[49000002,75110001,75600020,76500000,76510000,76600000];
fn balance_nightlord_think_row(row:&mut eldenring::param::NPC_THINK_PARAM_ST)->bool {
    let mut changed=false;
    if row.eye_dist()<100 {row.set_eye_dist(100);changed=true;}
    if row.eye_ang_x()<90 {row.set_eye_ang_x(90);changed=true;}
    if row.eye_ang_y()<120 {row.set_eye_ang_y(120);changed=true;}
    if row.backhome_dist()<9999 {row.set_backhome_dist(9999);changed=true;}
    if row.backhome_battle_dist()<9999 {row.set_backhome_battle_dist(9999);changed=true;}
    if row.max_backhome_dist()<9999 {row.set_max_backhome_dist(9999);changed=true;}
    if row.sight_target_forget_time()<60.0 {row.set_sight_target_forget_time(60.0);changed=true;}
    changed
}
fn balance_corvian_think(row:&mut eldenring::param::NPC_THINK_PARAM_ST)->bool {
    if row.battle_goal_id()!=943010 {return false;}
    let mut changed=balance_nightlord_think_row(row);
    if row.battle_start_dist()<100 {row.set_battle_start_dist(100);changed=true;}
    if row.logic_id()==943010 {
        row.set_logic_id(10000);
        changed=true;
    }
    changed
}
const WOLF_ENGAGED:i32=1013020;
fn prepare_northern_wolf(id:u32,row:&mut eldenring::param::NPC_PARAM_ST)->bool {
    // c9420/c9850 normally enter pursuit through TAE 3000/3001 or a hit reaction.
    if !matches!((id,row.behavior_variation_id()),(987009420,94200)|(987009850,98500))
        || row.team_type()!=6 || row.sp_effect_id16()>0 {return false;}
    row.set_sp_effect_id16(WOLF_ENGAGED);
    true
}
const ERTE_ARENA_THINKS:[(u32,i32,u16);8]=[
    (987009420,985000,60),(987009850,985000,60),
    (987008700,870000,60),(987008870,887000,60),
    (987008690,869000,52),(987009160,916000,12),
    (987008560,856000,100),(987009490,949000,60),
];
fn balance_erte_arena_think(row:&mut eldenring::param::NPC_THINK_PARAM_ST,goal:i32,range:u16)->bool {
    if row.battle_goal_id()!=goal {return false;}
    let mut changed=false;
    if row.eye_dist()<range {row.set_eye_dist(range);changed=true;}
    if row.battle_start_dist()<range {row.set_battle_start_dist(range);changed=true;}
    if matches!(goal,856000|870000|887000|949000|985000) {
        if row.eye_ang_x()<90 {row.set_eye_ang_x(90);changed=true;}
        if row.eye_ang_y()<120 {row.set_eye_ang_y(120);changed=true;}
    }
    changed
}
fn balance_tarnished_row(row:&mut eldenring::param::NPC_PARAM_ST,tower_tier:i32)->bool {
    // 褪色者 NPC 直接复用原版 NpcParam 行，其中 17 人的 spEffectID3 带有原版区域加成（19356~19370 最高 3.16x 攻、
    // DLC 20007240~20007330 最高 15.34x 血 / 3.84x 攻），若叠加爬塔 9641xxx 会导致最高 81x 血 / 8.56x 攻。
    // 启动时直接在参数表层把 spEffectID3 替换为对应幕的爬塔档位，同时覆盖单人/联机（房主+客机）及全部拓展包。
    let cur=row.sp_effect_id3();
    if cur==tower_tier {return false;}
    if cur<=0 || area_effect(cur) {
        row.set_sp_effect_id3(tower_tier);
        return true;
    }
    false
}
fn balance_nightlord_row(id:u32,row:&mut eldenring::param::NPC_PARAM_ST)->bool {
    let mut changed=false;
    if id==76100010 {
        // 史柴格斯的开场状态会让致命伤停在 1 HP（stateInfo 143）。
        if row.sp_effect_id16()==60500 {row.set_sp_effect_id16(-1);changed=true;}
        if row.sp_effect_id24()==7392 {row.set_sp_effect_id24(-1);changed=true;}
        if row.sp_effect_id25()==7397 {row.set_sp_effect_id25(-1);changed=true;}
    }
    if id==75610000 && row.team_type()==6 {row.set_team_type(33);changed=true;}
    if let Some(&(_,hp,tier,target))=NIGHTLORDS.iter().find(|r|r.0==id) {
        if row.hp()!=hp || row.sp_effect_id3()!=tier {return changed;}
        // 9641160 × 满层成长 × 第四幕。联机和律法仍由原流程叠加。
        let rate=6.875*1.33*erdtree_tower::scaling::ENDLESS_HP_STEP;
        row.set_hp((target as f32/rate).round() as u32);
        row.set_sp_effect_id3(ACT3_BOSS_TIER);
        // 原先走 7120/7140 的六只抵消换档带来的异常抗性上浮，保留免疫值。
        let old_resist=match id {
            75110010|75610000|75802010=>2.21,
            75000084|76000010|76100010=>2.245,
            _=>2.385,
        };
        if old_resist!=2.385 {
            let adjust=|v:u16|if v>=999 {v} else {(v as f32*old_resist/2.385).round() as u16};
            row.set_resist_poison(adjust(row.resist_poison()));
            row.set_resist_desease(adjust(row.resist_desease()));
            row.set_resist_blood(adjust(row.resist_blood()));
            row.set_resist_freeze(adjust(row.resist_freeze()));
            row.set_resist_sleep(adjust(row.resist_sleep()));
            row.set_resist_madness(adjust(row.resist_madness()));
        }
        // 按原包槽位和效果编号匹配，避免误改其他版本。
        match id {
            75110010=>{
                if row.sp_effect_id15()==7361 {row.set_sp_effect_id15(-1);}
                if row.sp_effect_id16()==7331 {row.set_sp_effect_id16(-1);}
            }
            // 独立出场的亚尼姆斯带 47145 时无法正常交战。
            75210000 if row.sp_effect_id21()==47145=>row.set_sp_effect_id21(-1),
            75802010 if row.sp_effect_id20()==7352=>row.set_sp_effect_id20(-1),
            _=>{}
        }
        return true;
    }
    if let Some(&(_,old,new))=OTHER_BOSS_TIERS.iter().find(|r|r.0==id) && row.sp_effect_id3()==old {
        row.set_sp_effect_id3(new);
        changed=true;
    }
    // “腐败女神”玛莲妮亚（21202056）原表误用分身遮罩（仅 bit20=1）且缺少蝴蝶翼/女神态 VFX（18001/18002），对齐原版 21201000。
    if id==21202056 {
        if !row.model_disp_mask0() || row.model_disp_mask10() || !row.model_disp_mask11()
            || row.model_disp_mask12() || !row.model_disp_mask13()
            || row.model_disp_mask20() || !row.model_disp_mask21() {
            row.set_model_disp_mask0(true);
            row.set_model_disp_mask10(false);
            row.set_model_disp_mask11(true);
            row.set_model_disp_mask12(false);
            row.set_model_disp_mask13(true);
            row.set_model_disp_mask20(false);
            row.set_model_disp_mask21(true);
            changed=true;
        }
        if row.sp_effect_id19()<=0 {row.set_sp_effect_id19(18001);changed=true;}
        if row.sp_effect_id20()<=0 {row.set_sp_effect_id20(18002);changed=true;}
    }
    changed
}
fn balance_pool_row(id:u32,row:&mut eldenring::param::NPC_PARAM_ST)->bool {
    match id {
        950000196 if row.sp_effect_id0()==9641100=>row.set_sp_effect_id0(ACT3_BOSS_TIER), // 坠星成兽
        950000061 if row.sp_effect_id3()==9641020=>row.set_sp_effect_id3(9641090), // 黄金树的化身
        950400000 if row.sp_effect_id16()==9641020=>row.set_sp_effect_id16(9641090), // 咒剑士
        950810000 if row.sp_effect_id19()==9641070&&row.hp()==1094=>{ // 血怪之首
            row.set_sp_effect_id19(ACT3_ELITE_TIER);
            row.set_hp(660);
        }
        _=>{
            let Some(&(_,_,new))=POOL_HP.iter().find(|&&(npc,old,_)|npc==id&&old==row.hp()) else{return false};
            row.set_hp(new);
        }
    }
    true
}
fn move_convergence_boss(row:&mut eldenring::param::NPC_PARAM_ST,from:u8,to:u8)->bool {
    let tier=|act|super::tarnished_foes::tier_effect(erdtree_tower::NodeKind::Boss,act);
    let runes=|act:u8|[0,14400,28800,48000][act as usize];
    if from==to || row.sp_effect_id3()!=tier(from) {return false;}
    row.set_sp_effect_id3(tier(to));
    if row.get_soul()==runes(from) {row.set_get_soul(runes(to));}
    true
}
fn balance_harmonia_phase_two(row:&mut eldenring::param::SP_EFFECT_PARAM_ST) {
    if row.state_info()==413 && row.max_hp_rate()==3.75 {
        row.set_max_hp_rate(1.0);
    }
}
// c7620 TAE 20000..20011 / 30000 repeatedly restore shared HP outside the original event.
fn balance_harmonia_heal(row:&mut eldenring::param::SP_EFFECT_PARAM_ST) {
    if row.state_info()==0 && row.effect_endurance()==0.1 && row.change_hp_rate()==-100.0 {
        row.set_change_hp_rate(0.0);
    }
}
/// 怪物参数行的 nameId 有值时，游戏会像对待有名有姓的 NPC 那样在头顶显示红名。训练假人、夜王这批行填的是
/// 我们的血条名编号，拓展包导入的怪则带着原包的名字；底部血条由 boss_bars 单独给编号，不读这一列，清掉即可。
/// 褪色者敌人也一并清掉；营地与事件里的人物用的是别的行，保留名字。
fn overhead_name(id:u32,name:i32)->bool {
    use super::enemies::{ERTE_NAME_FIRST,tower_npc};
    name>0 && ((ERTE_NAME_FIRST..ERTE_NAME_FIRST+10_000).contains(&name)
        || (987_000_000..989_000_000).contains(&id) || tower_npc(id as i32))
}
fn clear_overhead_names(repo:&mut SoloParamRepository) {
    let ids:Vec<u32>=repo.rows::<NpcParam>().filter(|(id,row)|overhead_name(*id,row.name_id())).map(|(id,_)|id).collect();
    for &id in &ids {
        if let Some(row)=repo.get_mut::<NpcParam>(id) {row.set_name_id(-1);}
    }
    super::log(format!("Overhead enemy names cleared on {} rows",ids.len()));
}
pub fn apply_pool_balance() {
    use std::sync::atomic::{AtomicBool,Ordering};
    static DONE:AtomicBool=AtomicBool::new(false);
    if DONE.load(Ordering::Relaxed) {return;}
    let Ok(repo)=(unsafe {SoloParamRepository::instance_mut()}) else{return};
    // 下面缺行时会提前返回、下次再试，清名字只做一次
    static NAMES:std::sync::Once=std::sync::Once::new();
    NAMES.call_once(||clear_overhead_names(repo));
    let mut nightlords=0;
    for id in NIGHTLORDS.iter().map(|r|r.0).chain(OTHER_BOSS_TIERS.iter().map(|r|r.0)) {
        if let Some(row)=repo.get_mut::<NpcParam>(id) {
            nightlords+=usize::from(balance_nightlord_row(id,row));
        }
    }
    let mut changed=0;
    for id in POOL_HP.iter().map(|r|r.0).chain(POOL_TIERS) {
        let Some(row)=repo.get_mut::<NpcParam>(id) else{return};
        changed+=usize::from(balance_pool_row(id,row));
    }
    let mut convergence=0;
    for (id,from,to) in super::enemies::convergence_boss_moves() {
        if let Some(row)=repo.get_mut::<NpcParam>(id) {
            convergence+=usize::from(move_convergence_boss(row,from,to));
        }
    }
    if let Some(row)=repo.get_mut::<SpEffectParam>(60606) {
        balance_harmonia_phase_two(row);
    }
    if let Some(row)=repo.get_mut::<SpEffectParam>(60617) {
        balance_harmonia_heal(row);
    }
    let mut fire_fixed=0;
    for id in FIRE_IMMUNE_ROWS {
        if let Some(row)=repo.get_mut::<NpcParam>(id) {
            fire_fixed+=usize::from(balance_fire_immunity_row(id,row));
        }
    }
    let mut think_fixed=0;
    let has_wolf_effect=repo.get::<SpEffectParam>(WOLF_ENGAGED as u32)
        .is_some_and(|e|e.state_info()==0 && e.effect_endurance()==-1.0);
    for (id,goal,range) in ERTE_ARENA_THINKS {
        if goal==985000 && has_wolf_effect
            && repo.get::<NpcThinkParam>(id).is_some_and(|row| row.battle_goal_id()==goal)
            && let Some(row)=repo.get_mut::<NpcParam>(id) {
            changed+=usize::from(prepare_northern_wolf(id,row));
        }
        if let Some(row)=repo.get_mut::<NpcThinkParam>(id) {
            think_fixed+=usize::from(balance_erte_arena_think(row,goal,range));
        }
    }
    if let Some(row)=repo.get_mut::<NpcThinkParam>(987009431) {
        think_fixed+=usize::from(balance_corvian_think(row));
    }
    for id in NIGHTLORD_THINKS {
        if let Some(row)=repo.get_mut::<NpcThinkParam>(id) {
            think_fixed+=usize::from(balance_nightlord_think_row(row));
        }
    }
    let mut tarnished_fixed=0;
    for foe in super::tarnished_foes::TARNISHED {
        let tier=super::tarnished_foes::tier_effect(foe.kind,foe.act);
        if let Some(row)=repo.get_mut::<NpcParam>(foe.npc as u32) {
            tarnished_fixed+=usize::from(balance_tarnished_row(row,tier));
        }
    }
    // 腐败女神玛莲妮亚联机预置实体（48040609）引用了 NpcThinkParam 21201010（battleGoalID=212010，在塔内不会自主行动），
    // 运行时统一改指向主战斗 AI 212000 并同步扩大索敌距离，兼顾主包与全部拓展包。
    if let Some(row)=repo.get_mut::<NpcThinkParam>(21201010) {
        let mut fixed=false;
        if row.battle_goal_id()!=212000 {row.set_battle_goal_id(212000);fixed=true;}
        if row.eye_dist()<200 {row.set_eye_dist(200);fixed=true;}
        if fixed {think_fixed+=1;}
    }
    DONE.store(true,Ordering::Relaxed);
    super::log(format!("TOWER_POOL balanced {changed} enemy rows, {convergence} convergence bosses, {nightlords} boss rows, {tarnished_fixed} tarnished rows, {think_fixed} enemy thinks, {fire_fixed} fire-immune rows"));
}
/// 无尽模式第 4 幕起将抽到的 1/2 幕敌人基准档位提升到第 3 幕同定位档位，确保所有池子敌人都有后期强度
fn promoted_act3_tier(current_tier:i32,npc_id:i32)->Option<i32> {
    match current_tier {
        9641020=>Some(if super::enemies::act1_elite_npc(npc_id){ACT3_ELITE_TIER}else{ACT3_WEAK_TIER}),
        9641030=>Some(ACT3_BOSS_TIER),
        9641070=>Some(ACT3_WEAK_TIER),
        9641090=>Some(ACT3_ELITE_TIER),
        9641100=>Some(ACT3_BOSS_TIER),
        _=>None,
    }
}
fn write_extra_enemy_effect(hp:f32,cut:f32,atk:f32,vfx:i32)->bool {
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return false;};
    let Some(row)=params.get_mut::<SpEffectParam>(ENDLESS_EFFECT as u32) else{return false;};
    row.set_vfx_id(vfx);
    row.set_max_hp_rate(hp);
    row.set_slash_damage_cut_rate(cut);
    row.set_blow_damage_cut_rate(cut);
    row.set_thrust_damage_cut_rate(cut);
    row.set_neutral_damage_cut_rate(cut);
    row.set_magic_damage_cut_rate(cut);
    row.set_fire_damage_cut_rate(cut);
    row.set_thunder_damage_cut_rate(cut);
    row.set_dark_damage_cut_rate(cut);
    row.set_physics_attack_power_rate(atk);
    row.set_magic_attack_power_rate(atk);
    row.set_fire_attack_power_rate(atk);
    row.set_thunder_attack_power_rate(atk);
    row.set_dark_attack_power_rate(atk);
    true
}
fn sync_endless_effect(act:u8)->bool {
    let Some((hp,cut,atk))=erdtree_tower::scaling::endless_effect_params(act) else{return false;};
    write_extra_enemy_effect(hp,cut,atk,-1)
}
/// 1~3 幕「黑夜侵蚀」强化精英：复用 ENDLESS_EFFECT 行（1~3 幕无尽未启用），统一提升生命 +35%、减伤 8%、攻击 +20%，房主与客机同步生效
fn sync_corrupted_elite_effect()->bool {
    write_extra_enemy_effect(1.35,0.92,1.20,9640021)
}
/// Seamless Co-op 2.0.x 运行时写入 SoloParamRepository 的多人缩放 SpEffect 段（复制自原版 7800，spCategory=140, stateInfo=282）：
/// - 2147200000+ / 2147201000+：普通敌人（mpc 100/200/10000100/10000200）
/// - 2147202000+：地牢 Boss（mpc 300/10000300/203000..=498000，读取 boss_health/damage/posture_scaling）
/// - 2147203000+：野外 Boss（mpc 400/10000400，读取 boss_health/damage/posture_scaling）
const SEAMLESS_SCALE_FIRST:i32=2_147_200_000;
const SEAMLESS_SCALE_END:i32=2_147_204_000;
const SEAMLESS_BOSS_DUNGEON:i32=2_147_202_000;
const SEAMLESS_BOSS_FIELD:i32=2_147_203_000;
const MULTIPLAY_STATE_INFO:u16=282;
fn area_effect(id:i32)->bool {(7000..=7280).contains(&id)||(19350..=19380).contains(&id)||(20007000..=20007350).contains(&id)||(TIER_FIRST..TIER_FIRST+300).contains(&id)}
fn has_coop_scaling(ids:impl IntoIterator<Item=i32>)->bool {
    ids.into_iter().any(|id|(SEAMLESS_SCALE_FIRST..SEAMLESS_SCALE_END).contains(&id)||(7800..=7882).contains(&id))
}
/// 根据 NpcParam.multiPlayCorrectionParamId 与额外联机人数（1..=7）返回对应的无缝 Boss 缩放 SpEffect 编号。
/// 仅覆盖 Boss 档位（300/400/10000300/10000400 及原版命名 Boss 行）；普通怪（100/200）由引擎原生触发。
fn seamless_boss_effect(mpc_id:i32,extra_players:u8)->Option<i32> {
    if extra_players==0 {return None;}
    let offset=i32::from(extra_players-1);
    match mpc_id {
        400|10_000_400=>Some(SEAMLESS_BOSS_FIELD+offset),
        300|10_000_300|203_000..=498_000=>Some(SEAMLESS_BOSS_DUNGEON+offset),
        _=>None,
    }
}
fn coop_extra_players(party_players:usize)->u8 {
    if party_players<2||!super::seamless::active() {return 0;}
    let live=unsafe {CSSessionManager::instance()}.ok()
        .filter(|s|matches!(s.lobby_state,LobbyState::Host|LobbyState::Client))
        .map(|s|s.players.len())
        .filter(|&n|n>=2);
    live.unwrap_or(party_players).saturating_sub(1).min(7) as u8
}
fn merchant_effects(run:&erdtree_tower::Run,node:usize)->Result<Vec<i32>,String> {
    if !run.nodes.get(node).is_some_and(|n|n.kind==erdtree_tower::NodeKind::Shop){return Err("铃珠猎人不在商店节点".into());}
    let eff_act=run.act.clamp(1,3);
    let tier=include_str!("../../scene-assets/tower-scaling.txt").lines().filter(|s|!s.starts_with('#'))
        .filter_map(|s|{let p=s.split('|').map(str::parse::<i32>).collect::<Result<Vec<_>,_>>().ok()?;(p.len()==4&&p[0]==i32::from(eff_act)).then(||p[3])})
        .next().ok_or("当前幕缺少 Boss 强度档位")?;
    let mut effects=vec![TIER_FIRST+tier*10];
    let step=erdtree_tower::scaling::growth_step(run,node);
    if step>0 {effects.push(GROWTH_FIRST+i32::from(step));}
    if erdtree_tower::scaling::endless_rates(run.act).is_some() {effects.push(ENDLESS_EFFECT);}
    Ok(effects)
}
pub fn merchant(chr:&mut eldenring::cs::ChrIns,run:&erdtree_tower::Run,node:usize)->Result<(),String> {
    let effects=merchant_effects(run,node)?;
    if erdtree_tower::scaling::endless_rates(run.act).is_some() {sync_endless_effect(run.act);}
    let params=unsafe{SoloParamRepository::instance()}.map_err(|_|"强度参数尚未加载")?;
    if effects.iter().any(|id|params.get::<SpEffectParam>(*id as u32).is_none()){return Err("铃珠猎人强度参数缺失，请更新资源".into());}
    let old:Vec<_>=chr.special_effect.entries().map(|e|e.param_id).filter(|id|area_effect(*id)||(GROWTH_FIRST+1..=GROWTH_FIRST+11).contains(id)||*id==ENDLESS_EFFECT).collect();
    for id in &old {if !effects.contains(id){chr.remove_speffect(*id);}}
    for id in &effects {if !old.contains(id){chr.apply_speffect(*id,false);}}
    super::log(format!("MERCHANT_SCALING act={} node={node} effects={effects:?}",run.act));
    Ok(())
}
fn ready(step:u8)->bool {unsafe {SoloParamRepository::instance()}.is_ok_and(|p|p.get::<SpEffectParam>((GROWTH_FIRST+i32::from(step)) as u32).is_some())}

#[derive(Default)]
struct BossSamples {
    room: Option<(u64,u8,usize)>,
    last: Vec<(FieldInsHandle,i32,usize,std::time::Instant,bool)>,
}

pub fn trace_boss_hp(world:&WorldChrMan, run:&erdtree_tower::Run, node:usize, role:&str, handles:&[FieldInsHandle]) {
    use eldenring::cs::{CSSessionManager,NpcParam};
    if !run.nodes.get(node).is_some_and(|n| n.kind==erdtree_tower::NodeKind::Boss) {return;}
    thread_local! {static SAMPLES:std::cell::RefCell<BossSamples>=Default::default();}
    SAMPLES.with_borrow_mut(|state| {
        let key=(run.seed,run.act,node);
        if state.room!=Some(key) {state.room=Some(key);state.last.clear();}
        let players=unsafe {CSSessionManager::instance()}.map_or(0,|s|s.players.len());
        for handle in handles {
            let Some(chr)=world.chr_ins_by_handle(handle) else{continue};
            let vitals=&chr.modules.data;
            if vitals.max_hp<=0 {continue;}
            if let Some((_,max,count,start,settled))=state.last.iter_mut().find(|s|s.0==*handle) {
                let due=!*settled && start.elapsed().as_secs()>=2;
                if *max==vitals.max_hp && *count==players && !due {continue;}
                *settled|=due;*max=vitals.max_hp;*count=players;
            } else {state.last.push((*handle,vitals.max_hp,players,std::time::Instant::now(),false));}
            let params=unsafe {SoloParamRepository::instance()}.ok();
            let base_hp=params.and_then(|p|p.get::<NpcParam>(chr.npc_param_id as u32)).map(|p|p.hp());
            let effects:Vec<_>=chr.special_effect.entries().filter_map(|e|{
                let rate=params?.get::<SpEffectParam>(e.param_id as u32)?.max_hp_rate();
                (rate!=1.0).then_some((e.param_id,rate))
            }).collect();
            let rules=super::party_compat::profile().and_then(|r|r.as_ref().ok()).map(|p|(p.rules[4],p.rules[7]));
            super::log(format!("BOSS_HP role={role} session_players={players} act={} node={node} growth={} npc={} entity={} base_hp={base_hp:?} hp={}/{} enemy_boss_settings={rules:?} hp_effects={effects:?}",run.act,erdtree_tower::scaling::growth_step(run,node),chr.npc_param_id,chr.event_entity_id,vitals.hp,vitals.max_hp));
        }
    });
}
/// 新旅程按本幕进度给每个刷出的敌人施加一次递增效果（生命与攻击），
/// 并在无缝联机下兜底核验 Boss 多人缩放（与 MultiPlayCorrectionParam.bOverrideSpEffect=1 双保险）：
/// 联机时房主与成员都在本机给同步过来的敌人挂上同一个效果：这个效果不随网络同步，只有房主挂时，
/// 成员那边同一只敌人的最大生命更低，成员一刀把本机副本打到 0、房主那边还活着，副本卡在原地不倒、成员也拿不到卢恩。
/// 已经挂着的不重复挂
#[derive(Default)]
pub struct Growth {key:Option<(u64,u8,usize)>,applied:Vec<FieldInsHandle>,coop_checked:Vec<FieldInsHandle>,missing:bool,missing_coop:bool}
impl Growth {
    #[cfg(test)]
    pub(crate) fn seed_test_encounter(&mut self,key:(u64,u8,usize),handle:FieldInsHandle) {
        assert!(self.key.is_none()&&self.applied.is_empty()&&self.coop_checked.is_empty());
        self.key=Some(key);self.applied.push(handle);self.coop_checked.push(handle);
    }
    pub fn tick(&mut self,world:&mut WorldChrMan,key:(u64,u8,usize),step:u8,handles:&[FieldInsHandle],party_players:usize,corrupted_elite:bool) {
        if self.key!=Some(key){*self=Self{key:Some(key),..Default::default()};}
        self.tick_coop_boss(world,handles,party_players);
        let endless=erdtree_tower::scaling::endless_rates(key.1).is_some();
        let corrupted=corrupted_elite&&!endless;
        if step==0&&!endless&&!corrupted{return;}
        if step>0&&!ready(step){if !self.missing{super::log(format!("TOWER_GROWTH missing effect {}",GROWTH_FIRST+i32::from(step)));self.missing=true;}return;}
        let extra_ready=if endless {sync_endless_effect(key.1)} else if corrupted {sync_corrupted_elite_effect()} else {false};
        for handle in handles {
            if self.applied.contains(handle){continue;}
            let Some(chr)=world.chr_ins_by_handle_mut(handle) else{continue};
            if chr.modules.data.hp<=0||chr.chr_flags1c5.death_flag(){continue;}
            let full_before=chr.modules.data.hp==chr.modules.data.max_hp;
            if endless {
                let npc_id=chr.npc_param_id;
                let lower:Vec<_>=chr.special_effect.entries().map(|e|e.param_id).filter_map(|id|promoted_act3_tier(id,npc_id).map(|next|(id,next))).collect();
                for (old_id,next_id) in lower {
                    chr.remove_speffect(old_id);
                    if !chr.special_effect.entries().any(|e|e.param_id==next_id) {chr.apply_speffect(next_id,false);}
                }
            }
            if extra_ready&&!chr.special_effect.entries().any(|e|e.param_id==ENDLESS_EFFECT) {
                chr.apply_speffect(ENDLESS_EFFECT,false);
            }
            if step>0 {
                let id=GROWTH_FIRST+i32::from(step);
                if !chr.special_effect.entries().any(|e|e.param_id==id) {chr.apply_speffect(id,false);}
            }
            if full_before&&chr.modules.data.max_hp>chr.modules.data.hp {
                chr.modules.data.hp=chr.modules.data.max_hp;
            }
            self.applied.push(*handle);
        }
    }
    /// 无缝联机 Boss 多人缩放兜底：若参数表层的 bOverrideSpEffect=1 已让 ersc.dll 生效，则直接跳过；
    /// 否则在房主与客机两侧补挂 ersc.dll 注册的对应人数 Boss 缩放效果（spCategory=140 互斥，绝不双倍叠加）。
    fn tick_coop_boss(&mut self,world:&mut WorldChrMan,handles:&[FieldInsHandle],party_players:usize) {
        let extra=coop_extra_players(party_players);
        if extra==0 {return;}
        let Ok(params)=(unsafe {SoloParamRepository::instance()}) else{return;};
        for handle in handles {
            if self.coop_checked.contains(handle){continue;}
            let Some(chr)=world.chr_ins_by_handle_mut(handle) else{continue};
            if chr.modules.data.hp<=0||chr.chr_flags1c5.death_flag(){continue;}
            let npc_id=chr.npc_param_id;
            let Some(mpc)=params.get::<NpcParam>(npc_id as u32).map(|r|r.multi_play_correction_param_id()) else{self.coop_checked.push(*handle);continue;};
            let Some(effect_id)=seamless_boss_effect(mpc,extra) else{self.coop_checked.push(*handle);continue;};
            if has_coop_scaling(chr.special_effect.entries().map(|e|e.param_id)) {
                super::log(format!("COOP_BOSS_SCALING native ok entity={} npc={npc_id} mpc={mpc} players={} max_hp={}",chr.event_entity_id,usize::from(extra)+1,chr.modules.data.max_hp));
                self.coop_checked.push(*handle);
                continue;
            }
            if !params.get::<SpEffectParam>(effect_id as u32).is_some_and(|e|e.state_info()==MULTIPLAY_STATE_INFO) {
                if !self.missing_coop {
                    super::log(format!("COOP_BOSS_SCALING seamless effect {effect_id} unavailable (players={})",usize::from(extra)+1));
                    self.missing_coop=true;
                }
                self.coop_checked.push(*handle);
                continue;
            }
            let before_max=chr.modules.data.max_hp;
            chr.apply_speffect(effect_id,false);
            let after_max=chr.modules.data.max_hp;
            super::log(format!("COOP_BOSS_SCALING fallback applied entity={} npc={npc_id} mpc={mpc} effect={effect_id} players={} max_hp={before_max}->{after_max}",chr.event_entity_id,usize::from(extra)+1));
            self.coop_checked.push(*handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enemies_lose_overhead_names_but_friendly_people_keep_theirs() {
        assert!(overhead_name(81320000,9678132)); // 训练假人
        for e in super::super::enemies::ERTE.iter() {assert!(overhead_name(e.npc as u32,9670000+e.model));}
        assert!(overhead_name(987007700,904510000)); // 拓展包怪物带着原包的名字
        assert!(overhead_name(950000282,120000)); // 怪池里的满月女王
        assert!(!overhead_name(987007700,-1)&&!overhead_name(81320000,0));
        for foe in super::super::tarnished_foes::TARNISHED {assert!(overhead_name(foe.npc as u32,130400),"{}",foe.npc);}
        // 奈丹、帕奇，营地的三个服务 NPC
        for id in [95016009,523090010,523200079,34510179,523180079] {assert!(!overhead_name(id,130900),"{id}");}
        for host in super::super::event_hosts::HOSTS.iter() {assert!(!overhead_name(host.npc as u32,host.name_id),"{}",host.npc);}
    }
    #[test]
    fn convergence_moves_keep_base_hp_and_special_effects() {
        for (from,to,old,new,reward,next) in [(1,2,9641030,9641100,14400,28800),(2,1,9641100,9641030,28800,14400),
                                               (2,3,9641100,9641160,28800,48000),(3,2,9641160,9641100,48000,28800)] {
            let mut row:eldenring::param::NPC_PARAM_ST=unsafe {std::mem::zeroed()};
            row.set_hp(1209);
            row.set_sp_effect_id28(4410);
            row.set_get_soul(reward);
            assert!(!move_convergence_boss(&mut row,from,to));
            row.set_sp_effect_id3(old);
            assert!(move_convergence_boss(&mut row,from,to));
            assert!(!move_convergence_boss(&mut row,from,to));
            assert_eq!((row.sp_effect_id3(),row.get_soul(),row.hp(),row.sp_effect_id28()),(new,next,1209,4410));
            row.set_get_soul(123);
            assert!(move_convergence_boss(&mut row,to,from));
            assert_eq!(row.get_soul(),123);
        }
    }
    #[test]
    fn northern_wolves_engage_without_a_first_hit_and_preserve_unrelated_rows() {
        for (id,variation) in [(987009420,94200),(987009850,98500)] {
            let mut row:eldenring::param::NPC_PARAM_ST=unsafe {std::mem::zeroed()};
            row.set_sp_effect_id16(-1);
            row.set_behavior_variation_id(variation);
            assert!(!prepare_northern_wolf(id,&mut row));
            row.set_team_type(6);
            assert!(!prepare_northern_wolf(id+1,&mut row));
            row.set_sp_effect_id16(5030);
            assert!(!prepare_northern_wolf(id,&mut row));
            assert_eq!(row.sp_effect_id16(),5030);
            row.set_sp_effect_id16(-1);
            assert!(prepare_northern_wolf(id,&mut row));
            assert_eq!(row.sp_effect_id16(),1013020);
            assert!(!prepare_northern_wolf(id,&mut row));
        }
    }
    #[test]
    fn erte_arena_detection_preserves_other_goals_and_longer_ranges() {
        for (id,goal,range) in ERTE_ARENA_THINKS {
            let mut row:eldenring::param::NPC_THINK_PARAM_ST=unsafe {std::mem::zeroed()};
            assert!(!balance_erte_arena_think(&mut row,goal,range));
            assert_eq!(row.eye_dist(),0);
            row.set_battle_goal_id(goal);
            if id==987008560 {row.set_battle_start_dist(999);}
            assert!(balance_erte_arena_think(&mut row,goal,range));
            assert_eq!(row.eye_dist(),range);
            assert_eq!(row.battle_start_dist(),if id==987008560 {999}else{range});
            assert_eq!((row.eye_ang_x(),row.eye_ang_y()),if matches!(goal,856000|870000|887000|949000|985000) {(90,120)}else{(0,0)});
            assert!(!balance_erte_arena_think(&mut row,goal,range));
        }
    }
    #[test]
    fn corvian_villager_keeps_its_battle_goal_and_sees_across_arena() {
        let mut row:eldenring::param::NPC_THINK_PARAM_ST=unsafe {std::mem::zeroed()};
        row.set_battle_goal_id(943010);
        row.set_logic_id(943010);
        row.set_eye_dist(15);
        row.set_eye_ang_y(30);
        assert!(balance_corvian_think(&mut row));
        assert_eq!(row.logic_id(),10000);
        assert_eq!(row.battle_start_dist(),100);
        assert_eq!((row.battle_goal_id(),row.eye_dist(),row.eye_ang_y()),(943010,100,120));
        assert!(!balance_corvian_think(&mut row));
    }
    #[test]
    fn nightlord_harmonia_disables_only_the_event_full_heal() {
        let mut row:eldenring::param::SP_EFFECT_PARAM_ST=unsafe {std::mem::zeroed()};
        row.set_change_hp_rate(-100.0);
        balance_harmonia_heal(&mut row);
        assert_eq!(row.change_hp_rate(),-100.0);
        row.set_effect_endurance(0.1);
        balance_harmonia_heal(&mut row);
        assert_eq!(row.change_hp_rate(),0.0);
        row.set_change_hp_rate(-5.0);
        balance_harmonia_heal(&mut row);
        assert_eq!(row.change_hp_rate(),-5.0);
    }
    #[test]
    fn nightlord_harmonia_keeps_phase_without_hp_multiplier() {
        let mut row:eldenring::param::SP_EFFECT_PARAM_ST=unsafe {std::mem::zeroed()};
        row.set_max_hp_rate(3.75);
        balance_harmonia_phase_two(&mut row);
        assert_eq!(row.max_hp_rate(),3.75);
        row.set_state_info(413);
        balance_harmonia_phase_two(&mut row);
        assert_eq!(row.max_hp_rate(),1.0);
        assert_eq!(row.state_info(),413);
        row.set_max_hp_rate(1.25);
        balance_harmonia_phase_two(&mut row);
        assert_eq!(row.max_hp_rate(),1.25);
    }
    #[test]
    fn nightlord_targets_cover_solo_and_party_rosters_once() {
        for party in [false,true] {
            let groups=crate::enemies::nightlord_candidates(party);
            assert_eq!(groups.len(),9);
            let mut seen=std::collections::HashSet::new();
            for group in groups {
                let mut total=0;
                for enemy in &group {
                    let id=enemy.npc as u32;
                    assert!(seen.insert(id));
                    let &(_,hp,tier,target)=NIGHTLORDS.iter().find(|r|r.0==id).unwrap();
                    let mut row:eldenring::param::NPC_PARAM_ST=unsafe {std::mem::zeroed()};
                    row.set_hp(hp);
                    row.set_sp_effect_id3(tier);
                    row.set_team_type(if id==75610000 {6} else {33});
                    assert!(balance_nightlord_row(id,&mut row));
                    assert_eq!(row.team_type(),33);
                    assert_eq!(row.sp_effect_id3(),ACT3_BOSS_TIER);
                    assert!(!balance_nightlord_row(id,&mut row));
                    let actual=(row.hp() as f32*6.875*1.33*erdtree_tower::scaling::endless_rates(4).unwrap().0).round() as u32;
                    assert!(actual.abs_diff(target)<=6);
                    total+=actual;
                }
                if group.len()==3 {assert!(total.abs_diff(65000)<=16);}
            }
            assert_eq!(seen.len(),NIGHTLORDS.len());
        }
    }
    #[test]
    fn animus_only_removes_known_passive() {
        for (effect,expected) in [(47145,-1),(47146,47146)] {
            let mut row:eldenring::param::NPC_PARAM_ST=unsafe {std::mem::zeroed()};
            row.set_hp(27500);
            row.set_sp_effect_id3(7120);
            row.set_sp_effect_id21(effect);
            row.set_sp_effect_id22(47176);
            row.set_sp_effect_id27(47119);
            assert!(balance_nightlord_row(75210000,&mut row));
            assert_eq!((row.sp_effect_id21(),row.sp_effect_id22(),row.sp_effect_id27()),(expected,47176,47119));
        }
    }
    #[test]
    fn nightlord_overrides_only_known_rows_and_modifiers() {
        let mut row:eldenring::param::NPC_PARAM_ST=unsafe {std::mem::zeroed()};
        row.set_sp_effect_id3(20007020);
        row.set_sp_effect_id15(7361);
        row.set_sp_effect_id16(7331);
        row.set_sp_effect_id20(42130);
        row.set_resist_blood(250);
        row.set_resist_sleep(999);
        assert!(!balance_nightlord_row(75110010,&mut row));
        assert_eq!(row.sp_effect_id15(),7361);
        row.set_hp(25000);
        assert!(balance_nightlord_row(75110010,&mut row));
        assert_eq!((row.sp_effect_id15(),row.sp_effect_id16(),row.sp_effect_id20()),(-1,-1,42130));
        assert!((row.resist_blood() as f32*2.385-250.0*2.21).abs()<1.2);
        assert_eq!(row.resist_sleep(),999);
        row.set_hp(22500);
        assert!(!balance_nightlord_row(75802010,&mut row));
        row.set_sp_effect_id3(20007100);
        row.set_sp_effect_id20(7352);
        assert!(balance_nightlord_row(75802010,&mut row));
        assert_eq!(row.sp_effect_id20(),-1);
        row.set_hp(15000);
        row.set_sp_effect_id3(7140);
        row.set_sp_effect_id16(60500);
        row.set_sp_effect_id18(60525);
        row.set_sp_effect_id19(60575);
        row.set_sp_effect_id20(60548);
        row.set_sp_effect_id24(7392);
        row.set_sp_effect_id25(7397);
        assert!(balance_nightlord_row(76100010,&mut row));
        assert_eq!((row.sp_effect_id24(),row.sp_effect_id25()),(-1,-1));
        assert_eq!((row.sp_effect_id16(),row.sp_effect_id18(),row.sp_effect_id19(),row.sp_effect_id20()),(-1,60525,60575,60548));
        row.set_sp_effect_id3(7140);
        row.set_hp(18000);
        row.set_sp_effect_id16(60500);
        row.set_sp_effect_id24(7392);
        row.set_sp_effect_id25(7398);
        assert!(balance_nightlord_row(76100010,&mut row));
        assert_eq!((row.hp(),row.sp_effect_id3(),row.sp_effect_id16(),row.sp_effect_id24(),row.sp_effect_id25()),(18000,7140,-1,-1,7398));
        assert!(!balance_nightlord_row(76100010,&mut row));
        row.set_hp(15000);
        row.set_sp_effect_id16(60501);
        assert!(balance_nightlord_row(76100010,&mut row));
        assert_eq!(row.sp_effect_id16(),60501);
    }
    #[test]
    fn pool_balance_changes_only_expected_rows_once() {
        let mut row:eldenring::param::NPC_PARAM_ST=unsafe {std::mem::zeroed()};
        row.set_hp(5236);
        assert!(balance_pool_row(957900095,&mut row));
        assert_eq!(row.hp(),1833);
        assert!(!balance_pool_row(957900095,&mut row));
        assert!(!balance_pool_row(957901095,&mut row));
        row.set_sp_effect_id0(9641100);
        assert!(balance_pool_row(950000196,&mut row));
        assert_eq!(row.sp_effect_id0(),ACT3_BOSS_TIER);
        assert!(!balance_pool_row(950000196,&mut row));
        assert!(!balance_pool_row(950000198,&mut row));
        for id in FIRE_IMMUNE_ROWS {
            row.set_fire_damage_cut_rate(0.0);
            assert!(balance_fire_immunity_row(id,&mut row));
            assert!((row.fire_damage_cut_rate()-FIRE_IMMUNE_CUT_RATE).abs()<1e-6);
            assert!(!balance_fire_immunity_row(id,&mut row));
        }
        row.set_fire_damage_cut_rate(0.0);
        assert!(!balance_fire_immunity_row(939500000,&mut row));
        // 褪色者 NPC 原版区域加成（19356~19370 / 20007240~20007330）或空槽会被直接替换为爬塔档位，且不会重复修改
        for old in [-1, 0, 19356, 19370, 20007270, 20007330] {
            row.set_sp_effect_id3(old);
            assert!(balance_tarnished_row(&mut row, 9641090), "old={old}");
            assert_eq!(row.sp_effect_id3(), 9641090);
            assert!(!balance_tarnished_row(&mut row, 9641090));
        }
        // “腐败女神”玛莲妮亚二阶段模型遮罩与蝴蝶翼/女神态 VFX 修正（且可幂等重复调用）
        let mut p2=unsafe {std::mem::zeroed::<eldenring::param::NPC_PARAM_ST>()};
        p2.set_sp_effect_id3(7200);
        p2.set_model_disp_mask10(true);
        p2.set_model_disp_mask12(true);
        p2.set_model_disp_mask20(true);
        assert!(balance_nightlord_row(21202056,&mut p2));
        assert!(p2.model_disp_mask0());
        assert!(!p2.model_disp_mask10());
        assert!(p2.model_disp_mask11());
        assert!(!p2.model_disp_mask12());
        assert!(p2.model_disp_mask13());
        assert!(!p2.model_disp_mask20());
        assert!(p2.model_disp_mask21());
        assert_eq!(p2.sp_effect_id3(),ACT3_BOSS_TIER);
        assert_eq!(p2.sp_effect_id19(),18001);
        assert_eq!(p2.sp_effect_id20(),18002);
        assert!(!balance_nightlord_row(21202056,&mut p2));
    }
    #[test]
    fn merchant_uses_current_act_boss_tier_and_shop_layer() {
        for (act,tier) in [(1,3),(2,10),(3,16)] {
            let mut run=erdtree_tower::Run::new(42,erdtree_tower::Class::Samurai);run.act=act;
            let shops:Vec<_>=run.nodes.iter().enumerate().filter(|(_,n)|n.kind==erdtree_tower::NodeKind::Shop).map(|(id,_)|id).collect();
            assert!(!shops.is_empty());
            for id in shops {
                let effects=merchant_effects(&run,id).unwrap();
                assert_eq!(effects[0],TIER_FIRST+tier*10);
                let step=erdtree_tower::scaling::growth_step(&run,id);
                assert_eq!(effects.get(1).copied(),(step>0).then_some(GROWTH_FIRST+i32::from(step)));
                let mut old=run.clone();old.scaling_rules=0;
                assert_eq!(merchant_effects(&old,id).unwrap(),vec![TIER_FIRST+tier*10]);
            }
            assert!(merchant_effects(&run,usize::MAX).is_err());
        }
        assert!(area_effect(9641030)&&area_effect(9641160));
        assert!(!area_effect(9670070)&&!area_effect(GROWTH_FIRST+1));
    }
    #[test]
    fn seamless_boss_fallback_targets_only_boss_correction_ids_and_detects_existing_scaling() {
        assert_eq!(seamless_boss_effect(300,0),None);
        assert_eq!(seamless_boss_effect(100,1),None);
        assert_eq!(seamless_boss_effect(200,2),None);
        assert_eq!(seamless_boss_effect(10_000_100,3),None);
        assert_eq!(seamless_boss_effect(10_000_200,3),None);
        assert_eq!(seamless_boss_effect(-1,2),None);
        assert_eq!(seamless_boss_effect(300,1),Some(2_147_202_000));
        assert_eq!(seamless_boss_effect(300,2),Some(2_147_202_001));
        assert_eq!(seamless_boss_effect(10_000_300,3),Some(2_147_202_002));
        assert_eq!(seamless_boss_effect(473_000,1),Some(2_147_202_000));
        assert_eq!(seamless_boss_effect(400,1),Some(2_147_203_000));
        assert_eq!(seamless_boss_effect(10_000_400,4),Some(2_147_203_003));
        assert!(!has_coop_scaling([9641030,9640011,9660003,4410]));
        assert!(has_coop_scaling([9641030,2_147_200_000]));
        assert!(has_coop_scaling([2_147_202_001]));
        assert!(has_coop_scaling([2_147_203_000]));
        assert!(has_coop_scaling([7820]));
        assert!(has_coop_scaling([7871]));
    }
    #[test]
    fn endless_scaling_promotes_act1_act2_tiers_and_appends_endless_effect() {
        assert_eq!(promoted_act3_tier(9641020,0),Some(9641120));
        assert_eq!(promoted_act3_tier(9641020,950000001),Some(9641140));
        assert_eq!(promoted_act3_tier(9641030,0),Some(9641160));
        assert_eq!(promoted_act3_tier(9641070,0),Some(9641120));
        assert_eq!(promoted_act3_tier(9641090,0),Some(9641140));
        assert_eq!(promoted_act3_tier(9641100,0),Some(9641160));
        assert_eq!(promoted_act3_tier(9641120,0),None);
        assert_eq!(promoted_act3_tier(9641160,0),None);
        let mut run=erdtree_tower::Run::new(42,erdtree_tower::Class::Samurai);
        run.endless=true;
        run.act=5;
        let shop=run.nodes.iter().position(|n|n.kind==erdtree_tower::NodeKind::Shop).unwrap();
        let effects=merchant_effects(&run,shop).unwrap();
        assert_eq!(effects[0],TIER_FIRST+160);
        assert!(effects.contains(&ENDLESS_EFFECT));
    }
}
