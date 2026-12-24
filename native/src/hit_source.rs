//! Copy equipment on the game thread. Hit callbacks only read the snapshot.
use std::{collections::HashMap,sync::{Mutex,OnceLock,atomic::{AtomicBool,Ordering}},time::{Duration,Instant}};
use eldenring::cs::{BehaviorParam_PC,Bullet,ChrAsmArmStyle,ChrAsmHand,ChrAsmSlot,EquipParamWeapon,PlayerIns,SoloParamRepository};
use crate::deadeye_ids as ids;
use erdtree_tower::weapon_rolls::WeaponPrefix;
use fromsoftware_shared::FromStatic;

// A behavior variation is not necessarily an item ID: e.g. two different bolts share 5220.
#[derive(Default)]
struct Catalog {
    items:HashMap<u32,Vec<i32>>,
    life:HashMap<i32,Duration>,
}
static CATALOG:OnceLock<Catalog>=OnceLock::new();
impl Catalog {
    fn read(params:&SoloParamRepository)->Self {
        let mut out=Self::default();
        for id in (50_000_000..54_000_000u32).step_by(10_000) {
            let Some(row)=params.get::<EquipParamWeapon>(id) else{continue};
            let v=row.behavior_variation_id();
            if v/100==(id/1_000_000) as i32 {
                out.items.entry(v as u32*10_000).or_default().push(id as i32);
            }
        }
        for (id,b) in params.rows::<BehaviorParam_PC>() {
            if ids::split(id as i32).is_none()||b.ref_type()!=1 {continue;}
            if let Some(bullet)=params.get::<Bullet>(b.ref_id() as u32) {
                let life=bullet.life();
                if life>0.0&&life<=60.0 {out.life.insert(id as i32,Duration::from_secs_f32(life));}
            }
        }
        out
    }
}

#[derive(Clone,Copy,Default,Debug,PartialEq,Eq)]
pub struct Loadout {
    hands:[i32;2],
    slots:[usize;2],
    instances:[u32;2],
    prefixes:[Option<(WeaponPrefix,u8)>;2],
    attack:usize,
    fired:bool,
    arrows:[i32;2],
    bolts:[i32;2],
    arrow_lr:[u32;2],
    bolt_lr:[u32;2],
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct WeaponKey {pub slot:usize,pub id:i32,pub instance:u32}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Source {
    pub weapon:i32,
    pub hand_slot:Option<usize>,
    pub ammo:i32,
    pub slot:&'static str,
}

impl Loadout {
    fn from_slots(ids:&[i32;22],slots:[usize;2],attack:usize,arrow_lr:[u32;2],bolt_lr:[u32;2])->Self {
        use ChrAsmSlot::{Arrow1,Arrow2,Bolt1,Bolt2};
        Self{hands:slots.map(|s|ids[s]),slots,instances:[0;2],attack,fired:false,prefixes:[None;2],
            arrows:[ids[Arrow1],ids[Arrow2]],bolts:[ids[Bolt1],ids[Bolt2]],arrow_lr,bolt_lr}
    }

    pub fn read(player:&PlayerIns)->Self {
        let asm=&player.chr_asm;
        let s=&asm.equipment.selected_slots;
        let slots=[ChrAsmHand::Left,ChrAsmHand::Right].map(|h|asm.equipment.active_weapon_slot(h) as usize);
        let mut gear=Self::from_slots(&asm.equipment_param_ids,slots,player.attack_reference_hand as usize,
            [s.left_arrow_slot,s.right_arrow_slot],[s.left_bolt_slot,s.right_bolt_slot]);
        gear.instances=slots.map(|s|asm.gaitem_handles[s].selector());
        if asm.equipment.arm_style==ChrAsmArmStyle::EmptyHanded {gear.hands=[0;2];}
        gear
    }

    fn matching(self,accept:impl Fn(i32)->bool)->Option<usize> {
        [self.attack,1-self.attack].into_iter().find(|&i|self.hands[i]>0&&accept(self.hands[i]))
    }

    pub fn has_buildup_prefix(self)->bool {self.prefixes.iter().any(Option::is_some)}
    fn weapon_key(self,i:usize)->WeaponKey {
        WeaponKey{slot:self.slots[i],id:self.hands[i],instance:self.instances[i]}
    }
    pub fn key_for(self,source:Source)->Option<WeaponKey> {
        let slot=source.hand_slot?;
        self.slots.iter().position(|&s|s==slot).map(|i|self.weapon_key(i))
    }
    fn accrue_keys(self)->[Option<WeaponKey>;2] {
        std::array::from_fn(|i|matches!(self.prefixes[i],Some((WeaponPrefix::Accrue,_))).then(||self.weapon_key(i)))
    }
    pub fn prefix_for(self,source:Source)->Option<(WeaponPrefix,u8)> {
        let slot=source.hand_slot?;
        self.prefixes[self.slots.iter().position(|&s|s==slot)?]
    }
    pub fn eligible_hit(self,behavior:i32,source:Source)->bool {
        source.hand_slot.is_some()&&(ids::split(behavior).is_none()||self.fired)
    }

    fn source(self,hand:Option<usize>,ammo:i32,slot:&'static str)->Source {
        Source{weapon:hand.map_or(0,|i|self.hands[i]),hand_slot:hand.map(|i|self.slots[i]),ammo,slot}
    }

    pub fn shot(self,behavior:i32)->Source {self.shot_with(behavior,CATALOG.get())}

    fn shot_with(self,behavior:i32,catalog:Option<&Catalog>)->Source {
        let Some(ammo)=ids::ammo_of(behavior) else{return self.source(None,0,"none")};
        let family=ammo/1_000_000*1_000_000;
        let hand=self.matching(|id|erdtree_tower::contracts::hunter_ammo(id as u32/10_000*10_000)==Some(family));
        let (pair,selected,names)=if family<52_000_000 {(self.arrows,self.arrow_lr,["arrow1","arrow2"])}
            else {(self.bolts,self.bolt_lr,["bolt1","bolt2"])};
        let fallback=[ammo as i32];
        let candidates=catalog.map_or(&fallback[..],|c|c.items.get(&ammo).map_or(&[][..],Vec::as_slice));
        // Only a firing snapshot can break a tie between two matching variations.
        let (item,slot)=match pair.map(|v|candidates.contains(&v)) {
            [true,false]=>(pair[0],names[0]),[false,true]=>(pair[1],names[1]),
            [true,true]=>match hand.map(|i|selected[i] as usize).filter(|i|self.fired&&*i<2) {
                Some(i)=>(pair[i],names[i]),
                None if pair[0]==pair[1]=>(pair[0],"both"),
                None=>(0,"ambiguous"),
            },
            _=>match candidates {[only]=>(*only,"unknown"),[]=>(0,"unknown"),_=>(0,"ambiguous")},
        };
        self.source(hand,item,slot)
    }

    fn melee_hand(self,kind:u8,reference:i32,atk:i32,variation:i32,weapon_variant:impl Fn(i32)->Option<i32>)->Option<usize> {
        if kind!=0||atk<=0||reference!=atk||variation<=0 {return None;}
        self.matching(|id|weapon_variant(id)==Some(variation))
    }
    pub fn resolve(self,params:Option<&SoloParamRepository>,behavior:i32,atk:i32)->Source {
        if ids::ammo_of(behavior).is_some() {return self.shot(behavior);}
        let hand=if behavior==ids::CONTACT_BEHAVIOR||atk==ids::CONTACT_ATK as i32 {
            self.matching(|id|id/100*100==ids::DAGGER)
        } else {
            params.and_then(|p|{
                let row=p.get::<BehaviorParam_PC>(u32::try_from(behavior).ok()?)?;
                self.melee_hand(row.ref_type(),row.ref_id(),atk,row.variation_id(),|id|
                    p.get::<EquipParamWeapon>((id/100*100) as u32).map(|w|w.behavior_variation_id()))
            })
        };
        self.source(hand,0,"none")
    }
}

#[derive(Default)]
struct Tracker {
    owner:u64,
    gear:Loadout,
    flights:Vec<(i32,Instant,Loadout)>,
}

impl Tracker {
    fn sync(&mut self,owner:u64,gear:Loadout)->bool {
        let changed=self.owner!=owner;
        if changed {self.owner=owner;self.flights.clear();}
        let previous=std::mem::replace(&mut self.gear,gear);
        changed||previous!=gear
    }

    fn fire(&mut self,behavior:i32,now:Instant) {
        // Repeated projectiles of one volley share a source. Never guess between two
        // different weapons that fired the same behavior while both are in flight.
        let gear=Loadout{fired:true,..self.gear};
        self.flights.retain(|&(b,until,g)|until>now&&(b!=behavior||g!=gear));
        if self.flights.len()>=64 {self.flights.remove(0);}
        let life=CATALOG.get().and_then(|c|c.life.get(&behavior)).copied().unwrap_or(Duration::from_secs(3));
        self.flights.push((behavior,now+life,gear));
    }
    fn flying_accrue(&self,owner:u64,now:Instant)->bool {
        self.owner==owner&&self.flights.iter().any(|(_,end,g)|*end>now&&g.accrue_keys().iter().any(Option::is_some))
    }

    fn capture(&self,owner:u64,behavior:i32,now:Instant)->Option<Loadout> {
        if self.owner!=owner {return None;}
        let mut shots=self.flights.iter().rev().filter(|(b,until,_)|*b==behavior&&*until>now);
        let Some(&(_,_,first))=shots.next() else{return Some(self.gear)};
        let origin=first.shot(behavior);
        if shots.any(|(_,_,g)|{
            let other=g.shot(behavior);
            (g.key_for(other),other.ammo,g.prefix_for(other))!=(first.key_for(origin),origin.ammo,first.prefix_for(origin))
        }) {return None;}
        Some(first)
    }
}

static TRACKER:Mutex<Option<Tracker>>=Mutex::new(None);
static WATCHING:AtomicBool=AtomicBool::new(false);
pub fn watching()->bool {WATCHING.load(Ordering::Acquire)}

pub fn accrue_weapons(owner:u64)->[Option<WeaponKey>;2] {
    TRACKER.lock().ok().and_then(|s|s.as_ref().filter(|t|t.owner==owner).map(|t|t.gear.accrue_keys())).unwrap_or([None;2])
}

pub fn sync(player:Option<&PlayerIns>,deadeye:bool) {
    let Some(player)=player else{
        if let Ok(mut state)=TRACKER.lock() {*state=None;}
        WATCHING.store(false,Ordering::Release);
        return;
    };
    let owner=ids::handle_key(&player.chr_ins.field_ins_handle);
    let mut gear=Loadout::read(player);
    if crate::affix_stack::instances_ready() {
        let data=unsafe {player.player_game_data.as_ref()};
        gear.prefixes=gear.slots.map(|s|{
            let w=crate::affix_stack::weapon_instance(data,s)?;
            if player.chr_asm.equipment.arm_style==ChrAsmArmStyle::EmptyHanded
                ||player.chr_asm.equipment_param_ids[s]/10_000!=w.variant as i32/10_000 {return None;}
            let p=w.prefix?;
            (p==WeaponPrefix::Accrue||deadeye&&p==WeaponPrefix::Awaken).then_some((p,w.tier))
        });
    }
    if !deadeye&&!gear.has_buildup_prefix() {
        if !watching() {return;}
        let Ok(mut state)=TRACKER.lock() else{return};
        if !state.as_ref().is_some_and(|t|t.flying_accrue(owner,Instant::now())) {
            *state=None;
            WATCHING.store(false,Ordering::Release);
            return;
        }
    }
    if CATALOG.get().is_none()&&let Ok(params)=(unsafe {SoloParamRepository::instance()})
        &&params.get::<EquipParamWeapon>(52_000_000).is_some() {
        CATALOG.get_or_init(||Catalog::read(params));
    }
    let Ok(mut state)=TRACKER.lock() else{return};
    let changed=state.get_or_insert_with(Tracker::default).sync(owner,gear);
    WATCHING.store(true,Ordering::Release);
    drop(state);
    if changed {
        crate::log(format!("DEADEYE_AMMO hands_lr={:?} attack_hand={} arrows={:?} bolts={:?} arrow_lr={:?} bolt_lr={:?}",
            gear.hands,gear.attack,gear.arrows,gear.bolts,gear.arrow_lr,gear.bolt_lr));
    }
}

pub fn fire(owner:u64,behavior:i32) {
    if let Ok(mut state)=TRACKER.try_lock()&&let Some(t)=state.as_mut()&&t.owner==owner {
        t.fire(behavior,Instant::now());
    }
}

pub fn capture(attacker:Option<u64>,behavior:i32)->Option<Loadout> {
    TRACKER.try_lock().ok()?.as_ref()?.capture(attacker?,behavior,Instant::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deadeye_ids::{DAGGER,EYE_COPY,JUMP_COPY,STAGE2_COPY};

    fn setup() -> Loadout {
        let mut ids=[-1;22];
        ids[0]=DAGGER;
        ids[1]=43_510_000;
        ids[6..10].copy_from_slice(&[50_000_000,52_000_000,50_020_000,52_140_000]);
        Loadout::from_slots(&ids,[0,1],1,[1,1],[0,0])
    }

    #[test]
    fn interleaved_ammo_slots_do_not_select_the_ailment() {
        let gear=setup();
        assert_eq!(gear.arrows,[50_000_000,50_020_000]);
        assert_eq!(gear.bolts,[52_000_000,52_140_000]);
        for (b,ammo,slot) in [(105_200_342,52_000_000,"bolt1"),(105_214_442,52_140_000,"bolt2"),
            (105_214_342+JUMP_COPY,52_140_000,"bolt2")] {
            let s=gear.shot(b);
            assert_eq!((s.ammo,s.weapon,s.slot),(ammo,43_510_000,slot));
        }
        let s=gear.shot(105_002_300+STAGE2_COPY);
        assert_eq!((s.ammo,s.weapon,s.slot),(50_020_000,0,"arrow2"));
        assert_eq!(gear.shot(105_302_320+EYE_COPY).weapon,0);
        assert_eq!(gear.shot(-1).ammo,0);
    }

    #[test]
    fn actual_firing_hand_and_family_include_affixed_and_upgraded_weapons() {
        let mut gear=setup();
        gear.hands=[40_000_010,196_350_025];
        assert_eq!(gear.shot(105_200_342).weapon,196_350_025);
        assert_eq!(gear.shot(105_002_400).weapon,40_000_010);
        gear.hands=[43_000_010,43_510_000];
        gear.attack=0;
        assert_eq!(gear.shot(105_200_442).weapon,43_000_010);
        gear.attack=1;
        assert_eq!(gear.shot(105_200_342).weapon,43_510_000);
        gear.hands=[42_000_001,44_000_002];
        assert_eq!(gear.shot(105_101_310+STAGE2_COPY).weapon,42_000_001);
        assert_eq!(gear.shot(105_302_320+EYE_COPY).weapon,44_000_002);
    }

    #[test]
    fn a_flying_bolt_keeps_its_origin_after_a_swap() {
        let now=Instant::now();
        let mut tracking=Tracker::default();
        tracking.sync(1,setup());
        tracking.fire(105_200_342,now);
        let mut swapped=setup();
        swapped.hands[1]=43_000_010;
        swapped.bolts.swap(0,1);
        tracking.sync(1,swapped);
        let fired=tracking.capture(1,105_200_342,now).unwrap();
        assert_eq!((fired.shot(105_200_342).weapon,fired.bolts), (43_510_000,[52_000_000,52_140_000]));
        assert!(tracking.capture(2,105_200_342,now).is_none());
        tracking.fire(105_200_342,now);
        assert!(tracking.capture(1,105_200_342,now).is_none());
        tracking.sync(2,swapped);
        assert_eq!(tracking.capture(2,105_200_342,now),Some(swapped));
    }

    #[test]
    fn shared_behavior_does_not_turn_plain_bolts_into_madness_bolts() {
        let mut gear=setup();
        let mut catalog=Catalog::default();
        catalog.items.insert(52_200_000,vec![52_200_000,52_520_000]);
        gear.bolts=[52_520_000,52_000_000];
        let s=gear.shot_with(105_220_342,Some(&catalog));
        assert_eq!((s.ammo,s.slot),(52_520_000,"bolt1"));
        gear.bolts[1]=52_200_000;
        assert_eq!(gear.shot_with(105_220_342,Some(&catalog)).ammo,0);
        gear.fired=true;
        assert_eq!(gear.shot_with(105_220_342,Some(&catalog)).ammo,52_520_000);
        gear.bolt_lr[1]=1;
        assert_eq!(gear.shot_with(105_220_342,Some(&catalog)).ammo,52_200_000);
        gear.bolt_lr[1]=u32::MAX;
        assert_eq!(gear.shot_with(105_220_342,Some(&catalog)).ammo,0);
        assert_eq!(gear.shot_with(105_025_300,Some(&catalog)).ammo,0);
    }
    #[test]
    fn accrue_milady_and_scatter_crossbow_are_supported_per_instance() {
        let mut gear=setup();
        gear.hands=[198_031_125,196_350_025];
        for (i,id) in gear.hands.into_iter().enumerate() {
            let roll=(0..1024).filter_map(|n|erdtree_tower::weapon_rolls::instance(7,n,id as u32))
                .find(|r|r.prefix==Some(WeaponPrefix::Accrue)).expect("eligible legendary prefix");
            assert_eq!(roll.tier,3);
            gear.prefixes[i]=Some((WeaponPrefix::Accrue,roll.tier));
        }
        let variation=|id|match id {198_031_125=>Some(6700),196_350_025=>Some(4300),_=>None};
        let hand=gear.melee_hand(0,6_700_010,6_700_010,6700,variation);
        assert_eq!(hand,Some(0));
        assert_eq!(gear.melee_hand(0,6_700_010,6_700_020,6700,variation),None);
        assert_eq!(gear.melee_hand(1,6_700_010,6_700_010,6700,variation),None);
        assert_eq!(gear.melee_hand(0,-1,-1,6700,variation),None);
        let shot=gear.shot(105_200_342);
        assert!(!gear.eligible_hit(105_200_342,shot));
        gear.fired=true;
        assert!(gear.eligible_hit(105_200_342,shot));
        assert!(gear.eligible_hit(106_700_010,gear.source(hand,0,"none")));
    }
    #[test]
    fn accrue_tracks_remote_shots_for_other_classes_without_rewriting_them() {
        let mut gear=setup();
        gear.instances=[11,22];
        gear.prefixes=[None,Some((WeaponPrefix::Accrue,3))];
        let now=Instant::now();
        let mut state=Tracker::default();
        state.sync(7,gear);
        let original=gear.accrue_keys()[1].unwrap();
        assert_eq!(original.instance,22);
        state.fire(105_200_342,now);
        state.sync(7,setup());
        assert!(state.flying_accrue(7,now));
        assert!(!state.flying_accrue(9,now));
        let fired=state.capture(7,105_200_342,now).unwrap();
        assert_eq!(fired.key_for(fired.shot(105_200_342)),Some(original));
        assert!(!state.flying_accrue(7,now+Duration::from_secs(31)));
    }
    #[test]
    fn matching_melee_hand_does_not_use_the_other_weapons_prefix() {
        let mut gear=setup();
        gear.hands=[3_010_025,3_020_025];
        gear.instances=[12,13];
        gear.prefixes=[Some((WeaponPrefix::Accrue,3)),None];
        let both=|id|id/1_000_000==3;
        let right=gear.source(gear.matching(both),0,"none");
        assert_eq!(gear.prefix_for(right),None);
        gear.attack=0;
        let left=gear.source(gear.matching(both),0,"none");
        assert_eq!(gear.prefix_for(left),Some((WeaponPrefix::Accrue,3)));
        assert_eq!(gear.key_for(left),gear.accrue_keys()[0]);
        assert_eq!(gear.prefix_for(gear.resolve(None,-1,-1)),None);
        assert_eq!(gear.prefix_for(gear.resolve(None,ids::DETONATE_BEHAVIOR,109991)),None);
    }
    #[test]
    fn deadeye_prefix_belongs_only_to_the_firing_slot() {
        let mut gear=setup();
        gear.prefixes=[Some((WeaponPrefix::Accrue,3)),None];
        assert_eq!(gear.prefix_for(gear.shot(105_200_342)),None);
        gear.prefixes.swap(0,1);
        assert_eq!(gear.prefix_for(gear.shot(105_200_342)),Some((WeaponPrefix::Accrue,3)));
        assert_eq!(gear.prefix_for(gear.shot(105_002_300)),None);
        assert_eq!(gear.prefix_for(gear.resolve(None,ids::CONTACT_BEHAVIOR,109990)),None);
        assert_eq!(gear.prefix_for(gear.resolve(None,ids::DETONATE_BEHAVIOR,109991)),None);
    }
}
