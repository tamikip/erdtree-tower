// 将负重和三项上限固定在第一行，避免按负重更新「致命舞步」时反复摘掉负重加成。
use std::sync::Mutex;
use eldenring::cs::{ChrIns, ChrInsExt, SoloParamRepository, SpEffectParam};
use fromsoftware_shared::FromStatic;
use erdtree_tower::inscription::{Modifiers,Fx,SpiritBonus,FIRST_SPIRIT_TRAIT,TRAITS_PER_CLASS};
use erdtree_tower::{Class, Run, inscription::{Inscriptions,Trigger}};
use std::time::{Duration,Instant};

pub const SLOTS: [i32; 2] = [9670150, 9670151];
const SPIRIT_FIRST:i32=9670160;

fn write_spirit_row(row:&mut eldenring::param::SP_EFFECT_PARAM_ST,bonus:SpiritBonus) {
    use SpiritBonus::*;
    let rate=|v:u8|f32::from(v)/100.0;
    let attack=if let Attack(v)=bonus {1.0+rate(v)}else{1.0};
    let physical=match bonus {PhysicalGuard(v)|Guard(v)=>1.0-rate(v),_=>1.0};
    let elemental=match bonus {ElementGuard(v)|Guard(v)=>1.0-rate(v),_=>1.0};
    row.set_physics_attack_power_rate(attack);
    row.set_magic_attack_power_rate(attack);
    row.set_fire_attack_power_rate(attack);
    row.set_thunder_attack_power_rate(attack);
    row.set_dark_attack_power_rate(attack);
    row.set_slash_damage_cut_rate(physical);
    row.set_blow_damage_cut_rate(physical);
    row.set_thrust_damage_cut_rate(physical);
    row.set_neutral_damage_cut_rate(physical);
    row.set_magic_damage_cut_rate(elemental);
    row.set_fire_damage_cut_rate(elemental);
    row.set_thunder_damage_cut_rate(elemental);
    row.set_dark_damage_cut_rate(elemental);
    match bonus {
        Break(v)=>row.set_sa_attack_power_rate(1.0+rate(v)),
        Poise(v)=>row.set_toughness_damage_cut_rate(1.0-rate(v)),
        Regen(v)=>{
            row.set_motion_interval(1.0);
            row.set_change_hp_rate(-f32::from(v)/10.0);
        }
        _=>{}
    }
}

// 联机各端都要先初始化全部参数，远端骨灰使用同一组编号。
pub fn prepare_spirit_rows()->bool {
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else {return false;};
    let Some(first)=params.get::<SpEffectParam>(SPIRIT_FIRST as u32) else {return false;};
    if eq_f(first.physics_attack_power_rate(),1.03) {return true;}
    for i in (0..TRAITS_PER_CLASS).rev() {
        let Some(t)=erdtree_tower::inscription::trait_by_id(FIRST_SPIRIT_TRAIT+i as u8) else {return false;};
        let [Fx::Spirit(bonus)]=t.fx else {return false;};
        let Some(row)=params.get_mut::<SpEffectParam>(SPIRIT_FIRST as u32+i as u32) else {return false;};
        write_spirit_row(row,*bonus);
    }
    true
}

pub fn sync_spirits(world:&mut eldenring::cs::WorldChrMan,wanted:u16) {
    super::charms::prism::traits(wanted);
    let handles=super::spirits::local_living_handles(world);
    for handle in handles {
        let Some(chr)=world.chr_ins_by_handle_mut(&handle) else {continue;};
        let mut present=0u16;
        for entry in chr.special_effect.entries() {
            if (SPIRIT_FIRST..SPIRIT_FIRST+TRAITS_PER_CLASS as i32).contains(&entry.param_id) {
                present|=1<<(entry.param_id-SPIRIT_FIRST);
            }
        }
        let mut changed=present^wanted;
        while changed!=0 {
            let i=changed.trailing_zeros() as u8;
            changed&=changed-1;
            let id=SPIRIT_FIRST+i32::from(i);
            if present&(1<<i)!=0 {chr.remove_speffect(id);}
            else {chr.apply_speffect(id,false);}
        }
    }
}

static ACTIVE: Mutex<(Modifiers,Option<Inscriptions>)> = Mutex::new((Modifiers::NEUTRAL,None));

/// 刷新当前角色的局外铭刻缓存（进入角色、开局或档案修改铭刻后调用）
pub fn refresh(owner: (u32, i32)) -> Modifiers {
    let inscription=super::legacy::load(owner).inscriptions;
    let m=inscription.modifiers();
    if let Ok(mut guard) = ACTIVE.lock() {
        *guard = (m,Some(inscription));
    }
    m
}

pub fn current() -> Modifiers {
    ACTIVE.lock().map(|g| g.0).unwrap_or_default()
}

/// 商店折扣（结合苦难律法涨价后按百分比打折）
pub fn apply_shop_discount(price: i32) -> i32 {
    let pct = current().shop_discount_percent;
    if price <= 0 || pct == 0 {
        return price;
    }
    ((i64::from(price) * i64::from(100 - pct.min(25))) / 100).max(1) as i32
}

fn eq_f(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn matches_row(row: &eldenring::param::SP_EFFECT_PARAM_ST, m: &Modifiers) -> bool {
    eq_f(row.max_hp_rate(), m.max_hp_rate)
        && eq_f(row.max_mp_rate(), m.max_mp_rate)
        && eq_f(row.max_stamina_rate(), m.max_stamina_rate)
        && eq_f(row.equip_weight_change_rate(), m.equip_weight_rate)
        && row.stamina_recover_change_speed() == m.stamina_recover
        && eq_f(row.guard_stamina_cut_rate(), m.guard_stamina_rate)
        && eq_f(row.toughness_damage_cut_rate(), m.toughness_cut_rate)
        && eq_f(row.physics_attack_rate(), m.phys_attack_rate)
        && eq_f(row.magic_attack_rate(), m.magic_attack_rate)
        && eq_f(row.fire_attack_rate(), m.elem_attack_rate)
        && eq_f(row.sa_attack_power_rate(), m.stamina_attack_rate)
        && eq_f(row.slash_damage_cut_rate(), m.phys_taken_rate)
        && eq_f(row.magic_damage_cut_rate(), m.elem_taken_rate)
        && eq_f(row.change_hp_estus_flask_correct_rate(), m.flask_heal_rate)
        && eq_f(row.change_mp_estus_flask_correct_rate(), m.fp_flask_rate)
        && eq_f(row.consume_stamina_rate(), m.stamina_cost_rate)
        && eq_f(row.arts_consumption_rate(), m.arts_cost_rate)
        && eq_f(row.magic_consumption_rate(), m.spell_cost_rate)
        && eq_f(row.miracle_consumption_rate(), m.spell_cost_rate * m.prayer_cost_rate)
        && row.change_poison_resist_point() == m.resist_point
        && eq_f(row.have_soul_rate(), m.rune_gain_rate)
}

fn write_row(row: &mut eldenring::param::SP_EFFECT_PARAM_ST, m: &Modifiers) {
    row.set_max_hp_rate(m.max_hp_rate);
    row.set_max_mp_rate(m.max_mp_rate);
    row.set_max_stamina_rate(m.max_stamina_rate);
    row.set_equip_weight_change_rate(m.equip_weight_rate);
    row.set_stamina_recover_change_speed(m.stamina_recover);
    row.set_guard_stamina_cut_rate(m.guard_stamina_rate);
    row.set_toughness_damage_cut_rate(m.toughness_cut_rate);
    row.set_physics_attack_rate(m.phys_attack_rate);
    row.set_magic_attack_rate(m.magic_attack_rate);
    row.set_fire_attack_rate(m.elem_attack_rate);
    row.set_thunder_attack_rate(m.elem_attack_rate);
    row.set_dark_attack_rate(m.elem_attack_rate);
    row.set_sa_attack_power_rate(m.stamina_attack_rate);
    row.set_slash_damage_cut_rate(m.phys_taken_rate);
    row.set_blow_damage_cut_rate(m.phys_taken_rate);
    row.set_thrust_damage_cut_rate(m.phys_taken_rate);
    row.set_neutral_damage_cut_rate(m.phys_taken_rate);
    row.set_magic_damage_cut_rate(m.elem_taken_rate);
    row.set_fire_damage_cut_rate(m.elem_taken_rate);
    row.set_thunder_damage_cut_rate(m.elem_taken_rate);
    row.set_dark_damage_cut_rate(m.elem_taken_rate);
    row.set_hp_recover_rate(1.0);
    row.set_change_hp_estus_flask_correct_rate(m.flask_heal_rate);
    row.set_change_mp_estus_flask_correct_rate(m.fp_flask_rate);
    row.set_consume_stamina_rate(m.stamina_cost_rate);
    row.set_arts_consumption_rate(m.arts_cost_rate);
    row.set_magic_consumption_rate(m.spell_cost_rate);
    row.set_miracle_consumption_rate(m.spell_cost_rate * m.prayer_cost_rate);
    row.set_change_poison_resist_point(m.resist_point);
    row.set_change_disease_resist_point(m.resist_point);
    row.set_change_blood_resist_point(m.resist_point);
    row.set_change_curse_resist_point(m.resist_point);
    row.set_change_freeze_resist_point(m.resist_point);
    row.set_change_sleep_resist_point(m.resist_point);
    row.set_change_madness_resist_point(m.resist_point);
    row.set_have_soul_rate(m.rune_gain_rate);
}

#[derive(Default)]
pub struct Windows {
    key: Option<(u64,Class,i32,usize)>,
    last: Option<Sample>,
    timers: [Option<Instant>; 3],
    paid_prayer: Option<(u32,Instant)>,
    repeating: bool,
}

#[derive(Default,Clone,Copy)]
struct Sample {
    health_low: bool, stamina_low: bool, fp: i32, max_fp: i32,
    guarding: bool, blocked: bool, counter: bool, heavy: bool, two_handed: bool,
    charging: bool, jumping: bool, dodge: bool, critical: bool, skill: bool,
    sorcery: bool, prayer: bool, layers: u32, cap: u32,
    prayer_id: u32, cast_input: bool,
    groups: usize, bow: bool, eyes: u8, slide: bool, staged: bool,
    fool_possess: bool, fool_boss: bool, fool_veil: bool, fool_phantom: bool, fool_swap: bool,
}

fn sample(world:&eldenring::cs::WorldChrMan,player:&eldenring::cs::PlayerIns,run:&Run)->Sample {
    use super::{armor_mechanics as armor,dark_mechanics as dark};
    let chr=&player.chr_ins;
    let data=&chr.modules.data;
    let input=&chr.modules.action_request.action_requests;
    let anim=armor::current_anim(chr);
    let mut s=Sample {health_low:data.hp.saturating_mul(2)<data.max_hp,
        stamina_low:data.stamina.saturating_mul(2)<data.max_stamina,
        fp:data.fp,max_fp:data.max_fp,..Default::default()};
    match run.class {
        Class::Vagabond=>{
            s.guarding=input.guard();
            s.blocked=armor::is_guard_hit_anim(anim)||chr.special_effect.entries().any(|e|e.param_id==174);
            s.counter=armor::is_guard_counter_anim(anim);
        }
        Class::Hero=>{
            s.heavy=dark::is_heavy_charge_anim(anim)||(input.r2()&&dark::is_attack_anim(anim));
            s.two_handed=dark::grip_two_handed(player)==Some(true);
            s.charging=chr.special_effect.entries().any(|e|e.param_id==armor::CHARGE_EFFECT)
                ||(input.r2()&&dark::is_heavy_charge_anim(anim));
            s.jumping=armor::is_jump_attack_anim(anim);
        }
        Class::Samurai=>{
            s.dodge=dark::vanilla_dodging()||input.rolling()||input.backstep();
            s.critical=chr.modules.action_flag.action_modifiers_flags.invincible_during_throw_attacker();
            s.skill=armor::is_skill_anim(anim)||input.l2();
        }
        Class::Astrologer|Class::Prophet=>{
            if run.class==Class::Astrologer {(s.layers,s.cap)=super::starsurge::layers_and_cap();}
            s.cast_input=input.magic_r()||input.magic_l()||input.magic_r2()||input.magic_l2();
            if armor::is_spell_anim(anim)||s.cast_input {
                let magic=&unsafe{player.player_game_data.as_ref()}.equipment.equip_magic_data;
                if let Ok(slot)=usize::try_from(magic.selected_slot)
                    &&let Some(entry)=magic.entries.get(slot).filter(|e|e.param_id>0) {
                    let id=entry.param_id;
                    s.sorcery=super::starsurge::sorcery(id).is_some();
                    let base=erdtree_tower::spell_affixes::base(0x40000000|id as u32);
                    s.prayer=!s.sorcery&&(erdtree_tower::rewards::lookup(base)
                        .is_some_and(|i|i.kind==erdtree_tower::rewards::ItemKind::Incantation)
                        ||matches!(base&0x0fffffff,6000..=7999|2006000..=2007999));
                    if s.prayer {s.prayer_id=base;}
                }
            }
        }
        Class::Confessor=>s.groups=super::spirits::local_living_group_count(world)+usize::from(super::charms::prism::active()),
        Class::DeadEye=>{
            s.bow=dark::is_bow_anim(anim);
            s.eyes=super::deadeye::eyes(Some(run));
            s.slide=super::deadeye::sliding();
            s.staged=super::deadeye::stage_shot_within(Duration::from_secs(3));
        }
        Class::Fool=>{
            s.fool_possess=super::possess::active();
            s.fool_boss=super::possess::is_boss_form_active();
            s.fool_veil=super::fool::veil_active();
            s.fool_phantom=super::fool::phantom_active();
            s.fool_swap=super::fool::recent_cycle(Duration::from_millis(600))
                ||super::possess::recent_swap_or_parry(Duration::from_millis(600));
        }
    }
    s
}

impl Windows {
    pub fn modifiers(&mut self,world:&eldenring::cs::WorldChrMan,run:Option<&Run>)->Modifiers {
        let Some((run,p))=run.zip(world.main_player.as_ref()).filter(|(run,p)|
            !run.extensions.disable_base_passive&&p.chr_ins.modules.data.hp>0&&!p.chr_ins.chr_flags1c5.death_flag())
        else{*self=Self::default();return current();};
        let key=(run.initial_seed.unwrap_or(run.seed),run.class,i32::from(p.current_block_id),p.as_ptr() as usize);
        if self.key!=Some(key){*self=Self{key:Some(key),..Default::default()};}
        let s=sample(world,p,run);
        let Ok(cache)=ACTIVE.lock() else{return Modifiers::NEUTRAL};
        let mut m=cache.0;
        if let Some(ins)=&cache.1{self.apply(ins,run.class,s,Instant::now(),&mut m);}
        m
    }

    fn apply(&mut self,ins:&Inscriptions,class:Class,s:Sample,now:Instant,m:&mut Modifiers) {
        use Trigger::*;
        let prev=self.last.replace(s).unwrap_or(Sample{groups:0,..s});
        let mut recent=|i:usize,event:bool,seconds:u64|{
            if event {self.timers[i]=Some(now+Duration::from_secs(seconds));}
            self.timers[i].is_some_and(|end|now<end)
        };
        let (a,b,c)=match class{
            Class::Vagabond=>(recent(0,s.blocked,3),recent(1,s.counter,3),false),
            Class::Hero=>(recent(0,s.charging,1),false,false),
            Class::Samurai=>(recent(0,s.dodge,2),recent(1,prev.critical&&!s.critical,10),false),
            Class::Astrologer=>(recent(0,s.sorcery,2),recent(1,s.layers>prev.layers,4),false),
            Class::Prophet=>{
                let paid=(s.prayer||prev.prayer&&!s.sorcery&&!s.cast_input)&&s.fp<prev.fp;
                let start=s.prayer&&(!prev.prayer||prev.prayer_id!=s.prayer_id||s.cast_input&&!prev.cast_input);
                if !s.prayer {self.repeating=false;}
                if s.sorcery {self.paid_prayer=None;}
                if start {
                    self.repeating=self.paid_prayer.is_some_and(|(id,end)|id==s.prayer_id&&now<end);
                    if !self.repeating {self.paid_prayer=None;}
                }
                // 先判定本次起手，再为下一次施法记录扣蓝。
                if paid {
                    let id=if s.prayer {s.prayer_id}else{prev.prayer_id};
                    self.paid_prayer=Some((id,now+Duration::from_secs(3)));
                }
                (recent(0,s.prayer,2),recent(1,paid,5),self.repeating)
            }
            Class::Confessor=>(recent(0,s.groups>prev.groups,6),recent(1,s.groups<prev.groups,6),false),
            Class::DeadEye=>(recent(0,s.bow,2),recent(1,s.slide,3),recent(2,s.eyes<prev.eyes,5)),
            Class::Fool=>(recent(0,s.fool_veil,3),recent(1,s.fool_swap,4),false),
        };
        ins.apply_traits(class,|trigger|match trigger{
            Guard=>s.guarding||s.blocked, Block=>a, Counter=>s.counter,
            LastGuard=>s.stamina_low&&(s.guarding||s.blocked), Riposte=>b&&!s.counter,
            TwoHeavy=>s.heavy&&s.two_handed, Charge=>a, BloodGrip=>s.health_low&&s.two_handed,
            JumpSmash=>s.jumping, BloodHeavy=>s.health_low&&s.heavy,
            Dodge=>s.dodge, Shadow=>a&&!s.dodge, Critical=>s.critical, AfterCrit=>b&&!s.critical,
            Draw=>a&&!s.dodge&&s.skill,
            Sorcery=>a, Orbit=>s.layers>=3, SwapStar=>b,
            LowStar=>s.sorcery&&s.fp.saturating_mul(2)<s.max_fp,
            FullStar=>s.cap>0&&s.layers.saturating_mul(2)>=s.cap,
            Prayer=>a, Vow=>b, RepeatPrayer=>c, LastPrayer=>s.prayer&&s.health_low,
            HighPrayer=>s.prayer&&s.max_fp>0&&s.fp as i64*10>=s.max_fp as i64*7,
            LowPrayer=>s.prayer&&s.fp as i64*10<s.max_fp as i64*3,
            SoloSpirit=>s.groups==1, Call=>s.groups>0&&a, Many=>s.groups>=2, Farewell=>s.groups>0&&b, Bond=>s.groups>0&&s.health_low,
            Bow=>a, EyeShot=>a&&s.eyes>=2, Slide=>b&&!s.slide, SpentEye=>c, Stage=>s.staged,
            FoolActive=>s.fool_possess||s.fool_phantom,
            FoolVeil=>a,
            FoolSwap=>b,
            FoolPhantom=>s.fool_phantom,
            FoolBoss=>s.fool_boss,
        },m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn break_increases_stance_damage_only() {
        let mut row: eldenring::param::SP_EFFECT_PARAM_ST=unsafe {std::mem::zeroed()};
        row.set_stamina_attack_rate(1.0);
        let m=Modifiers{stamina_attack_rate:1.12,..Modifiers::NEUTRAL};
        write_row(&mut row,&m);
        assert!(matches_row(&row,&m));
        assert_eq!((row.sa_attack_power_rate(),row.stamina_attack_rate()),(1.12,1.0));
        write_row(&mut row,&Modifiers::NEUTRAL);
        assert_eq!(row.sa_attack_power_rate(),1.0);
        assert!(!matches_row(&row,&m));
        write_spirit_row(&mut row,SpiritBonus::Break(8));
        assert_eq!((row.sa_attack_power_rate(),row.stamina_attack_rate()),(1.08,1.0));
    }
    fn equipped(ids:&[u8])->Inscriptions {
        Inscriptions{learned_traits:ids.to_vec(),equipped_traits:ids.to_vec(),..Default::default()}
    }
    #[test]
    fn spirit_effects_replace_the_template_attack_and_guard() {
        for t in erdtree_tower::inscription::traits_for_class(Class::Confessor) {
            let [Fx::Spirit(bonus)]=t.fx else {panic!("unexpected player effect")};
            let mut row:eldenring::param::SP_EFFECT_PARAM_ST=unsafe{std::mem::zeroed()};
            row.set_physics_attack_power_rate(1.30);
            row.set_magic_damage_cut_rate(0.80);
            row.set_slash_damage_cut_rate(0.80);
            write_spirit_row(&mut row,*bonus);
            let attack=match t.id {61=>1.03,64=>1.05,67=>1.06,70=>1.08,_=>1.0};
            let physical=match t.id {62=>0.97,68=>0.94,69=>0.95,72=>0.92,_=>1.0};
            let elemental=match t.id {65=>0.95,68=>0.94,69=>0.95,72=>0.92,_=>1.0};
            assert!(eq_f(row.physics_attack_power_rate(),attack)&&eq_f(row.dark_attack_power_rate(),attack));
            assert!(eq_f(row.slash_damage_cut_rate(),physical)&&eq_f(row.magic_damage_cut_rate(),elemental));
            let regen=match t.id {63=>-0.5,66=>-0.8,71=>-1.2,_=>0.0};
            assert!(eq_f(row.change_hp_rate(),regen));
            if regen!=0.0 {assert_eq!(row.motion_interval(),1.0);}
        }
    }
    #[test]
    fn summoner_traits_only_affect_owned_spirits_and_expire() {
        let mut windows=Windows::default();
        let start=Instant::now();
        let ins=equipped(&(61..=72).collect::<Vec<_>>());
        for (sec,groups,low,ids) in [
            (0,0,false,vec![]),(1,1,false,vec![61,62,63,65,67]),
            (7,1,true,vec![61,65,71,72]),(8,2,false,vec![62,63,64,67,69]),
            (15,1,false,vec![61,65,66,68,70]),(22,0,false,vec![]),
        ] {
            let mut m=Modifiers::NEUTRAL;
            windows.apply(&ins,Class::Confessor,Sample{groups,health_low:low,..Default::default()},start+Duration::from_secs(sec),&mut m);
            assert_eq!(m.spirit_traits,ids.iter().fold(0u16,|bits,id|bits|(1u16<<(id-61))));
            assert!(m.is_neutral());
        }
    }
    #[test]
    fn all_96_traits_have_a_live_condition_and_an_idle_state() {
        use erdtree_tower::inscription::TRAITS;
        let start=Instant::now();
        let idle=Sample{fp:100,max_fp:100,eyes:3,..Default::default()};
        let busy=Sample{health_low:true,stamina_low:true,fp:80,max_fp:100,guarding:true,
            blocked:true,counter:true,heavy:true,two_handed:true,charging:true,jumping:true,
            dodge:true,critical:true,skill:true,sorcery:true,prayer:true,prayer_id:6100,cast_input:false,layers:3,cap:6,
            groups:2,bow:true,eyes:2,slide:true,staged:true,
            fool_possess:true,fool_boss:true,fool_veil:true,fool_phantom:true,fool_swap:true};
        for t in &TRAITS {
            let mut w=Windows::default();
            let ins=equipped(&[t.id]);
            let mut fired=false;
            for (sec,s) in [(0,idle),(1,busy),(2,Sample{fp:20,groups:1,dodge:false,
                critical:false,counter:false,slide:false,cast_input:true,..busy}),(3,idle),(12,idle)] {
                let s=if t.class==Class::Prophet {Sample{sorcery:false,..s}}else{s};
                let mut m=Modifiers::NEUTRAL;
                w.apply(&ins,t.class,s,start+Duration::from_secs(sec),&mut m);
                if sec==0||sec==12 {assert_eq!(m,Modifiers::NEUTRAL,"{} at {sec}",t.name);}
                fired|=m!=Modifiers::NEUTRAL;
            }
            assert!(fired,"{} never triggered",t.name);
        }
    }
    #[test]
    fn after_crit_starts_on_release_and_refreshes() {
        let mut w=Windows::default();
        let start=Instant::now();
        for (ms,critical,active) in [(0,false,false),(100,true,false),(5100,false,true),
            (15099,false,true),(15100,false,false),(16000,true,false),(17000,false,true),
            (22000,true,false),(23000,false,true),(32999,false,true),(33000,false,false)] {
            let mut m=Modifiers::NEUTRAL;
            w.apply(&equipped(&[29,33]),Class::Samurai,Sample{critical,..Default::default()},
                start+Duration::from_millis(ms),&mut m);
            assert_eq!(m.stamina_recover,if active {3}else{0},"{ms}");
            assert!(eq_f(m.elem_taken_rate,if active {0.95}else{1.}));
            assert!(eq_f(m.phys_taken_rate,m.elem_taken_rate));
        }
    }

    #[test]
    fn recitation_needs_a_paid_cast_and_matching_followup() {
        let mut w=Windows::default();
        let start=Instant::now();
        let mut check=|ms,spell,fp,repeat|{
            let mut m=Modifiers::NEUTRAL;
            let s=Sample{fp,prayer:spell!=0,prayer_id:spell,..Default::default()};
            w.apply(&equipped(&[54]),Class::Prophet,s,start+Duration::from_millis(ms),&mut m);
            assert!(eq_f(m.prayer_cost_rate,if repeat{0.92}else{1.}),"{ms}");
            assert!(eq_f(m.spell_cost_rate,1.));
        };
        check(0,0,100,false);
        check(100,6100,100,false);
        check(200,0,100,false);
        check(300,6100,100,false);
        check(400,6100,90,false);
        check(500,0,90,false);
        check(600,6100,90,true);
        check(700,6100,80,true);
        check(800,6200,80,false);
        check(900,6200,70,false);
        check(1000,6100,70,false);
        check(1100,6100,60,false);
        check(1200,0,60,false);
        check(4100,6100,60,false);
    }

    #[test]
    fn block_window_expires_and_does_not_refresh_on_idle_frames() {
        let mut w=Windows::default();
        let start=Instant::now();
        for ms in [0,2999,3000] {
            let mut m=Modifiers::NEUTRAL;
            w.apply(&equipped(&[1]),Class::Vagabond,Sample{blocked:ms==0,..Default::default()},
                start+Duration::from_millis(ms),&mut m);
            assert_eq!(m.phys_attack_rate,if ms<3000 {1.03}else{1.0});
        }
    }
    #[test]
    fn fatal_dance_cannot_cycle_marching_load_or_health() {
        use erdtree_tower::{embers::fatal_dance_stamina_cost_rate,law::Law};
        assert!(Law::parse("2ZYFZFZZW").unwrap().burden());
        let mut base=Modifiers::NEUTRAL;
        base.equip_weight_rate=1.10;
        base.max_hp_rate=1.05;
        let [caps,rest]=split_caps(base);
        assert!(eq_f(caps.equip_weight_rate,1.10)&&eq_f(caps.max_hp_rate,1.05));
        assert!(rest.is_neutral());
        let mut previous=None;
        for limit in [38.5,42.4,38.5,42.4] {
            let mut current=base;
            current.stamina_cost_rate=fatal_dance_stamina_cost_rate(27.2,limit);
            let [fixed,dynamic]=split_caps(current);
            assert_eq!(fixed,caps);
            assert_eq!(dynamic.equip_weight_rate,1.0);
            assert_eq!(dynamic.max_hp_rate,1.0);
            assert_eq!(dynamic.stamina_cost_rate,current.stamina_cost_rate);
            assert_ne!(previous,Some(dynamic));
            previous=Some(dynamic);
        }
    }
    #[test]
    fn split_preserves_other_modifiers_and_clears_both_slots() {
        let mut m=Modifiers::NEUTRAL;
        m.max_mp_rate=1.16;
        m.max_stamina_rate=1.13;
        m.phys_attack_rate=1.08;
        m.stamina_cost_rate=0.72;
        let [caps,rest]=split_caps(m);
        assert_eq!((caps.max_mp_rate,caps.max_stamina_rate),(1.16,1.13));
        assert_eq!((rest.max_mp_rate,rest.max_stamina_rate),(1.0,1.0));
        assert_eq!((rest.phys_attack_rate,rest.stamina_cost_rate),(1.08,0.72));
        assert_eq!((caps.phys_attack_rate,caps.stamina_cost_rate),(1.0,1.0));
        assert!(split_caps(Modifiers::NEUTRAL).iter().all(Modifiers::is_neutral));
    }
}

fn split_caps(mut m: Modifiers) -> [Modifiers; 2] {
    let caps = Modifiers {
        max_hp_rate: std::mem::replace(&mut m.max_hp_rate, 1.0),
        max_mp_rate: std::mem::replace(&mut m.max_mp_rate, 1.0),
        max_stamina_rate: std::mem::replace(&mut m.max_stamina_rate, 1.0),
        equip_weight_rate: std::mem::replace(&mut m.equip_weight_rate, 1.0),
        ..Modifiers::NEUTRAL
    };
    [caps, m]
}

pub fn sync(chr: &mut ChrIns, active: bool, m: Modifiers) {
    let mut present = [false; 2];
    for entry in chr.special_effect.entries() {
        if let Some(i) = SLOTS.iter().position(|&id| id == entry.param_id) {
            present[i] = true;
        }
    }
    for ((id, applied), effect) in SLOTS.into_iter().zip(present).zip(split_caps(m)) {
        if !active || effect.is_neutral() {
            if applied { chr.remove_speffect(id); }
            continue;
        }
        let Ok(params) = (unsafe { SoloParamRepository::instance_mut() }) else { continue };
        let Some(row) = params.get::<SpEffectParam>(id as u32) else { continue };
        if applied && matches_row(row, &effect) { continue; }
        if applied { chr.remove_speffect(id); }
        let Some(row) = params.get_mut::<SpEffectParam>(id as u32) else { continue };
        write_row(row, &effect);
        chr.apply_speffect(id, false);
        if id == SLOTS[0] && !eq_f(effect.equip_weight_rate, 1.0) {
            super::log_repeating(format!("TOWER_INSCRIPTION load_limit multiplier={:.3} reapplied={applied}", effect.equip_weight_rate));
        }
    }
}
