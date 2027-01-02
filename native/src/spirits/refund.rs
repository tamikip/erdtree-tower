use std::{collections::{BTreeMap,HashMap},sync::Mutex,time::{Duration,Instant}};
use eldenring::cs::{SummonBuddyManager,WorldChrMan};

#[derive(Clone)]
struct Member {key:u64,param:i32,alive:bool,killed:bool}
pub(super) struct Use {goods:u32,before:Vec<(u64,i32)>,params:Vec<i32>,killed:std::collections::HashSet<u64>,loss_recorded:bool,members:HashMap<u64,(bool,Instant)>,pub(super) additional:Option<Instant>}
impl Use {
    pub(super) fn slots(&self)->usize {self.params.len().max(1)}
}
fn params_for_effect<'a>(pairs:impl Iterator<Item=(&'a i32,&'a i32)>,goods:u32,effect:i32)->Vec<i32> {
    let base=super::base_buddy_trigger(goods,effect);
    let mut exact=Vec::new();
    let mut shared=Vec::new();
    for (&trigger,&param) in pairs {
        if trigger==effect {exact.push(param);}
        else if trigger==base {shared.push(param);}
    }
    let mut params=if exact.is_empty(){shared}else{exact};
    params.sort_unstable();
    params.dedup();
    params
}
#[derive(Default)]
struct Ledger {inventory:Vec<(u32,u32)>,observed_inventory:Option<Vec<(u32,u32)>>,pending_restores:Vec<(u32,u32)>,rejected:Vec<(u32,Instant)>,next_check:Option<Instant>,uses:Vec<Use>,closed:bool,owner_dead:bool}
#[derive(Debug)]
pub(crate) struct Refund {pub goods:u32,pub quantity:u32,post_spend_max:u32,target:Option<u32>,confirmed:bool}
fn count(inventory:&[(u32,u32)],goods:u32)->u32 {inventory.iter().filter(|(id,_)|*id==goods).fold(0,|sum,(_,n)|sum.saturating_add(*n))}
fn take_pending(pending:&mut Vec<(u32,u32)>,goods:u32,mut quantity:u32)->u32 {
    for (id,left) in pending.iter_mut() {
        if *id==goods&&quantity>0 {
            let used=(*left).min(quantity);
            *left-=used;quantity-=used;
        }
    }
    pending.retain(|(_,left)|*left>0);
    quantity
}
/// 骨灰随身最多持有 1 个（EquipParamGoods.maxNum，骨灰类 8400 种全是 1）
const ASH_CAP:u32=1;
impl Refund {
    /// 消耗已经落到背包后才发；发放量不超过随身上限还能装下的数量。
    /// 背包里已经有这只骨灰（例如战斗中捕灵又抓到同一种）时没有可发的，直接算完成——
    /// 原来照样发一个、等背包变成 2 个，永远等不到，整批确认卡住，之后整局的骨灰都不再记账退还。
    fn grant(&mut self,current:u32)->Option<u32>{
        if self.confirmed||self.target.is_some()||current>self.post_spend_max {return None;}
        let quantity=self.quantity.min(ASH_CAP.saturating_sub(current));
        if quantity==0 {self.confirmed=true;return None;}
        Some(quantity)
    }
    fn requested(&mut self,current:u32,quantity:u32){self.target=Some(current.saturating_add(quantity));}
    fn confirm(&mut self,current:u32){if self.target.is_some_and(|target|current>=target){self.confirmed=true;}}
}
impl Ledger {
    fn refresh_inventory(&mut self,current:&[(u32,u32)]) {
        if self.closed||self.observed_inventory.as_deref()==Some(current){return;}
        let previous=self.observed_inventory.as_deref().unwrap_or(&self.inventory);
        let mut additions=BTreeMap::<u32,u32>::new();
        if previous!=current {
            for &(id,n) in current {
                let total=additions.entry(id).or_default();
                *total=total.saturating_add(n);
            }
            for &(id,n) in previous {
                if let Some(total)=additions.get_mut(&id){*total=total.saturating_sub(n);}
            }
        }
        current.clone_into(self.observed_inventory.get_or_insert_with(Vec::new));
        for (goods,quantity) in additions {
            if quantity==0 {continue;}
            let quantity=take_pending(&mut self.pending_restores,goods,quantity);
            if quantity==0 {continue;}
            let before=count(&self.inventory,goods);
            self.inventory.retain(|(id,_)|*id!=goods);
            self.inventory.push((goods,before.saturating_add(quantity)));
        }
    }
    fn expected_remaining(&self,goods:u32)->u32 {
        let used=self.uses.iter().filter(|u|u.goods==goods).count() as u32;
        count(&self.inventory,goods).saturating_sub(used)
    }
    fn needs_rejected_refund(&mut self,goods:u32,current:&[(u32,u32)])->bool {
        if self.closed{return false;}
        self.refresh_inventory(current);
        !self.pending_restores.iter().any(|&(id,_)|id==goods)&&count(current,goods)<self.expected_remaining(goods)
    }
    fn reject(&mut self,goods:u32,now:Instant) {
        if goods!=0&&!self.rejected.iter().any(|&(id,_)|id==goods) {self.rejected.push((goods,now));}
    }
    fn due(&mut self,now:Instant)->Vec<u32> {
        if self.rejected.is_empty()||self.next_check.is_some_and(|at|at>now) {return Vec::new();}
        self.next_check=Some(now+Duration::from_millis(150));
        self.rejected.retain(|&(_,at)|now.saturating_duration_since(at)<Duration::from_secs(5));
        self.rejected.iter().map(|&(id,_)|id).collect()
    }
    fn record_restore(&mut self,goods:u32,quantity:u32) {
        if self.closed||quantity==0{return;}
        self.pending_restores.push((goods,quantity));
    }
    fn accept(&mut self,usage:Use) {
        let used=self.uses.iter().filter(|u|u.goods==usage.goods).count() as u32;
        if !self.closed&&count(&self.inventory,usage.goods)>used{self.uses.push(usage);}
    }
    fn observe(&mut self,members:&[Member],cleanup:bool,now:Instant) {
        if self.closed||self.owner_dead{return;}
        for usage in &mut self.uses {
            for (key,(alive,seen)) in &mut usage.members {
                if !cleanup||now.saturating_duration_since(*seen)>Duration::from_secs(2)||members.iter().any(|m|m.key==*key) {
                    *alive=false;
                }
            }
        }
        for member in members {
            let existing=|u:&Use|u.members.contains_key(&member.key);
            let fresh=|u:&Use|!u.before.contains(&(member.key,member.param));
            let exact=|u:&Use|u.params.contains(&member.param);
            let owner=self.uses.iter().position(|u|existing(u)&&exact(u))
                .or_else(||self.uses.iter().rposition(|u|fresh(u)&&exact(u)))
                .or_else(||self.uses.iter().position(|u|existing(u)&&u.params.is_empty()))
                .or_else(||self.uses.iter().rposition(|u|fresh(u)&&u.params.is_empty()));
            if let Some(i)=owner {
                let usage=&mut self.uses[i];
                if member.killed&&!cleanup {usage.killed.insert(member.key);}
                if member.alive {usage.killed.remove(&member.key);}
                usage.members.insert(member.key,(member.alive,now));
            }
        }
    }
    fn take_unspawned(&mut self,now:Instant)->Option<u32> {
        if self.closed||self.owner_dead {return None;}
        let current=self.observed_inventory.as_deref()?;
        let index=self.uses.iter().position(|u|u.members.is_empty()
            &&u.additional.is_some_and(|at|now.saturating_duration_since(at)>=Duration::from_secs(5))
            &&count(current,u.goods)==0)?;
        Some(self.uses.remove(index).goods)
    }
    fn death(&mut self,members:&[Member],now:Instant) {
        if self.closed||self.owner_dead{return;}
        self.observe(members,true,now);self.owner_dead=true;
    }
    fn recover(&mut self,summoner:bool)->Vec<Refund> {
        if !self.owner_dead||self.closed{return Vec::new();}
        self.owner_dead=false;self.finish(summoner)
    }
    fn take_losses(&mut self)->Vec<u32> {
        let mut losses=Vec::new();
        for u in &mut self.uses {
            if !u.loss_recorded&&!u.members.is_empty()&&u.members.keys().all(|key|u.killed.contains(key)){
                losses.push(0x40000000|u.goods);u.loss_recorded=true;
            }
        }
        losses
    }
    fn living_groups(&self)->Option<usize> {
        (!self.closed&&!self.uses.is_empty()).then(||self.uses.iter().filter(|u|u.members.values().any(|(alive,_)|*alive)).count())
    }
    /// 营地、商店这类没有战斗的房间（打木桩试伤害）：召出的骨灰全部离场后原数退还，账本继续记后面的召唤。
    /// 只退已经真正出场过的那几次（还没出场的召唤留到下一次结算），不看职业。
    fn practice_settle(&mut self)->Vec<Refund> {
        if self.closed||self.owner_dead||self.uses.is_empty() {return Vec::new();}
        if self.uses.iter().any(|u|u.members.is_empty()||u.members.values().any(|(alive,_)|*alive)) {return Vec::new();}
        let mut spent=BTreeMap::<u32,u32>::new();
        for usage in &self.uses {*spent.entry(usage.goods).or_default()+=1;}
        self.uses.clear();
        spent.into_iter().map(|(goods,quantity)| {
            self.record_restore(goods,quantity);
            Refund{goods,quantity,post_spend_max:count(&self.inventory,goods).saturating_sub(quantity),target:None,confirmed:false}
        }).collect()
    }
    /// 战斗结束时没有任何成员活着的那组骨灰都算战死：成员可能在我们看到它倒地之前就被游戏移除（掉出场地、死亡后立即消失），
    /// 这种情况原来既不返还也不记进战死名单，营地「复活骨灰」里就找不到
    fn mark_vanished_as_lost(&mut self) {
        for u in &mut self.uses {
            if !u.loss_recorded&&!u.members.is_empty()&&u.members.values().all(|(alive,_)|!*alive) {
                let keys:Vec<u64>=u.members.keys().copied().collect();
                u.killed.extend(keys);
            }
        }
    }
    #[cfg(test)]
    fn settle(&mut self)->Vec<Refund> {self.finish(true)}
    fn finish(&mut self,keep_alive:bool)->Vec<Refund> {
        if self.closed{return Vec::new();}
        self.mark_vanished_as_lost();self.closed=true;
        let mut counts=BTreeMap::<u32,(u32,u32)>::new();
        for usage in &self.uses {
            let entry=counts.entry(usage.goods).or_default();
            let missing=usage.additional.is_some()&&usage.members.is_empty()
                &&self.observed_inventory.as_deref().is_some_and(|items|count(items,usage.goods)==0);
            entry.0+=1;
            entry.1+=u32::from(missing||keep_alive&&usage.members.values().any(|(alive,_)|*alive));
        }
        counts.into_iter().filter_map(|(goods,(spent,surviving))| {
            let before=count(&self.inventory,goods);
            (surviving>0).then_some(Refund{goods,quantity:surviving,post_spend_max:before.saturating_sub(spent),target:None,confirmed:false})
        }).collect()
    }
}

static LEDGER:Mutex<Ledger>=Mutex::new(Ledger{inventory:Vec::new(),observed_inventory:None,pending_restores:Vec::new(),rejected:Vec::new(),next_check:None,uses:Vec::new(),closed:true,owner_dead:false});
fn local_members(manager:&SummonBuddyManager,owner:i32,owner_dead:bool)->Vec<Member> {
    manager.groups.iter().filter(|pair|pair.first==owner).flat_map(|pair|pair.second.iter()).filter(|group|!group.is_remote).filter_map(|group| {
        let chr=super::live_chr(group)?;let handle=chr.field_ins_handle;
        Some(Member{key:(u64::from(handle.block_id.0 as u32)<<32)|u64::from(handle.selector.0),param:group.buddy_param_id,
            killed:chr.modules.data.hp<=0||chr.chr_flags1c5.death_flag(),
            alive:chr.modules.data.hp>0&&!chr.chr_flags1c5.death_flag()&&(owner_dead||!group.disappear_requested||manager.disappear_requested)})
    }).collect()
}
pub(super) fn capture(manager:&SummonBuddyManager,goods:i32,effect:i32)->Option<Use> {
    let goods=(goods>0).then_some(goods as u32&0x0fffffff)?;
    let player=unsafe {eldenring::cs::PlayerIns::local_player()}.ok()?;
    let owner=unsafe {player.player_game_data.as_ref()}.character_event_id as i32;
    let before=local_members(manager,owner,false).into_iter().map(|m|(m.key,m.param)).collect();
    let params=params_for_effect(manager.trigger_speffect_to_buddy_map.iter(),goods,effect);
    Some(Use{goods,before,params,killed:Default::default(),loss_recorded:false,members:HashMap::new(),additional:None})
}
pub(super) fn accepted(usage:Use) {
    if let Ok(mut ledger)=LEDGER.lock(){let count=ledger.uses.len();let goods=usage.goods;let params=usage.params.clone();ledger.accept(usage);
        if ledger.uses.len()!=count {super::super::log(format!("ASH_GROUP accepted use={} goods={goods} buddy_params={params:?}",count+1));}
        else {super::super::log(format!("ASH_GROUP ignored request goods={goods}: encounter closed, limit reached, or absent from starting inventory"));}}
}
pub(crate) fn begin(before:&[(u32,u32)]) {if let Ok(mut ledger)=LEDGER.lock(){*ledger=Ledger{inventory:before.to_vec(),..Default::default()};}}
pub(crate) fn take_losses()->Vec<u32>{LEDGER.lock().map(|mut l|l.take_losses()).unwrap_or_default()}
pub(crate) fn living_groups()->Option<usize> {LEDGER.lock().ok().and_then(|ledger|ledger.living_groups())}
pub(crate) fn tracking()->bool {LEDGER.lock().is_ok_and(|ledger|!ledger.closed)}
pub(crate) fn close(){if let Ok(mut ledger)=LEDGER.lock(){ledger.closed=true;ledger.owner_dead=false;ledger.rejected.clear();}}
pub(crate) fn recover(summoner:bool)->Vec<Refund> {
    let Ok(mut ledger)=LEDGER.lock() else{return Vec::new();};
    let plan=ledger.recover(summoner);
    if !plan.is_empty(){super::super::log(format!("ASH_GROUP revival refunds={:?}",plan.iter().map(|r|(r.goods,r.quantity)).collect::<Vec<_>>()));}
    plan
}
pub(crate) fn observe(world:&WorldChrMan) {
    if !LEDGER.lock().is_ok_and(|ledger|!ledger.closed&&!ledger.owner_dead){return;}
    let Some(player)=world.main_player.as_ref() else{return;};
    let manager=&world.summon_buddy_manager;
    let owner=unsafe {player.player_game_data.as_ref()}.character_event_id as i32;
    let dead=player.chr_ins.modules.data.hp<=0||player.chr_ins.chr_flags1c5.death_flag();
    let members=local_members(manager,owner,dead);
    let inventory=if dead {None}else{super::super::loadout::ash_snapshot(unsafe {player.player_game_data.as_ref()}).ok()};
    if let Ok(mut ledger)=LEDGER.lock() {
        if dead {ledger.death(&members,Instant::now());return;}
        if ledger.owner_dead{return;}
        if let Some(inventory)=inventory {ledger.refresh_inventory(&inventory);}
        if !ledger.closed&&ledger.uses.is_empty()&&!members.is_empty()&&manager.active_summon_goods_id>0&&!manager.disappear_requested&&super::ACTIVE.load(std::sync::atomic::Ordering::Acquire) {
            // 召唤请求没被追踪到时（没装上追踪，或开战前就召唤了：倒数、敌人还没出现时追踪还没开），按场上的召唤物补记这一次，
            // 否则胜利时召唤物还活着也不返还骨灰（玩家日志：每场都是开战前召唤，ASH_GROUP victory refunds=[]）
            let goods=manager.active_summon_goods_id as u32&0x0fffffff;
            let params=params_for_effect(manager.trigger_speffect_to_buddy_map.iter(),goods,manager.active_summon_speffect_id as i32);
            ledger.accept(Use{goods,before:Vec::new(),params,killed:Default::default(),loss_recorded:false,members:HashMap::new(),additional:None});
            if !ledger.uses.is_empty() {super::super::log(format!("ASH_GROUP untracked summon recorded goods={goods} members={}",members.len()));}
        }
        ledger.observe(&members,manager.disappear_requested,Instant::now());
    }
}
pub(super) fn rejected(goods:i32) {
    if goods>0&&let Ok(mut ledger)=LEDGER.lock(){ledger.reject(goods as u32&0x0fffffff,Instant::now());}
}
pub(crate) fn retry_rejected(data:&mut eldenring::cs::PlayerGameData,before:&[(u32,u32)],idle:bool) {
    let due={
        let Ok(mut ledger)=LEDGER.lock() else{return;};
        let now=Instant::now();
        if idle&&let Some(goods)=ledger.take_unspawned(now) {
            ledger.reject(goods,now);
            super::super::log(format!("ASH_GROUP accepted but never spawned goods={goods}"));
        }
        ledger.due(now)
    };
    for id in due {
        match refund_rejected(data,before,id) {
            Ok(0)=>{},
            Ok(n)=>{
                if let Ok(mut ledger)=LEDGER.lock(){ledger.rejected.retain(|&(goods,_)|goods!=id);}
                super::super::log(format!("TOWER_TWIN rejected ash {id} returned: {n}"));
            }
            Err(error)=>super::super::log_repeating(format!("TOWER_TWIN ash {id} refund delayed: {error}")),
        }
    }
}
pub(crate) fn settle(world:&WorldChrMan,summoner:bool)->Vec<Refund> {
    observe(world);
    let Ok(mut ledger)=LEDGER.lock() else{return Vec::new();};
    if !ledger.closed {for (index,usage) in ledger.uses.iter().enumerate() {
        super::super::log(format!("ASH_GROUP victory use={} goods={} living={} tracked={}",index+1,usage.goods,usage.members.values().filter(|(alive,_)|*alive).count(),usage.members.len()));
    }}
    let plan=ledger.finish(summoner);
    super::super::log(format!("ASH_GROUP victory refunds={:?}",plan.iter().map(|r|(r.goods,r.quantity)).collect::<Vec<_>>()));
    plan
}
pub(crate) fn practice_settle()->Vec<Refund> {
    let plan=LEDGER.lock().map(|mut ledger|ledger.practice_settle()).unwrap_or_default();
    if !plan.is_empty() {super::super::log(format!("ASH_GROUP practice refunds={:?}",plan.iter().map(|r|(r.goods,r.quantity)).collect::<Vec<_>>()));}
    plan
}
pub(crate) fn pump(data:&mut eldenring::cs::PlayerGameData,plan:&mut [Refund])->Result<bool,String> {
    let snapshot=super::super::loadout::ash_snapshot(data)?;
    let mut grants=Vec::new();
    for (index,refund) in plan.iter_mut().enumerate() {
        let current=count(&snapshot,refund.goods);
        refund.confirm(current);
        if let Some(quantity)=refund.grant(current) {grants.push((index,current,quantity));}
    }
    for chunk in grants.chunks(2) {
        let items:Vec<_>=chunk.iter().map(|&(index,_,quantity)|((0x40000000|plan[index].goods) as i32,quantity as i32,-1)).collect();
        super::super::items::give(&items)?;
        for &(index,current,quantity) in chunk {let refund=&mut plan[index];refund.requested(current,quantity);
            super::super::log(format!("ASH_GROUP refund requested goods={} quantity={quantity} target={:?}",refund.goods,refund.target));}
    }
    Ok(plan.iter().all(|r|r.confirmed))
}
fn refund_rejected(data:&mut eldenring::cs::PlayerGameData,fallback_before:&[(u32,u32)],goods:u32)->Result<usize,String> {
    let current=super::super::loadout::ash_snapshot(data)?;
    let decision={
        let Ok(mut ledger)=LEDGER.lock() else{return Ok(0);};
        if ledger.closed {
            if ledger.uses.iter().any(|u|u.goods==goods)||ledger.pending_restores.iter().any(|&(id,_)|id==goods) {return Ok(0);}
            None
        } else {Some(ledger.needs_rejected_refund(goods,&current))}
    };
    let Some(needed)=decision else {return super::super::loadout::refund_spent_ashes(data,fallback_before,Some(goods));};
    if !needed {return Ok(0);}
    let item=eldenring::cs::ItemId::new(eldenring::cs::ItemCategory::Goods,goods).map_err(|e|e.to_string())?;
    super::super::items::give(&[(item.into_inner() as i32,1,-1)])?;
    if let Ok(mut ledger)=LEDGER.lock() {ledger.record_restore(goods,1);}
    super::super::log(format!("ASH_GROUP rejected summon refund requested: goods={goods} current={current:?}"));
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groups_that_vanish_without_being_seen_dead_still_count_as_fallen(){
        let mut l=two();let t=Instant::now();
        l.observe(&[member(1,10,true),member(2,10,true),member(3,20,true)],false,t);
        // 第一组的两只直接从列表里消失（没看到倒地），第二组还活着
        l.observe(&[member(3,20,true)],false,t);
        assert!(l.take_losses().is_empty(),"not yet: the fight is still going");
        let plan=l.settle();
        assert_eq!(plan.iter().map(|r|(r.goods,r.quantity)).collect::<Vec<_>>(),[(200,1)],"the living group is refunded");
        assert_eq!(l.take_losses(),[0x40000000|100],"the vanished group is recorded for camp revival");
        assert!(l.take_losses().is_empty());
    }
    #[test]
    fn camp_records_one_dead_group_and_ignores_cleanup(){
        let mut l=two();let t=Instant::now();
        l.observe(&[member(1,10,false),member(2,10,true),member(3,20,true)],false,t);
        assert!(l.take_losses().is_empty());
        l.observe(&[member(2,10,false)],false,t);
        assert_eq!(l.take_losses(),[0x40000000|100]);
        l.observe(&[member(3,20,false)],true,t);
        assert!(l.take_losses().is_empty());
    }
    #[test]
    fn revival_preserves_living_ashes_before_owner_cleanup_only_once() {
        let mut ledger=two();let now=Instant::now();
        ledger.observe(&[member(1,10,true),member(3,20,false)],false,now);
        ledger.death(&[],now);
        ledger.observe(&[],false,now+Duration::from_secs(20));
        ledger.death(&[],now+Duration::from_secs(20));
        let plan=ledger.recover(true);
        assert_eq!(plan.iter().map(|r|(r.goods,r.quantity)).collect::<Vec<_>>(),[(100,1)]);
        assert!(ledger.recover(true).is_empty());assert!(ledger.settle().is_empty());
    }
    #[test]
    fn ordinary_revival_reopens_tracking_without_refunding_survivors() {
        let mut ledger=two();let now=Instant::now();
        ledger.observe(&[member(1,10,true),member(3,20,false)],false,now);
        ledger.death(&[],now);
        assert!(ledger.recover(false).is_empty());
        assert!(ledger.closed&&!ledger.owner_dead);
        assert_eq!(ledger.take_losses(),[0x40000000|200]);
        assert!(ledger.recover(true).is_empty());
    }
    #[test]
    fn unchanged_snapshots_preserve_real_purchases_and_repeated_deductions() {
        let mut ledger=Ledger::default();
        for _ in 0..3 {
            for _ in 0..5 {ledger.refresh_inventory(&[(212000,1)]);}
            assert_eq!(count(&ledger.inventory,212000),1);
            for _ in 0..5 {ledger.refresh_inventory(&[]);}
            assert!(ledger.needs_rejected_refund(212000,&[]));
            ledger.record_restore(212000,1);
        }
        ledger.refresh_inventory(&[(212000,1),(213000,1)]);
        ledger.refresh_inventory(&[(213000,1),(212000,1)]);
        assert!(ledger.pending_restores.is_empty());
        assert_eq!(count(&ledger.inventory,212000),1);
        assert_eq!(count(&ledger.inventory,213000),1);
    }
    #[test]
    fn ash_killed_on_owner_death_frame_is_not_returned() {
        let mut ledger=two();let now=Instant::now();
        ledger.observe(&[member(1,10,true),member(3,20,true)],false,now);
        ledger.death(&[member(1,10,false),member(3,20,true)],now);
        let plan=ledger.recover(true);
        assert_eq!(plan.iter().map(|r|(r.goods,r.quantity)).collect::<Vec<_>>(),[(200,1)]);
    }
    #[test]
    fn shop_purchase_is_tracked_and_portal_cannot_refund_it_twice() {
        let mut ledger=Ledger::default();
        ledger.refresh_inventory(&[(212000,1)]);
        ledger.accept(usage(212000,&[],212000));
        ledger.refresh_inventory(&[(212000,1)]);
        ledger.accept(usage(212000,&[],212000));
        assert_eq!(ledger.uses.len(),1,"pending consumption is not a new purchase");
        ledger.refresh_inventory(&[]);
        ledger.observe(&[member(1,212000,true),member(2,212000,true)],false,Instant::now());
        let refunds=ledger.settle();
        assert_eq!((refunds[0].goods,refunds[0].quantity),(212000,1));
        assert!(ledger.settle().is_empty(),"victory and portal share one receipt");
    }
    #[test]
    fn event_precombat_use_survives_empty_post_summon_inventory() {
        let mut ledger=Ledger{inventory:vec![(212000,1)],..Default::default()};
        ledger.accept(usage(212000,&[],212000));
        ledger.observe(&[member(1,212000,true),member(2,212000,true)],false,Instant::now());
        let mut refunds=ledger.settle();
        assert_eq!(refunds.len(),1);
        assert_eq!((refunds[0].goods,refunds[0].quantity),(212000,1),"one ash, not two skeletons");
        assert_eq!(refunds[0].grant(0),Some(1));
        assert!(ledger.settle().is_empty(),"settlement cannot pay twice");
    }
    #[test]
    fn summoner_resummons_after_two_dead_groups_still_refund_the_survivor() {
        let mut ledger=Ledger{inventory:vec![(270039,3)],..Default::default()};
        for index in 0..3 {
            let before:Vec<_>=(1..=index).collect();
            ledger.accept(usage(270039,&before,1600039000));
            ledger.observe(&[member(index+1,1600039000,index==2)],false,Instant::now());
        }
        assert_eq!(ledger.uses.len(),3);
        ledger.accept(usage(270039,&[1,2,3],1600039000));
        assert_eq!(ledger.uses.len(),3,"cannot refund more uses than the held inventory");
        let plan=ledger.settle();
        assert_eq!(plan.iter().map(|r|(r.goods,r.quantity)).collect::<Vec<_>>(),[(270039,1)]);
        assert!(ledger.settle().is_empty());
    }
    #[test]
    fn custom_spirits_refund_each_surviving_group_at_its_original_level() {
        let mut ledger=Ledger{inventory:vec![(270039,1),(272011,1)],..Default::default()};
        ledger.accept(usage(270039,&[],1600039000));
        ledger.accept(usage(272011,&[1],1600091000));
        ledger.observe(&[member(1,1600039000,true),member(2,1600091000,false)],false,Instant::now());
        let refunds=ledger.settle();
        assert_eq!(refunds.iter().map(|r|(r.goods,r.quantity)).collect::<Vec<_>>(),[(270039,1)]);
    }
    fn usage(goods:u32,before:&[u64],param:i32)->Use {Use{goods,before:before.iter().map(|&key|(key,param)).collect(),params:vec![param],killed:Default::default(),loss_recorded:false,members:HashMap::new(),additional:None}}
    #[test]fn fortified_ashes_keep_native_variant_and_exact_matches_win(){
        let pairs=[(226000,22600000),(226000,22600001),(226000,22600000),(233000,1),(233100,2),(233200,3),
            (20218000,4),(611047000,5),(226004,6),(611079000,7)];
        let roster=|goods,effect|params_for_effect(pairs.iter().map(|(k,v)|(k,v)),goods,effect);
        assert_eq!(roster(226002,226002),[22600000,22600001]);
        assert_eq!(roster(226004,226004),[6]);
        assert_eq!(roster(233005,233105),[2]);
        assert_eq!(roster(233010,233210),[3]);
        assert_eq!(roster(2218006,20218006),[4]);
        assert_eq!(roster(296007,611047000),[5]);
        assert_eq!(roster(296039,611079000),[7]);
        assert!(roster(226011,226011).is_empty());
        assert!(roster(226002,226003).is_empty());
        assert!(roster(226002,0).is_empty());
    }
    #[test]fn a_reused_handle_does_not_revive_a_different_group(){
        let t=Instant::now();let mut l=two();
        l.uses[1].before=vec![(1,10)];
        l.observe(&[member(1,10,true)],false,t);
        l.observe(&[member(1,20,true)],false,t);
        assert_eq!(l.living_groups(),Some(1));
        assert_eq!(l.settle().iter().map(|r|r.goods).collect::<Vec<_>>(),[200]);
        assert_eq!(l.take_losses(),[0x40000000|100]);
    }
    #[test]fn a_delayed_member_belongs_to_its_own_formation_before_any_unknown_ash(){
        let t=Instant::now();let mut l=two();
        l.uses[1].params.clear();l.uses[1].additional=Some(t);l.refresh_inventory(&[]);
        l.uses[0].params.push(11);
        assert_eq!(l.uses[0].slots(),2);assert_eq!(l.uses[1].slots(),1);
        l.observe(&[member(1,10,true),member(3,11,true)],false,t);
        assert_eq!(l.uses[0].members.len(),2);
        assert_eq!(l.take_unspawned(t+Duration::from_secs(6)),Some(200));
    }
    #[test]fn rejected_requests_are_independent_deduplicated_and_expire(){
        let t=Instant::now();let mut l=Ledger::default();
        l.reject(100,t);l.reject(100,t);l.reject(200,t+Duration::from_secs(1));
        assert_eq!(l.due(t+Duration::from_secs(1)),[100,200]);
        assert!(l.due(t+Duration::from_secs(1)).is_empty());
        assert_eq!(l.due(t+Duration::from_secs(5)),[200]);
        assert!(l.due(t+Duration::from_secs(6)).is_empty());
    }
    #[test]fn failed_extra_use_is_returned_even_without_survivor_passive(){
        let t=Instant::now();let mut l=two();
        l.uses[1].additional=Some(t);l.refresh_inventory(&[]);
        l.observe(&[member(1,10,true)],false,t);
        assert_eq!(l.finish(false).iter().map(|r|r.goods).collect::<Vec<_>>(),[200]);
        assert!(l.finish(false).is_empty());
    }
    #[test]fn additional_request_must_have_spent_an_ash_and_never_spawned(){
        let t=Instant::now();let later=t+Duration::from_secs(6);
        let mut l=two();l.uses[1].additional=Some(t);
        l.refresh_inventory(&[(200,1)]);
        assert_eq!(l.take_unspawned(later),None);
        l.refresh_inventory(&[]);
        assert_eq!(l.take_unspawned(t),None);
        assert_eq!(l.take_unspawned(later),Some(200));
        assert!(l.needs_rejected_refund(200,&[]));
        assert_eq!(l.take_unspawned(later),None);
        assert!(l.settle().is_empty());
        for spawned in [false,true] {
            let mut l=two();l.uses[1].additional=Some(t);l.refresh_inventory(&[]);
            if spawned {l.observe(&[member(3,20,false)],false,t);assert_eq!(l.take_unspawned(later),None);}
            assert_eq!(l.settle().iter().map(|r|r.goods).collect::<Vec<_>>(),if spawned {vec![]}else{vec![200]});
        }
    }
    fn member(key:u64,param:i32,alive:bool)->Member {Member{key,param,alive,killed:!alive}}
    fn two()->Ledger {let mut l=Ledger{inventory:vec![(100,1),(200,1)],..Default::default()};l.accept(usage(100,&[],10));l.accept(usage(200,&[1,2],20));l}
    #[test]fn a_summon_made_before_tracking_started_is_still_refunded_once(){let mut l=Ledger{inventory:vec![(100,1)],..Default::default()};l.accept(usage(100,&[],10));l.observe(&[member(1,10,true)],false,Instant::now());assert!(l.uses.len()==1);l.accept(usage(100,&[],10));assert_eq!(l.uses.len(),1,"only one ash was held");let p=l.settle();assert_eq!(p.iter().map(|p|(p.goods,p.quantity)).collect::<Vec<_>>(),[(100,1)]);}
    #[test]fn each_use_is_refunded_once_even_when_it_spawns_several_members(){let mut l=two();l.observe(&[member(1,10,false),member(2,10,true),member(3,20,true)],false,Instant::now());let p=l.settle();assert_eq!(p.iter().map(|p|(p.goods,p.quantity)).collect::<Vec<_>>(),[(100,1),(200,1)]);assert!(l.settle().is_empty());}
    #[test]fn one_dead_group_does_not_borrow_the_other_groups_survival(){for first_alive in [true,false]{let mut l=two();l.observe(&[member(1,10,first_alive),member(2,10,first_alive),member(3,20,!first_alive)],false,Instant::now());let p=l.settle();assert_eq!(p.len(),1);assert_eq!(p[0].goods,if first_alive{100}else{200});}}
    #[test]fn same_ash_used_twice_counts_surviving_uses_not_creatures(){let mut l=Ledger{inventory:vec![(100,2)],..Default::default()};l.accept(usage(100,&[],10));l.accept(usage(100,&[1],10));l.observe(&[member(1,10,true),member(2,10,true)],false,Instant::now());let p=l.settle();assert_eq!(p.len(),1);assert_eq!((p[0].quantity,p[0].post_spend_max),(2,0));}
    #[test]fn same_ash_with_only_second_alive_refunds_one(){let mut l=Ledger{inventory:vec![(100,2)],..Default::default()};l.accept(usage(100,&[],10));l.accept(usage(100,&[1],10));l.observe(&[member(1,10,false),member(2,10,true)],false,Instant::now());let p=l.settle();assert_eq!((p[0].quantity,p[0].post_spend_max),(1,0));}
    #[test]fn practice_refunds_every_dismissed_use_and_keeps_tracking(){
        let mut l=Ledger{inventory:vec![(100,2)],..Default::default()};let t=Instant::now();
        l.accept(usage(100,&[],10));
        assert!(l.practice_settle().is_empty(),"not yet spawned");
        l.observe(&[member(1,10,true)],false,t);
        assert!(l.practice_settle().is_empty(),"still on the field");
        l.observe(&[],true,t+Duration::from_secs(3));
        let p=l.practice_settle();assert_eq!(p.iter().map(|p|(p.goods,p.quantity,p.post_spend_max)).collect::<Vec<_>>(),[(100,1,1)]);
        assert!(!l.closed&&l.uses.is_empty());
        l.refresh_inventory(&[(100,2)]);assert_eq!(count(&l.inventory,100),2,"the refund is not counted as a new ash");
        l.accept(usage(100,&[],10));assert_eq!(l.uses.len(),1,"later summons are tracked again");
    }
    #[test]fn cleanup_grace_never_resurrects_an_observed_dead_group(){let start=Instant::now();let mut l=two();l.observe(&[member(1,10,true),member(3,20,true)],false,start);l.observe(&[member(1,10,false),member(3,20,true)],false,start+Duration::from_millis(10));l.observe(&[],true,start+Duration::from_millis(20));let p=l.settle();assert_eq!(p.len(),1);assert_eq!(p[0].goods,200);}
    #[test]fn vanished_group_without_cleanup_and_unrelated_members_are_not_refunded(){let mut l=two();let start=Instant::now();l.observe(&[member(1,10,true)],false,start);l.observe(&[member(99,99,true)],false,start+Duration::from_millis(10));assert!(l.settle().is_empty());}
    #[test]fn delayed_first_group_members_keep_their_buddy_param_identity(){let mut l=two();l.observe(&[member(1,10,false),member(2,10,false),member(3,20,false),member(4,10,true)],false,Instant::now());let p=l.settle();assert_eq!(p.len(),1);assert_eq!(p[0].goods,100);}
    #[test]fn async_refund_waits_for_consumption_and_never_grants_twice(){let mut r=Refund{goods:100,quantity:1,post_spend_max:0,target:None,confirmed:false};assert_eq!(r.grant(1),None,"consumption not landed yet");assert_eq!(r.grant(0),Some(1));r.requested(0,1);assert_eq!(r.grant(0),None);r.confirm(0);assert!(!r.confirmed);r.confirm(1);assert!(r.confirmed);assert_eq!(r.grant(0),None);}
    #[test]fn refund_never_exceeds_the_one_ash_carry_limit(){
        // 战斗中捕灵又拿到同一只骨灰：账本战前 2（1 + 捕获 1）、用掉 1，背包里已有 1 → 不再发，直接完成（玩家日志 target=Some(2) 卡死）
        let mut r=Refund{goods:201014,quantity:1,post_spend_max:1,target:None,confirmed:false};
        assert_eq!(r.grant(1),None);assert!(r.confirmed,"already holding the ash: nothing to give, settled");
        // 两组同名骨灰都活着（quantity 2）也只发到上限
        let mut r=Refund{goods:100,quantity:2,post_spend_max:0,target:None,confirmed:false};
        assert_eq!(r.grant(0),Some(1));r.requested(0,1);r.confirm(1);assert!(r.confirmed);
    }
    #[test]fn separate_inventory_entries_are_counted_and_unknown_goods_cannot_be_refunded(){let mut l=Ledger{inventory:vec![(100,1),(100,1)],..Default::default()};l.accept(usage(999,&[],10));assert!(l.uses.is_empty());l.accept(usage(100,&[],10));l.accept(usage(100,&[1],10));l.accept(usage(100,&[1,2],10));assert_eq!(l.uses.len(),2);l.observe(&[member(1,10,true),member(2,10,true)],false,Instant::now());assert_eq!(l.settle()[0].quantity,2);assert_eq!(count(&[(100,1),(100,1)],100),2);}
    #[test]
    fn rejected_summon_refunds_mid_fight_acquisitions_without_over_refunding_stacks() {
        let mut ledger=Ledger{inventory:vec![(100,2)],..Default::default()};
        // 1st summon accepted (consumes 1 of 2), 2nd summon rejected without deducting: must NOT grant extra copy.
        ledger.accept(usage(100,&[],10));
        assert!(!ledger.needs_rejected_refund(100,&[(100,1)]));
        // 2nd summon rejected AND deducted the remaining copy: must refund 1, and arrival must not inflate inventory.
        assert!(ledger.needs_rejected_refund(100,&[]));
        ledger.record_restore(100,1);
        assert!(!ledger.needs_rejected_refund(100,&[]));
        ledger.refresh_inventory(&[(100,1)]);
        assert_eq!(count(&ledger.inventory,100),2);
        assert!(!ledger.needs_rejected_refund(100,&[(100,1)]));
        // Mid-fight Capture / Shop ash not in starting snapshot: rejected deduction still refunds once.
        ledger.refresh_inventory(&[(100,1),(300,1)]);
        assert_eq!(count(&ledger.inventory,300),1);
        assert!(ledger.needs_rejected_refund(300,&[(100,1)]));
        ledger.record_restore(300,1);
        ledger.refresh_inventory(&[(100,1),(300,1)]);
        assert_eq!(count(&ledger.inventory,300),1,"restored copy is not counted as a second acquisition");
    }
    #[test]
    fn many_concurrent_summon_groups_settle_independently() {
        let mut ledger=Ledger{inventory:vec![(100,2),(200,1),(300,1),(400,1)],..Default::default()};
        ledger.accept(usage(100,&[],10));
        ledger.accept(usage(200,&[1],20));
        ledger.accept(usage(300,&[1,2],30));
        ledger.accept(usage(400,&[1,2,3],40));
        ledger.accept(usage(100,&[1,2,3,4],10));
        ledger.observe(&[member(1,10,true),member(2,20,false),member(3,30,true),member(4,40,true),member(5,10,true)],false,Instant::now());
        let plan=ledger.settle();
        assert_eq!(plan.iter().map(|r|(r.goods,r.quantity,r.post_spend_max)).collect::<Vec<_>>(),[(100,2,0),(300,1,0),(400,1,0)]);
    }
}
