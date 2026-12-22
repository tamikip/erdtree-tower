from pathlib import Path
import sys,shutil
here=Path(__file__).resolve().parent
tree,pack=sys.argv[1:]
src=Path(tree)/'native/src'
parts=pack.split('-')
rows=[l for l in (here/'actors.tsv').read_text(encoding='utf8').splitlines() if l.split('|')[0] in parts]
if not rows: raise ValueError(pack)
(src/'roster.tsv').write_text('\n'.join(rows)+'\n',encoding='utf8',newline='\n')
shutil.copyfile(here/'roster.rs',src/'roster.rs')
def patch(file,pairs):
    path=src/file
    data=path.read_text(encoding='utf8')
    for old,new in pairs:
        if data.count(old)!=1:raise ValueError((file,old,data.count(old)))
        data=data.replace(old,new)
    path.write_text(data,encoding='utf8',newline='\n')
patch('enemies.rs',[
 ('pub const ERTE_NAME_FIRST', 'include!("roster.rs");\npub const ERTE_NAME_FIRST'),
 ('&&ERTE.iter().any(|e|ERTE_NAME_FIRST+e.model==id)','&&(ERTE.iter().any(|e|ERTE_NAME_FIRST+e.model==id)||ROSTER.iter().any(|x|ERTE_NAME_FIRST+x.spec.model==id))'),
 ('if ERTE.iter().any(|e|e.npc==spec.npc','if roster_extra(spec).is_some()||ERTE.iter().any(|e|e.npc==spec.npc'),
 ('    ORDINARY_STRONG_MODELS.contains','    if let Some(x)=roster_extra(e){return x.tier=="strong";}\n    ORDINARY_STRONG_MODELS.contains'),
 ('        e\n    })\n}\npub fn elite_combatant','        e\n    }).chain(ROSTER.iter().filter(|x|matches!(x.tier,"weak"|"strong"|"elite")).map(|x|x.spec))\n}\npub fn elite_combatant'),
 ('    match (spec.model,spec.npc,slot) {','    if spec.npc==988008500&&slot==0{return Some(48040720);}\n    if let Some(x)=roster_extra(spec){return (slot==0&&x.slot!=0).then_some(48040000+x.slot);}\n    match (spec.model,spec.npc,slot) {'),
 ('    options\n}\nconst ERTE_OPTION_BASE','''    if kind==NodeKind::Boss&&(!party||extended_flags_ready()){
        options.extend(ROSTER.iter().enumerate().filter(|(_,x)|x.tier=="boss"&&x.spec.act==act).map(|(i,_)|vec![ROSTER_OPTION+i]));
    }
    options
}
const ERTE_OPTION_BASE'''),
 ('fn erte_extra_ready()->bool {','fn erte_extra_ready()->bool {\n    if !ROSTER.iter().any(|x|x.pack=="erte"){return false;}'),
 ('    if chosen.len()==1&&chosen[0]>=ERTE_OPTION_BASE {','    if chosen.len()==1&&chosen[0]>=ROSTER_OPTION {return vec![ROSTER[chosen[0]-ROSTER_OPTION].spec];}\n    if chosen.len()==1&&chosen[0]>=ERTE_OPTION_BASE {'),
 ('    result\n}\npub fn party_only_group','    result.extend(roster_tests());\n    result\n}\npub fn party_only_group'),
])
patch('debug_menu.rs',[
 ('"Boss","ERTE"','"Boss","拓展怪物"'),
 ('搜索怪物名称或 NPC 编号','搜索怪物名称、模型或 NPC 编号'),
 ('                ui.text_colored(GOLD,crate::i18n::t("ERTE 单机测试 · 每次生成一只"));','''                ui.text_colored(GOLD,crate::i18n::t("拓展怪物 · 每次生成一只"));
                for x in crate::enemies::ROSTER.iter() {
                    let e=&x.spec;
                    if self.enemy_act!=0&&self.enemy_act!=usize::from(e.act){continue;}
                    let origin=if x.pack=="erte"{"ERTE"}else{"法魂"};
                    let query=filter.trim().to_ascii_lowercase();
                    if !format!("{} {} c{} {} {} {}",origin,x.pack,e.model,e.npc,e.name,x.en).to_ascii_lowercase().contains(&query){continue;}
                    let tier=match x.tier{"debug"=>"仅调试","trial"=>"首领试战","phase"=>"后阶段","add"=>"随从",_=>TIERS[crate::enemies::debug_tier(e)]};
                    let name=if erdtree_tower::localization::english(){x.en}else{e.name};
                    if ui.selectable(format!("{origin} · c{}  {name}  ·  {tier}##roster-{}",e.model,e.model)){clear_roster();set_roster(vec![*e]);}
                }
                ui.text_colored(GOLD,crate::i18n::t("ERTE 单机测试 · 每次生成一只"));'''),
 ('let kind=crate::enemies::debug_tier(&enemy);','if self.enemy_tier==0&&!filter.is_empty()&&crate::enemies::roster_extra(&enemy).is_some(){continue;}\n                let kind=crate::enemies::debug_tier(&enemy);')
])
patch('enemies.rs',[
 ('let reachable:std::collections::HashSet<_>=extended.iter().filter(|e|!e.retired).map(|e|e.npc).collect();','''let reachable:std::collections::HashSet<_>=extended.iter().filter(|e|!e.retired).map(|e|e.npc)
            .chain(ROSTER.iter().filter(|x|matches!(x.tier,"weak"|"strong"|"elite")&&selectable(&x.spec,party)).map(|x|x.spec.npc)).collect();'''),
 ('let entries=codex_bosses(dlc);','for x in ROSTER.iter().filter(|x|x.tier=="boss"&&(dlc||!x.spec.dlc)){counts[x.spec.act as usize-1]+=1;}\n            let entries=codex_bosses(dlc);'),
 ('let found=(0..expected.len()).map(|n|{','''let expected=expected.into_iter().chain(ROSTER.iter().filter(|x|x.tier=="boss"&&x.spec.act==i as u8+1&&(dlc||!x.spec.dlc)).map(|x|-x.spec.model)).collect::<std::collections::BTreeSet<_>>();
            let found=(0..expected.len()).map(|n|{'''),
 ('171}else{boss_index(&group[0])}', '171}else if roster_extra(&group[0]).is_some(){-group[0].model}else{boss_index(&group[0])}'),
 ('assert!(POOLS.iter().any(|e|e.act==1&&e.kind==NodeKind::Elite&&e.npc==enemy.npc&&e.name==enemy.name));','assert!(POOLS.iter().chain(ROSTER.iter().filter(|x|x.tier=="elite").map(|x|&x.spec)).any(|e|e.act==1&&e.kind==NodeKind::Elite&&e.npc==enemy.npc&&e.name==enemy.name));'),
 ('assert_eq!(pick.npc/10000, 90000 + pick.model,"pool rows come from the model\\\'s own parameter rows");'.replace("\\'","'"),'''if roster_extra(pick).is_some(){assert_eq!(pick.npc,987000000+pick.model);}else{assert_eq!(pick.npc/10000,90000+pick.model);}'''),
 ('preview_text(PREVIEW_NAMES.iter().position(|n|*n==name).expect("Preview enemy missing"),count)','ROSTER.iter().find(|x|x.spec.name==name).map(|x|bar_text(&x.spec).unwrap()).unwrap_or_else(||preview_text(PREVIEW_NAMES.iter().position(|n|*n==name).expect("Preview enemy missing"),count))'),
 ('let name=crate::i18n::t(name);','let name=if erdtree_tower::localization::english(){ROSTER.iter().find(|x|x.spec.name==name).map(|x|x.en.to_owned()).unwrap_or_else(||crate::i18n::t(name))}else{crate::i18n::t(name)};'),
])
patch('enemies.rs',[('[(false,[12,7,8]),(true,[13,10,16])]','[(false,[10,7,8]),(true,[10,11,16])]')])
patch('enemies.rs',[
 ('EXTENDED_SLOTS:u32=700','EXTENDED_SLOTS:u32=750'),
 ('_=>45029400+(e-600)*4','600..700=>45029400+(e-600)*4,_=>45027700+(e-700)*4'),
 ('else{(45029200+e-600,45029300+e-600)}','else if e<700{(45029200+e-600,45029300+e-600)}else{(45027600+e-700,45027650+e-700)}'),
 ('if party()||!party_only_group(&group){return group;}','if party()||!party_only_group(&group){return expand(group);}'),
 ('{roster_in(kind,seed,ordinal,layer,act,party())}', '{expand(roster_in(kind,seed,ordinal,layer,act,party()))}'),
 ('pub fn bar_text(spec:&Enemy)->Option<i32> {','pub fn bar_text(spec:&Enemy)->Option<i32> {\n    if spec.npc==988008500{return Some(ERTE_NAME_FIRST+8500);}')
])
patch('boss_phases.rs',[
 ('    match spec.model {','''    if let Some(enemy)=crate::enemies::next_form(spec){
        return Stage::Phase1{bar_fmg:None,remove_sp:0,apply_sp:0,
            next:PhaseSpec{enemy,bar_fmg:None,remove_sp:0,apply_sp:0}};
    }
    match spec.model {'''),
 ('    pub fn poll(&mut self, defeated:', '''    pub fn threshold(&self,hp:i32,max:i32)->bool {
        matches!(self,Self::Phase1{next,..} if next.enemy.npc==987004391)&&hp>0&&max>0&&i64::from(hp)*100<=i64::from(max)
    }
    pub fn poll(&mut self, defeated:''')
])
patch('../../src/party_game.rs',[
 ('    FrostShackles{epoch:u64,remaining:Vec<(u8,u16)>},','    FrostShackles{epoch:u64,remaining:Vec<(u8,u16)>},\n    RosterStage{epoch:u64,model:i32},')
])
patch('party.rs',[
 ('|Order::FrostShackles{..}|Order::ChariotPose','|Order::FrostShackles{..}|Order::RosterStage{..}|Order::ChariotPose'),
 ('    frost_sent:Option<Instant>,','    frost_sent:Option<Instant>,\n    pub roster_stage:Option<i32>,roster_sent:Option<Instant>,'),
 ('    pub fn frost_shackles(&mut self,','''    pub fn roster_stage(&mut self,model:i32){
        if !self.host()||self.victory||self.defeated||!self.fighting{return;}
        if self.event.roster_stage==Some(model)&&self.event.roster_sent.is_some_and(|t|t.elapsed()<Duration::from_secs(1)){return;}
        if self.send(Send::Broadcast(Order::RosterStage{epoch:self.epoch,model})).is_ok(){
            self.event.roster_stage=Some(model);self.event.roster_sent=Some(Instant::now());
        }
    }
    pub fn frost_shackles(&mut self,'''),
 ('        if let Order::FrostShackles{epoch,remaining}=order {','''        if let Order::RosterStage{epoch,model}=order {
            if !self.host()&&*epoch==self.epoch&&!self.victory&&!self.defeated{self.event.roster_stage=Some(*model);}
            return Ok(false);
        }
        if let Order::FrostShackles{epoch,remaining}=order {'''),
 ('    fn frost_shackles_sync_without_local_ownership_and_clear_on_new_room() {','''    fn roster_stage_ignores_stale_epochs(){
        use super::*;
        let (mut guest,_,_)=test_link(2);let epoch=guest.epoch;
        guest.accept(&Order::RosterStage{epoch:epoch+1,model:7900}).unwrap();
        assert!(guest.event.roster_stage.is_none());
        guest.accept(&Order::RosterStage{epoch,model:7900}).unwrap();
        assert_eq!(guest.event.roster_stage,Some(7900));
    }
    #[test]
    fn frost_shackles_sync_without_local_ownership_and_clear_on_new_room() {''')
])
patch('runtime.rs',[
 ('    let description = roster.iter().map(|e| e.name)', '''    if !state.bout.active(){roster=super::enemies::expand(roster);}
    let description = roster.iter().map(|e| e.name)'''),
 ('    let roles:Vec<_>=pending.foes.iter().map(|f|super::enemies::role(&f.spec)).collect();','''    let roles:Vec<_>=pending.foes.iter().map(|f|super::enemies::role(&f.spec)).collect();
    let linked=count>1&&super::enemies::adds_at(&pending.foes[0].spec).is_some()
        &&super::enemies::expand(vec![pending.foes[0].spec]).iter().copied().eq(pending.foes.iter().map(|f|f.spec));
    let release=linked&&(pending.foes[1].requested.is_some()||pending.foes[1].fight.handle().is_some()
        ||pending.foes[0].fight.handle().and_then(|h|world.chr_ins_by_handle(&h)).is_some_and(|c|
            super::enemies::wave_ready(&pending.foes[0].spec,c.modules.data.hp,c.modules.data.max_hp)));'''),
 ('let eligible=erdtree_tower::encounter::may_spawn_group(pending.all_at_once,pending.networked,monster_node,held,&roles,i,&outcomes);','''let eligible=if linked{i==0||release}else{erdtree_tower::encounter::may_spawn_group(pending.all_at_once,pending.networked,monster_node,held,&roles,i,&outcomes)};'''),
 ('        match foe.phase.poll(outcome == Outcome::Victory, enemy_pos, Instant::now()) {','''        let threshold=observation==Observation::Alive&&enemy.is_some_and(|c|foe.phase.threshold(c.modules.data.hp,c.modules.data.max_hp));
        match foe.phase.poll(outcome == Outcome::Victory||threshold, enemy_pos, Instant::now()) {'''),
 ('        outcomes.push(outcome);\n    }\n    if !pending.networked','''        if linked&&i==0&&outcome==Outcome::Victory {
            for (j,other) in pending.foes.iter().enumerate().skip(1) {
                if let Some(ids)=&map_ids{let _=super::enemies::request_map_entity(ids[j],false);}
                if let Some(c)=other.fight.handle().and_then(|h|world.chr_ins_by_handle_mut(&h))
                    &&other.entity_address==Some(std::ptr::from_ref(c) as usize){c.debug_flags.set_character_disabled(true);}
                if !pending.networked&&other.requested.is_some()&&world.debug_chr_creator.spawn&&world.debug_chr_creator.init_data.npc_param_id==other.spec.npc{
                    world.debug_chr_creator.spawn=false;world.debug_chr_creator.last_created_chr=None;
                }
            }
            return (Outcome::Victory,bound.then_some((0,max_hp)),bound);
        }
        outcomes.push(outcome);
    }
    if !pending.networked'''),
 ('    let node=if let Phase::Combat{id}=pending.next_run.phase {Some(id)}else{None};','''    let stage=pending.foes.first().and_then(|lead|{
        let next=super::enemies::roster_extra(&lead.spec).is_some_and(|x|x.tier=="phase");
        let adds=super::enemies::adds_at(&lead.spec).is_some()&&pending.foes.get(1).is_some_and(|f|f.requested.is_some()||f.fight.handle().is_some());
        (next||adds).then_some(lead.spec.model)
    });
    if let Some(model)=stage&&let Some(link)=state.party.as_mut(){link.roster_stage(model);}
    let pending=state.pending.as_mut().unwrap();
    let node=if let Phase::Combat{id}=pending.next_run.phase {Some(id)}else{None};'''),
 ('                let roster=super::enemies::node_roster(run,id);\n                let ids=super::enemies::map_entities(&roster)?;', '''                let original=super::enemies::node_roster(run,id);
                let roster=super::enemies::replica(original.clone(),link.event.roster_stage);
                if original!=roster{
                    for id in super::enemies::map_entities(&original)?{super::enemies::request_map_entity(id,false)?;}
                }
                let ids=super::enemies::map_entities(&roster)?;'''),
 ('let held=member_held(&mut state.member_spawn_gaps,(link.config.session,link.epoch,run.act,id),world,run,id,&roster,&ids);','''let mut held=member_held(&mut state.member_spawn_gaps,(link.config.session,link.epoch,run.act,id),world,run,id,&roster,&ids);
                if roster.len()>1&&super::enemies::adds_at(&roster[0]).is_some(){
                    held[1..].fill(link.event.roster_stage!=Some(roster[0].model));
                }'''),
 ('                let roster=super::enemies::node_roster(run,id);\n                let ids=super::enemies::map_entities(&roster).unwrap_or_default();','''                let roster=super::enemies::replica(super::enemies::node_roster(run,id),state.party.as_ref().and_then(|p|p.event.roster_stage));
                let ids=super::enemies::map_entities(&roster).unwrap_or_default();'''),
 ('    let roster=super::enemies::node_roster(run,id);\n    let handles:','    let roster=super::enemies::replica(super::enemies::node_roster(run,id),state.party.as_ref().and_then(|p|p.event.roster_stage));\n    let handles:'),
 ('    let roster=super::enemies::node_roster(run,id);\n    let Ok(ids)=','    let roster=super::enemies::replica(super::enemies::node_roster(run,id),state.party.as_ref().and_then(|p|p.event.roster_stage));\n    let Ok(ids)='),
 ('super::enemies::map_entities(&super::enemies::node_roster(run,id))?', 'super::enemies::encounter_ids(&super::enemies::node_roster(run,id))?'),
 ('if let Ok(ids)=super::enemies::map_entities(&super::enemies::node_roster(run,id)) {','if let Ok(ids)=super::enemies::encounter_ids(&super::enemies::node_roster(run,id)) {')
])
patch('enemies.rs',[
 ('ROSTER.iter().find(|x|x.spec.name==name).map(|x|bar_text(&x.spec).unwrap())','ROSTER.iter().find(|x|x.spec.name==name||x.spec.model==8500&&name=="深渊监视者·援军").map(|x|bar_text(&x.spec).unwrap())'),
 ('            assert!(roles.iter().all(|r|*r==Role::Boss));','''            if adds_at(&group[0]).is_some(){
                assert_eq!(roles[0],Role::Boss);
                assert!(roles.len()>1&&roles[1..].iter().all(|r|*r==Role::Weak));
                assert_eq!(expand(vec![group[0]]),group);
                continue;
            }
            assert!(roles.iter().all(|r|*r==Role::Boss));''')
])
patch('enemies.rs',[
 ('if let Some(x)=roster_extra(e){return x.tier=="strong";}', 'if let Some(x)=roster_extra(e){return matches!(x.tier,"strong"|"variant");}'),
 ('let mut entries:Vec<_>=field_pool().collect();','let mut entries:Vec<_>=field_pool().chain(ROSTER.iter().filter(|x|x.tier=="variant").map(|x|x.spec)).collect();'),
 ('matches!(x.tier,"weak"|"strong"|"elite")&&selectable','matches!(x.tier,"weak"|"strong"|"elite"|"variant")&&selectable'),
 ('    select(field_pool().filter(|e|e.act==act&&e.kind==NodeKind::Elite&&ordinary_strong(e)).chain(pests).collect(),seed,ordinal,party)','''    let pool:Vec<_>=field_pool().filter(|e|e.act==act&&e.kind==NodeKind::Elite&&ordinary_strong(e)).chain(pests).collect();
    let size=pool.iter().filter(|e|selectable(e,party)).count();
    strong_variant(select(pool,seed,ordinal,party),seed,ordinal/size)''')
])
patch('debug_menu.rs',[('"trial"=>"首领试战","phase"','"trial"=>"首领试战","variant"=>"强敌变体","phase"')])
patch('enemies.rs',[
 ('EXTENDED_SLOTS:u32=750','EXTENDED_SLOTS:u32=758'),
 ('_=>45027700+(e-700)*4','700..750=>45027700+(e-700)*4,_=>45027916+(e-750)*4'),
 ('else{(45027600+e-700,45027650+e-700)}','else if e<750{(45027600+e-700,45027650+e-700)}else{(45027900+e-750,45027908+e-750)}')
])
