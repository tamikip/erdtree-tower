use std::time::{Duration,Instant};
use eldenring::cs::{FieldInsHandle,WorldChrMan,ChrLoadStatus};
use super::{enemies::{self,Enemy},native_talk::{flag,set_flag}};

pub const COMBAT:u32=45007997;
pub const MIMIC_ENTITY:u32=51040742;
pub const MIMIC_REQUEST:u32=45023800;
pub const MIMIC_READY:u32=45023801;
pub const MIMIC_POS_BASE:u32=45023802;
pub const MIMIC_CAP_FLAG:u32=45023804;
pub fn mimic_ready()->bool {flag(MIMIC_CAP_FLAG).unwrap_or(false)}
pub fn entity(original:u32)->Result<u32,String> {
    // 扩展怪池实体没有守卫替身
    if enemies::extended_slot(original).is_some() {return Err("扩展怪池敌人不能作为事件守卫".into());}
    enemies::map_controls(original).ok_or("事件守卫配置无效")?;Ok(original+3000000)
}
fn offset(id:u32)->Result<u32,String> {
    let original=id.checked_sub(3000000).ok_or("事件守卫编号无效")?;
    entity(original)?;Ok(((original-48000000)/10000-1)*300+original%10000)
}
fn controls(id:u32)->Result<(u32,u32),String> {
    if id==MIMIC_ENTITY {return Ok((MIMIC_REQUEST,MIMIC_READY));}
    if let Some(c)=enemies::map_controls(id){return Ok(c);}
    let n=offset(id)?;Ok((45003000+n,45002000+n))
}
fn positions(id:u32,slot:usize)->Result<[(u32,bool);4],String> {
    if slot>=12{return Err("事件守卫站位超限".into());}
    let n=offset(id)?*4;
    let first=if n<1800 {45012000+n}else{45022000+n-1800};
    Ok(std::array::from_fn(|bit|(first+bit as u32,slot&(1<<bit)!=0)))
}
fn engaged(started:bool,elapsed:Duration)->bool {started&&elapsed>=super::travel::PREPARATION}
pub struct Guards {
    specs:Vec<Enemy>,ids:Vec<u32>,bound:Vec<(FieldInsHandle,usize)>,reset:bool,requested:bool,
    clock:Option<Instant>,engaged_at:Option<Instant>,active:bool,
    combat:u32,scaled:bool,mimic_slot:Option<usize>,
}
impl Guards {
    pub fn targets(&self)->impl Iterator<Item=(FieldInsHandle,usize)>+'_ {
        self.bound.iter().copied().filter(|_|self.active)
    }
    pub fn new(specs:Vec<Enemy>)->Result<Self,String> {
        Self::after(&[],specs)
    }
    pub fn after(earlier:&[Enemy],specs:Vec<Enemy>)->Result<Self,String> {
        if specs.is_empty()||specs.len()>12{return Err("事件守卫数量无效".into());}
        let all=[earlier,&specs].concat();
        let ids=enemies::map_entities(&all)?.into_iter().skip(earlier.len()).map(entity).collect::<Result<Vec<_>,_>>()?;
        Ok(Self{specs,ids,bound:vec![],reset:false,requested:false,clock:None,engaged_at:None,active:false,combat:COMBAT,scaled:false,mimic_slot:None})
    }
    pub fn mimic(spec:Enemy,chest_slot:u8)->Result<Self,String> {
        Ok(Self{specs:vec![spec],ids:vec![MIMIC_ENTITY],bound:vec![],reset:false,requested:false,clock:None,engaged_at:None,active:false,combat:COMBAT,scaled:false,mimic_slot:Some(usize::from(chest_slot.min(2)))})
    }
    pub fn is_mimic(&self)->bool {self.mimic_slot.is_some()}
    pub fn merchant()->Result<Self,String> {
        let spec=enemies::debug_encounters().into_iter().flatten().find(|e|e.name=="铃珠猎人").ok_or("缺少铃珠猎人参数")?;
        let ids=enemies::map_entities(&[spec])?;
        Ok(Self{specs:vec![spec],ids,bound:vec![],reset:false,requested:false,clock:None,engaged_at:None,active:false,combat:enemies::MAP_COMBAT_FLAG,scaled:false,mimic_slot:None})
    }
    pub fn engaged_elapsed(&self)->Option<Duration> {self.engaged_at.map(|t|t.elapsed())}
    pub fn total_count(&self)->u8 {self.specs.len().min(255) as u8}
    pub fn dead_count(&self,world:&WorldChrMan)->u8 {
        self.bound.iter().zip(self.ids.iter().zip(&self.specs)).filter(|((handle,address),(id,spec))| {
            world.chr_ins_by_handle(handle)
                .filter(|c|std::ptr::from_ref(*c) as usize==*address&&c.event_entity_id==**id&&c.npc_id==spec.model&&c.npc_param_id==spec.npc)
                .is_none_or(|chr|chr.modules.data.hp<=0||chr.chr_flags1c5.death_flag())
        }).count().min(255) as u8
    }
    pub fn force_retire(&mut self,world:&mut WorldChrMan) {
        for &(handle,address) in &self.bound {
            if let Some(chr)=world.chr_ins_by_handle_mut(&handle).filter(|c|std::ptr::from_ref(&**c) as usize==address) {
                chr.debug_flags.set_character_disabled(true);
                chr.debug_flags.set_force_unloaded(true);
            }
        }
        self.retire();
    }
    /// 斗兽场观战结算：保留败者的原生死亡动画与化灰，不强制卸载；仅对存活的胜者停手/设为中立无害，离房自动卸载
    pub fn settle_arena(&mut self,world:&mut WorldChrMan) {
        for &(handle,address) in &self.bound {
            if let Some(chr)=world.chr_ins_by_handle_mut(&handle).filter(|c|std::ptr::from_ref(&**c) as usize==address) {
                chr.chr_flags1c6.set_had_dropped_item(true);
                chr.chr_flags1c6.set_has_dropped_runes(true);
                if chr.modules.data.hp>0&&!chr.chr_flags1c5.death_flag() {
                    chr.team_type=0;
                    chr.chr_flags1c5.set_is_invincible(true);
                    chr.debug_flags.set_disabled_hit(true);
                    chr.debug_flags.set_disabled_secondary_actions(true);
                    chr.debug_flags.set_disabled_movement(true);
                }
            }
        }
        self.retire();
    }
    pub fn fighter_status(&self,world:&WorldChrMan,index:usize)->(i32,i32,bool) {
        let Some(&(handle,address))=self.bound.get(index) else {return (1,1,true);};
        let (id,spec)=(self.ids[index],&self.specs[index]);
        match world.chr_ins_by_handle(&handle)
            .filter(|c|std::ptr::from_ref(*c) as usize==address&&c.event_entity_id==id&&c.npc_id==spec.model&&c.npc_param_id==spec.npc)
        {
            Some(c)=>(c.modules.data.hp.max(0),c.modules.data.max_hp.max(1),c.modules.data.hp>0&&!c.chr_flags1c5.death_flag()),
            None=>(0,1,false),
        }
    }
    pub fn setup_arena_bout(&mut self,world:&mut WorldChrMan,act:u8,host:bool,balanced:&mut bool) {
        if self.bound.len()<2 {return;}
        let (h0,a0)=self.bound[0];
        let (h1,a1)=self.bound[1];
        if let Some(c0)=world.chr_ins_by_handle_mut(&h0).filter(|c|std::ptr::from_ref(&**c) as usize==a0) {
            c0.team_type=47;
            c0.chr_flags1c6.set_had_dropped_item(true);
            c0.chr_flags1c6.set_has_dropped_runes(true);
        }
        if let Some(c1)=world.chr_ins_by_handle_mut(&h1).filter(|c|std::ptr::from_ref(&**c) as usize==a1) {
            c1.team_type=6;
            c1.chr_flags1c6.set_had_dropped_item(true);
            c1.chr_flags1c6.set_has_dropped_runes(true);
        }
        if !host||*balanced {return;}
        let p0=world.chr_ins_by_handle(&h0).filter(|c|std::ptr::from_ref(*c) as usize==a0).map(|c|(c.modules.data.max_hp,c.modules.physics.position));
        let p1=world.chr_ins_by_handle(&h1).filter(|c|std::ptr::from_ref(*c) as usize==a1).map(|c|(c.modules.data.max_hp,c.modules.physics.position));
        if let (Some((max0,pos0)),Some((max1,pos1)))=(p0,p1) {
            let avg=((max0.max(1) as f32)+(max1.max(1) as f32))*0.5;
            let target=(3600+i32::from(act.min(4))*1200) as f32;
            let hp0=(target*((max0.max(1) as f32/avg).clamp(0.85,1.15))).round() as i32;
            let hp1=(target*((max1.max(1) as f32/avg).clamp(0.85,1.15))).round() as i32;
            let dx=pos1.0-pos0.0;
            let dz=pos1.2-pos0.2;
            let yaw0=dx.atan2(dz);
            let yaw1=(-dx).atan2(-dz);
            let q0=eldenring::rotation::Quaternion(0.0,(yaw0*0.5).sin(),0.0,(yaw0*0.5).cos());
            let q1=eldenring::rotation::Quaternion(0.0,(yaw1*0.5).sin(),0.0,(yaw1*0.5).cos());
            if let Some(c0)=world.chr_ins_by_handle_mut(&h0).filter(|c|std::ptr::from_ref(&**c) as usize==a0) {
                c0.modules.data.max_hp=hp0.max(1000);
                c0.modules.data.hp=hp0.max(1000);
                c0.modules.physics.orientation=q0;
                c0.modules.physics.interpolated_orientation=q0;
            }
            if let Some(c1)=world.chr_ins_by_handle_mut(&h1).filter(|c|std::ptr::from_ref(&**c) as usize==a1) {
                c1.modules.data.max_hp=hp1.max(1000);
                c1.modules.data.hp=hp1.max(1000);
                c1.modules.physics.orientation=q1;
                c1.modules.physics.interpolated_orientation=q1;
            }
            *balanced=true;
            super::log(format!("ARENA_PARTY balanced act={act} red={}({hp0}) blue={}({hp1})",self.specs[0].name,self.specs[1].name));
        }
    }
    /// 斗兽场加时赛（满 60 秒后）：每调用一次对所有存活斗士按最大生命百分比扣血（默认 5%/秒），避免拖平。
    pub fn apply_arena_decay(&self,world:&mut WorldChrMan,percent:f32) {
        for &(handle,address) in &self.bound {
            if let Some(chr)=world.chr_ins_by_handle_mut(&handle).filter(|c|std::ptr::from_ref(&**c) as usize==address)
                && chr.modules.data.hp>0 && !chr.chr_flags1c5.death_flag()
            {
                let drain=((chr.modules.data.max_hp.max(1) as f32)*percent).ceil().max(1.0) as i32;
                chr.modules.data.hp=chr.modules.data.hp.saturating_sub(drain).max(0);
            }
        }
    }
    pub fn scale_merchant(&mut self,world:&mut WorldChrMan,run:&erdtree_tower::Run,node:usize)->Result<(),String> {
        if self.scaled||!self.ready(){return Ok(());}
        if self.combat!=enemies::MAP_COMBAT_FLAG||self.bound.len()!=1{return Err("铃珠猎人实体配置无效".into());}
        let (handle,address)=self.bound[0];
        let chr=world.chr_ins_by_handle_mut(&handle).filter(|c|std::ptr::from_ref(&**c) as usize==address&&c.event_entity_id==self.ids[0]&&c.npc_param_id==self.specs[0].npc).ok_or("铃珠猎人尚未就绪")?;
        super::scaling::merchant(chr,run,node)?;
        self.scaled=true;Ok(())
    }
    pub fn ready(&self)->bool {self.bound.len()==self.ids.len()}
    pub fn spawn_requested(&self)->bool {self.requested}
    pub fn map_combat_active(&self)->bool {self.active&&self.combat==enemies::MAP_COMBAT_FLAG}
    pub fn prepare(&mut self,world:&WorldChrMan)->Result<(),String> {
        if self.ready(){return Ok(());}
        if !self.reset {self.retire();self.reset=true;return Ok(());}
        if !self.requested {
            if self.combat==enemies::MAP_COMBAT_FLAG {
                use fromsoftware_shared::FromStatic;
                let params=unsafe {eldenring::cs::SoloParamRepository::instance_mut()}.map_err(|_|"铃珠猎人参数未加载")?;
                params.get_mut::<eldenring::cs::NpcParam>(self.specs[0].npc as u32).ok_or("缺少铃珠猎人掉落参数")?.set_get_soul(7500);
            }
            for &id in &self.ids {if flag(controls(id)?.1)?{return Ok(());}}
            for (slot,&id) in self.ids.iter().enumerate() {
                if let Some(chest)=self.mimic_slot.filter(|_|id==MIMIC_ENTITY) {
                    for bit in 0..2 {set_flag(MIMIC_POS_BASE+bit,(chest&(1<<bit))!=0)?;}
                } else if self.combat==COMBAT {for (f,value) in positions(id,slot)?{set_flag(f,value)?;}}
                else {enemies::position_map_entity(id,slot)?;}
                set_flag(controls(id)?.0,true)?;
            }
            self.requested=true;return Ok(());
        }
        let mut bound=vec![];
        for (&id,spec) in self.ids.iter().zip(&self.specs) {
            if !flag(controls(id)?.1)?{return Ok(());}
            let Some(chr)=world.chr_sets.iter().flatten().flat_map(|s|s.characters()).find(|c|
                c.event_entity_id==id&&c.npc_id==spec.model&&c.npc_param_id==spec.npc
                &&c.modules.data.hp>0&&!c.chr_flags1c5.death_flag()&&!c.debug_flags.character_disabled()
                &&matches!(unsafe {c.chr_set_entry.as_ref()}.chr_load_status,ChrLoadStatus::Active|ChrLoadStatus::ReadyForActivation)) else{return Ok(());};
            bound.push((chr.field_ins_handle,std::ptr::from_ref(chr) as usize));
        }
        self.bound=bound;super::log(format!("Party event guards bound: {:?}",self.ids));Ok(())
    }
    pub fn poll(&mut self,world:&WorldChrMan,started:bool,host:bool)->Result<bool,String> {
        if !self.ready(){return Ok(false);}
        if started {self.clock.get_or_insert_with(Instant::now);}
        if self.mimic_slot.is_some() {
            if !started {return Ok(false);}
        } else if !engaged(started,self.clock.map_or(Duration::ZERO,|t|t.elapsed())){return Ok(false);}
        if !self.active {set_flag(self.combat,true)?;self.active=true;self.engaged_at=Some(Instant::now());super::log("Map challenge engaged after ready barrier");}
        if !host{return Ok(false);}
        let mut dead=0;
        for (&(handle,address),(&id,spec)) in self.bound.iter().zip(self.ids.iter().zip(&self.specs)) {
            let chr=world.chr_ins_by_handle(&handle).filter(|c|std::ptr::from_ref(*c) as usize==address&&c.event_entity_id==id&&c.npc_id==spec.model&&c.npc_param_id==spec.npc)
                .ok_or("事件守卫已卸载，未结算")?;
            if chr.modules.data.hp<=0||chr.chr_flags1c5.death_flag(){dead+=1;}
        }
        Ok(dead==self.bound.len())
    }
    /// Boss 血条：交战开始后（倒计时结束）仍活着的守卫，返回 (血条等级, 名称编号, 句柄)；联机成员也绑定了守卫，同样显示
    pub fn bars(&self,world:&WorldChrMan)->Vec<(u8,i32,FieldInsHandle)> {
        if !self.active {return Vec::new();}
        self.bound.iter().zip(self.ids.iter().zip(&self.specs)).filter_map(|(&(handle,address),(&id,spec))|{
            let chr=world.chr_ins_by_handle(&handle).filter(|c|std::ptr::from_ref(*c) as usize==address&&c.event_entity_id==id&&c.npc_id==spec.model&&c.npc_param_id==spec.npc)?;
            if chr.modules.data.hp<=0||chr.chr_flags1c5.death_flag() {return None;}
            Some((enemies::bar_rank(spec),enemies::bar_text(spec)?,handle))
        }).collect()
    }
    pub fn retire(&self) {
        let _=set_flag(self.combat,false);
        for &id in &self.ids {if let Ok((request,_))=controls(id){let _=set_flag(request,false);}}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guard_ids_and_controls_are_separate_from_battles_and_scarabs() {
        let mut flags=std::collections::HashSet::new();
        for act in 1..=3 {for slot in 0..300 {
            let original=48000000+act*10000+slot;
            let id=entity(original).unwrap();let (request,ready)=controls(id).unwrap();
            assert!(flags.insert(request));assert!(flags.insert(ready));
            assert!(!(45007000..45010000).contains(&request));
            assert!(matches!(ready/1000,45002));
            for (flag,_) in positions(id,11).unwrap(){assert!(flags.insert(flag));assert!(matches!(flag/1000,45012|45013|45022|45023));}
            assert_ne!(id,original);
        }}
        for id in [0,48040000,48010300]{assert!(entity(id).is_err());}
        assert!(positions(51010000,12).is_err());
    }
    #[test]
    fn only_an_engaged_merchant_owns_the_shared_combat_flag() {
        let mut hunter=Guards::merchant().unwrap();
        assert!(!hunter.map_combat_active());
        hunter.active=true;assert!(hunter.map_combat_active());
        let mut guards=Guards::new(hunter.specs.clone()).unwrap();
        guards.active=true;assert!(!guards.map_combat_active(),"question-room guards use their own combat flag");
    }
    #[test]
    fn merchant_hunter_has_a_boss_bar_name() {
        let hunter=Guards::merchant().unwrap();
        let spec=hunter.specs[0];
        assert_eq!(enemies::bar_rank(&spec),0,"shown as a boss bar");
        let name=enemies::bar_text(&spec).unwrap();
        assert!((enemies::BOSS_NAME_FIRST..enemies::BOSS_NAME_FIRST+enemies::boss_name_count() as i32).contains(&name),"inside the tower's boss name range");
        assert!(!hunter.active,"no bar before the countdown ends");
    }
    #[test]
    fn guards_cannot_fight_before_both_clients_bind_and_countdown_finishes() {
        assert!(!engaged(false,Duration::from_secs(20)));
        assert!(!engaged(true,Duration::from_millis(2999)));
        assert!(engaged(true,Duration::from_secs(3)));
    }
    #[test]
    fn event_rosters_for_all_acts_have_unique_guard_slots_in_the_event_map() {
        for act in 1..=3 {for seed in 0..256 {for layer in 0..12 {
            for altar in [false,true] {
                let roster=enemies::event_roster_in(seed,17,layer,act,altar,true);
                assert!(roster.iter().all(|e|!e.retired));
                let guards=Guards::new(roster).unwrap();
                assert_eq!(guards.ids.iter().collect::<std::collections::HashSet<_>>().len(),guards.ids.len());
                assert!(guards.ids.iter().all(|&id|controls(id).is_ok()));
                assert!(!guards.ready());assert!(!guards.active);
            }
        }}}
    }
    #[test]
    fn mimic_guard_uses_dedicated_entity_and_flags() {
        assert_eq!(controls(MIMIC_ENTITY).unwrap(),(MIMIC_REQUEST,MIMIC_READY));
        let spec=enemies::Enemy{
            name:"宝箱怪·ERTE",model:8510,npc:987008510,think:987008510,act:2,kind:erdtree_tower::NodeKind::Elite,
            bar:0,retired:false,dlc:false,solo:false,appended:true,extended:true,
        };
        let guards=Guards::mimic(spec,2).unwrap();
        assert!(guards.is_mimic());
        assert_eq!(guards.ids,vec![MIMIC_ENTITY]);
        assert_eq!(guards.mimic_slot,Some(2));
        assert!(!guards.ready());
        assert!(!guards.active);
    }
}
