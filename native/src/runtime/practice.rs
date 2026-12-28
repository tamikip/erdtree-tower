// 训练场的场内流程：开战 / 再战、阵亡后回到场地、打完留在场内、离开。
// 状态与界面在 crate::training / training_ui；这里只管传送、刷怪、清场，复用普通战斗的那一套。
// 传送到场地后仍要与中央符文交互才开战，方便先看好位置；打完不发奖励、不推进路线、不写存档。
use super::*;
use crate::training::{self,Control,Stage,Supply};

pub(super) fn active(state:&Runtime)->bool {state.view.run.as_ref().is_some_and(|r|r.training)}

/// 每帧最早处理：结束快捷键与组队会关掉训练场，跳过键改为停下这一场并打开面板；这些键不再走旅程的流程。返回 true 表示这一帧到此为止
pub(super) fn shortcuts(state:&mut Runtime,world:&mut WorldChrMan,game:&GameMan)->bool {
    use std::sync::atomic::Ordering::Relaxed;
    if !training::active() {return false;}
    RECOVER.store(false,Relaxed);
    if crate::suspension::REQUEST.swap(false,Relaxed) {training::open();}
    if !active(state) {
        // 还在大赐福：hub 自己处理离开
        SKIP.store(false,Relaxed);
        if QUICK_END.swap(false,Relaxed)&&let Some(s)=training::lock().as_mut() {s.control(Control::Leave);}
        return false;
    }
    if QUICK_END.load(Relaxed)||state.party.is_some()||!solo_session() {
        if game.warp_requested||world.main_player.is_none() {return true;}
        QUICK_END.store(false,Relaxed);
        leave(state,world,"训练结束，正在返回大赐福。");return true;
    }
    if SKIP.swap(false,Relaxed) {
        if fighting(state) {stop(state,world);training::cancel();report(state,"已停下这一场。");}
        training::open();
    }
    false
}
fn fighting(state:&Runtime)->bool {state.pending.as_ref().is_some_and(|p|!p.completed)||state.travel.as_ref().is_some_and(|(t,..)|t.activated)}
/// 站在场地里、符文还没按：可以随时换对手与强度
pub(super) fn waiting(state:&Runtime)->bool {state.travel.as_ref().is_some_and(|(t,..)|t.summon_stone_ready()&&!t.activated)}

/// 面板里领取武器、护符、法术、骨灰、道具、卢恩与强化石（大赐福与场地里都能用）
pub(in crate) fn supplies(data:&mut eldenring::cs::PlayerGameData) {
    for supply in training::take_supplies() {
        let result=match supply {
            Supply::Weapon(id,level)=>give_weapon(data,id,level),
            Supply::Item(id)=>give_item(data,id),
            Supply::Spirit(id,level)=>give_spirit(data,id,level),
            Supply::Runes=>{data.rune_count=data.rune_count.saturating_add(training::RUNES).min(999_999_999);Ok(format!("卢恩 +{}，在场地里找梅琳娜升级",training::RUNES))},
            Supply::Stone=>crate::smith::prepare(data).map(|_|"已领取强化石 ×1".to_owned()),
        };
        match result {
            Ok(message)=>{crate::log(format!("PRACTICE {message}"));training::say(message,false);},
            Err(error)=>{crate::log(format!("PRACTICE supply {supply:?}: {error}"));training::say(error,true);},
        }
    }
}
fn give_item(data:&mut eldenring::cs::PlayerGameData,id:u32)->Result<String,String> {
    if !erdtree_tower::dlc::item_allowed(id) {return Err("该物品需要启用 DLC 资源".into());}
    let item=erdtree_tower::rewards::lookup(id).ok_or("未知物品")?;
    crate::items::give_reward(data,id)?;
    Ok(format!("已获得 {}",item.name))
}
fn give_spirit(data:&mut eldenring::cs::PlayerGameData,base_id:u32,level:u8)->Result<String,String> {
    if !erdtree_tower::dlc::item_allowed(base_id) {return Err("该骨灰需要启用 DLC 资源".into());}
    let item=erdtree_tower::rewards::lookup(base_id).ok_or("未知骨灰")?;
    let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"骨灰参数未就绪")?;
    let candidate=base_id+u32::from(level);
    let target=if params.get::<eldenring::cs::EquipParamGoods>(candidate&0x0fff_ffff).is_some() {candidate}else{base_id};
    let goods_id=target&0x0fff_ffff;
    if params.get::<eldenring::cs::EquipParamGoods>(goods_id).is_none() {
        return Err("缺少该骨灰参数，请更新配套资源".into());
    }
    crate::items::give_stack(data,goods_id)?;
    let lv=erdtree_tower::rewards::spirit_level(target).unwrap_or(0);
    Ok(if lv>0 {format!("已获得 {} +{lv}",item.name)}else{format!("已获得 {}",item.name)})
}
fn give_weapon(data:&mut eldenring::cs::PlayerGameData,id:u32,level:u8)->Result<String,String> {
    use erdtree_tower::contracts::{reinforcement_level,reinforcement_peak};
    if !training::weapon_allowed(id) {return Err("这把武器现在不能领取".into());}
    let name=erdtree_tower::rewards::lookup(id).ok_or("未知武器")?.name;
    let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"武器参数未就绪")?;
    let row=params.get::<eldenring::cs::EquipParamWeapon>(id).ok_or("未找到武器参数")?;
    let max=if row.origin_equip_wep1()<0 {0}else{crate::smith::level_max(params,row.reinforce_type_id())};
    // 面板上的等级按普通武器算，失色武器按同一强度折算
    let level=if max==0 {0}else if max<=i32::from(erdtree_tower::contracts::SOMBER_MAX) {reinforcement_level(reinforcement_peak(level,25),10)}else{level}.min(max as u8);
    crate::card_affixes::grant(data,id,None,|data|crate::items::give_at_level(data,id,-1,Some(level)))?;
    Ok(if level>0 {format!("已获得 {name} +{level}")}else{format!("已获得 {name}")})
}

/// 场内每帧（角色在场、没有读图）：更新面板能做的事，处理换对手、开战与离开。返回 true 表示这一帧到此为止
pub(super) fn tick(state:&mut Runtime,world:&mut WorldChrMan,game:&GameMan,dead:bool)->bool {
    if !active(state) {return false;}
    if game.warp_requested||dead {training::set_stage(Stage::Away);return false;}
    let settled=state.travel.is_none()&&state.command.is_none()&&state.resume_combat.is_none()
        &&state.view.run.as_ref().is_some_and(|r|r.retry_node.is_none())&&state.pending.as_ref().is_none_or(|p|p.completed);
    let stage=if fighting(state) {Stage::Fight}else if waiting(state) {Stage::Ready}else if settled {Stage::Done}else{Stage::Away};
    training::set_stage(stage);
    if matches!(stage,Stage::Ready|Stage::Done)&&training::take_dirty() {refresh(state);}
    match training::take_control() {
        Some(Control::Leave)=>{leave(state,world,"离开训练场，正在返回大赐福。");true},
        Some(Control::Start)=>{
            let grounded=world.main_player.as_ref().is_some_and(|p|p.chr_ins.modules.physics.standing_on_solid_ground&&!p.chr_ins.chr_flags1c5.is_invincible());
            // 正在翻滚、起跳或传送途中：等站稳再开始
            if !grounded||stage==Stage::Away {if let Some(s)=training::lock().as_mut(){s.control(Control::Start);}return false;}
            if let Err(error)=start(state,world,stage) {training::fail(error);}
            false
        },
        None=>false,
    }
}
/// 面板改了对手、强度或余烬：换成新的一场（等符文时连同目的节点一起换），圣杯瓶数量不变
fn refresh(state:&mut Runtime) {
    let Some((mut run,node))=training::next_fight().ok().or_else(||training::base().map(|run|(run,usize::MAX))) else{return};
    if let Some(flasks)=state.flasks.as_ref() {flasks.stamp(&mut run);}
    if let Some((travel,..))=state.travel.as_mut() {
        if node==usize::MAX {return;}
        travel.node=node;travel.enemy_preview=None;run.preparing_combat=Some(node);
    }
    state.view.run=Some(run);
}
/// 开战 / 再战：生命、专注与圣杯瓶回满。已经在等符文就直接换成新的一场，否则回到场地入口重新布置
fn start(state:&mut Runtime,world:&mut WorldChrMan,stage:Stage)->Result<(),String> {
    let (mut run,node)=training::next_fight()?;
    if stage==Stage::Fight {stop(state,world);training::cancel();}
    training::take_dirty();
    let (hp,fp)=refill(state,world,&mut run)?;
    if stage==Stage::Ready&&let Some((travel,_,saved_hp,saved_fp))=state.travel.as_mut() {
        travel.node=node;travel.enemy_preview=None;(*saved_hp,*saved_fp)=(hp,fp);
        run.preparing_combat=Some(node);state.view.run=Some(run);
        return Ok(());
    }
    // 三幕用同一块场地：换了幕也不必重新读图（见 ReuseCheck::same_scene）
    if let Some((seed,act,..))=state.combat_scene.as_mut() {(*seed,*act)=(run.seed,run.act);}
    state.view.run=Some(run);state.view.busy=true;state.command=Some(Action::Enter(node));
    Ok(())
}
fn refill(state:&mut Runtime,world:&mut WorldChrMan,run:&mut Run)->Result<(i32,i32),String> {
    let player=world.main_player.as_mut().ok_or("角色尚未就绪")?;
    crate::ailments::clear(&mut player.chr_ins)?;
    if let Some(flasks)=state.flasks.as_mut() {flasks.fill(unsafe {player.player_game_data.as_mut()})?;flasks.stamp(run);}
    let vitals=&mut player.chr_ins.modules.data;vitals.hp=vitals.max_hp;vitals.fp=vitals.max_fp;
    Ok((vitals.hp,vitals.fp))
}
/// 停下正在打的（或已经按了符文的）一场：撤下敌人，留在场内
fn stop(state:&mut Runtime,world:&mut WorldChrMan) {
    clear_fight(state,world);
    if let Some(pending)=state.pending.as_mut() {pending.completed=true;}
    if let Some(pending)=&state.pending {retire_group(pending,world);}
    if state.travel.take().is_some() {let _=crate::travel::clear_switch();}
    let _=crate::native_talk::set_flag(45007990,false);
    settle_spirits(state,world);
    if let Some(run)=state.view.run.as_mut() {if let Some(base)=training::base() {let flasks=(run.flasks,run.flask_blue);*run=base;(run.flasks,run.flask_blue)=flasks;}}
    state.view.busy=false;state.view.travelling=false;
}
/// 战斗专用的状态（词条、律法、余烬叠层、召唤的小怪）全部归零
fn clear_fight(state:&mut Runtime,world:&mut WorldChrMan) {
    state.boss_fight=Default::default();state.law_fight=Default::default();state.ember_fight=Default::default();state.dual_fight=Default::default();state.bout.end(world);
    state.boss_summons.clear(world);state.fool.clear(world);
    state.skip_fight=None;state.skip_target=None;state.skip_portal=false;
    state.view.boss_affixes=None;state.view.boss_affix_list.clear();state.view.boss_alert=None;state.view.law_clock=None;state.view.enemy_hp=None;
}
fn settle_spirits(state:&mut Runtime,world:&mut WorldChrMan) {
    if let Some(run)=state.view.run.as_ref()&&let Some(plan)=keep_summoned_ash(world,run) {state.ash_refunds=plan;state.ash_guard=Some(Instant::now());}
    world.summon_buddy_manager.disappear_requested=true;
}
/// 一场打完（赢了，或敌人没能生成 / 中途卸载）：清场，留在场内等下一步
pub(super) fn over(state:&mut Runtime,world:&mut WorldChrMan,outcome:Outcome) {
    let enemy=state.view.enemy_hp.map(|(hp,max)|(i64::from(hp),i64::from(max)));
    let won=outcome==Outcome::Victory;
    // 赢了的尸体留给游戏自己处理，下一场开始前再撤；其余情况立刻撤下
    clear_fight(state,world);
    if let Some(pending)=state.pending.as_mut() {pending.completed=true;}
    if !won&&let Some(pending)=&state.pending {retire_group(pending,world);}
    let _=crate::native_talk::set_flag(45007990,false);
    if let Some(player)=world.main_player.as_mut().filter(|p|p.chr_ins.modules.data.hp>0) {if let Err(error)=crate::ailments::clear(&mut player.chr_ins){crate::log(error);}}
    settle_spirits(state,world);
    state.view.busy=false;state.view.travelling=false;
    refresh(state);
    if won {training::finish(true,enemy);report(state,"训练胜利。");}
    else {
        training::cancel();
        training::fail(if outcome==Outcome::SpawnTimedOut{"敌人生成超时，请重新开始。"}else{"场景或敌人已卸载，请重新开始。"});
        report(state,"这一场没有打完。");
    }
}
/// 阵亡：不消耗徘徊赐福，复活后自动回到场地（与徘徊赐福走同一套传送）
pub(super) fn fell(state:&mut Runtime,world:&mut WorldChrMan) {
    let enemy=state.view.enemy_hp.map(|(hp,max)|(i64::from(hp),i64::from(max)));
    training::finish(false,enemy);
    match training::next_fight() {
        Ok((mut run,node))=>{
            run.retry_node=Some(node);
            state.boss_summons.clear(world);state.fool.clear(world);
            begin_death_retry(state,world,run);
            training::set_stage(Stage::Away);training::take_dirty();
            report(state,"倒下了：复活后自动回到场地。");
        },
        Err(error)=>{crate::log(format!("PRACTICE retry: {error}"));leave(state,world,"训练结束，正在返回大赐福。");},
    }
}
/// 传送或刷怪失败：记下原因，回大赐福（配装还在，可以直接再开始）
pub(super) fn abandon(state:&mut Runtime,world:&mut WorldChrMan,error:&str) {
    if !active(state) {return;}
    training::fail(error);retreat(state,world);
    if let Some(hub)=state.hub.as_mut() {hub.back_to_training();state.view.room=Some(hub.view());}
    report(state,error);
}
/// 离开训练场：回大赐福并重置角色
pub(super) fn leave(state:&mut Runtime,world:&mut WorldChrMan,message:&str) {
    retreat(state,world);
    if let Some(player)=world.main_player.as_mut() {crate::blessings::Blessings::clear_run(&mut player.chr_ins);}
    match state.hub.as_mut() {
        Some(hub)=>{hub.leave_training(world);state.view.room=Some(hub.view());},
        None=>training::end(),
    }
    report(state,message);
}
fn retreat(state:&mut Runtime,world:&mut WorldChrMan) {
    if state.travel.is_some() {let _=crate::travel::clear_switch();}
    if let Some(mut room)=state.attendant.take() {let _=room.suspend_dialogues();room.retire(world);}
    clear_fight(state,world);stop_map_combat(state,world);
    if let Some((pending,_))=state.lingering.take() {retire_group(&pending,world);}
    for flag in [45020970,45020971,45020972] {let _=crate::native_talk::set_flag(flag,false);}
    world.summon_buddy_manager.disappear_requested=true;
    state.pending=None;state.travel=None;state.combat_scene=None;state.reward_wait=None;state.spawn_used=false;
    state.command=None;state.resume_combat=None;state.death_retry=false;state.retry_ready_since=None;
    state.ash_refunds.clear();state.ash_guard=None;
    state.view.busy=false;state.view.travelling=false;state.view.ready=false;state.view.run=None;state.identity=None;state.flasks=None;
}
