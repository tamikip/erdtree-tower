use super::{damage::Hit, glintblade::handle_bits as bits};
#[path = "prism.rs"]
pub(crate) mod prism;
use eldenring::cs::{ChrIns, ChrInsExt, FieldInsHandle, WorldChrMan};
#[path="melee.rs"] pub(crate) mod melee;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};
const FIRST: u32 = 977100;
const FX: i32 = 9748100;
const CAST: i32 = FX + 20;
const NAMES: &str =
    "星星斗篷|孢子囊|星星面纱|恐慌项链|天界壳|再生手环|圣骑士护盾|甲虫莎草纸|熔岩石";
const CLOAK: u16 = 1;
const SAC: u16 = 2;
const VEIL: u16 = 4;
const PANIC: u16 = 8;
const SHELL: u16 = 16;
const SHIELD: u16 = 64;
const SCARAB: u16 = 128;
const MAGMA: u16 = 256;
static FILTER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn filtering() -> bool {
    FILTER.load(Ordering::Relaxed) || prism::active()
}
static GRANT: AtomicU32 = AtomicU32::new(0);
static MELEE: LazyLock<HashSet<i32>> = LazyLock::new(|| {
    include_str!("charm-melee.txt")
        .lines()
        .filter_map(|s| s.parse().ok())
        .collect()
});
static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);
static AIM: Mutex<[Option<Aim>; 4]> = Mutex::new([None; 4]);
const TTL: Duration = Duration::from_millis(500);
type Pos = [f32; 3];
type Room = (u64, u8, usize);
#[derive(Clone, Copy)]
struct Aim {
    owner: u64,
    target: u64,
    start: Pos,
    end: Pos,
    at: Instant,
}
#[derive(Default)]
struct State {
    me: u64,
    room: Option<Room>,
    tick: Option<Instant>,
    worn: u16,
    foes: Vec<u64>,
    spirits: Vec<u64>,
    hurt: Option<u64>,
    burn: Vec<u64>,
    star_cd: Option<Instant>,
    veil_cd: Option<Instant>,
    ward: Option<Instant>,
    next_spore: Option<Instant>,
    spores: u8,
    launch: Option<Instant>,
    chain: Option<(u64, u8, Instant)>,
    shield: Guard,
}
fn ready(t: Option<Instant>, now: Instant) -> bool {
    t.is_none_or(|at| at <= now)
}
fn distance(a: Pos, b: Pos) -> f32 {
    a.into_iter()
        .zip(b)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f32>()
        .sqrt()
}
fn pos(c: &ChrIns) -> Pos {
    let p = c.modules.physics.position;
    [p.0, p.1, p.2]
}
fn live(c: &ChrIns) -> bool {
    c.modules.data.hp > 0 && !c.chr_flags1c5.death_flag() && !c.debug_flags.character_disabled()
}
fn equipped(ids: &[i32]) -> u16 {
    ids.iter()
        .filter_map(|&id| (id as u32).checked_sub(FIRST))
        .filter(|&i| i < 9)
        .fold(0, |mask, i| mask | (1 << i))
}
pub fn menu(ui: &hudhook::imgui::Ui) {
    melee::menu(ui);
    ui.text("泰拉瑞亚 · 试用护符");
    for (i, name) in NAMES.split('|').enumerate() {
        if i % 3 != 0 {
            ui.same_line();
        }
        if ui.button(name) {
            GRANT.store(FIRST + i as u32, Ordering::Release);
        }
    }
    ui.text_disabled("点击领取，装备后生效");
    ui.separator();
}
pub fn grant(ready: bool) {
    melee::grant(ready);
    let item = GRANT.swap(0, Ordering::AcqRel);
    if ready && (FIRST..FIRST + 9).contains(&item) && super::debug_menu::enabled() {
        let status = super::items::give(&[((0x20000000 | item) as i32, 1, -1)]);
        super::log(format!("CHARM grant {item} {status:?}"));
    }
}
impl State {
    fn fresh(&self) -> bool {
        self.tick.is_some_and(|t| t.elapsed() < TTL)
    }
    fn has(&self, m: u16) -> bool {
        self.worn & m != 0
    }
    fn veil(&mut self, now: Instant) {
        if self.has(VEIL) && ready(self.veil_cd, now) {
            self.ward = Some(now + Duration::from_millis(800));
            self.veil_cd = Some(now + Duration::from_secs(6));
        }
    }
    fn hit(&mut self, by: u64, target: u64, atk: i32, now: Instant) {
        if target == self.me && self.foes.contains(&by) {
            self.hurt = Some(by);
            self.veil(now);
        }
        if !self.foes.contains(&target) {
            return;
        }
        if self.has(MAGMA) && by == self.me && MELEE.contains(&atk) && !self.burn.contains(&target)
        {
            self.burn.push(target);
        }
        if self.has(SCARAB) && (self.spirits.contains(&by) || by == self.me && atk == prism::ID) {
            self.chain = Some((target, (self.stacks(target, now) + 1).min(5), now));
        }
    }
    fn stacks(&self, target: u64, now: Instant) -> u8 {
        self.chain
            .filter(|(foe, _, time)| {
                *foe == target && now.saturating_duration_since(*time) < Duration::from_secs(4)
            })
            .map_or(0, |c| c.1)
    }
    fn spore(&mut self, now: Instant, near: bool) -> bool {
        if !self.has(SAC) {
            self.spores = 0;
            self.next_spore = None;
            return false;
        }
        if ready(self.next_spore, now) {
            self.spores = (self.spores + 1).min(6);
            self.next_spore = Some(now + Duration::from_secs(2));
        }
        if near && self.spores > 0 && ready(self.launch, now) {
            self.launch = Some(now + Duration::from_millis(350));
            self.spores -= 1;
            true
        } else {
            false
        }
    }
}
pub fn ward() -> bool {
    STATE
        .try_lock()
        .is_ok_and(|s| s.fresh() && s.has(VEIL) && !ready(s.ward, Instant::now()))
}
pub fn observe(by: Option<FieldInsHandle>, target: FieldInsHandle, atk: i32) {
    melee::observe(by,target,atk);
    if let Some(by) = by
        && let Ok(mut s) = STATE.try_lock()
        && s.fresh()
    {
        s.hit(bits(&by), bits(&target), atk, Instant::now());
    }
}
pub fn damage(hit: &Hit, amount: i32) -> i32 {
    if amount <= 0 {
        return amount;
    }
    let Some(by) = hit.attacker.as_ref().map(bits) else {
        return amount;
    };
    let amount = if hit.atk == prism::ID {
        prism::boost(by, amount)
    } else {
        amount
    };
    let Ok(mut s) = STATE.try_lock() else {
        return amount;
    };
    if !s.fresh() {
        return amount;
    }
    let target = bits(&hit.target);
    if s.has(SCARAB) && (s.spirits.contains(&by) || by == s.me && hit.atk == prism::ID) {
        return amount.saturating_add(
            (i64::from(amount) * i64::from(s.stacks(target, Instant::now())) / 20) as i32,
        );
    }
    if target == s.me && s.foes.contains(&by) {
        if s.has(VEIL) && !ready(s.ward, Instant::now()) {
            return 0;
        }
        return s.shield.reduce(amount);
    }
    amount
}
fn effect(c: &mut ChrIns, id: i32, want: bool) {
    let active = c.special_effect.entries().any(|e| e.param_id == id);
    if active != want {
        if want {
            c.apply_speffect(id, false);
        } else {
            c.remove_speffect(id);
        }
    }
}
pub fn shell(c: &mut ChrIns, ids: &[i32]) {
    let gear = equipped(&ids[17..=20]);
    if gear & PANIC == 0 {
        effect(c, FX + 10, false);
    }
    let worn = live(c) && gear & SHELL != 0;
    let high = c.modules.data.hp > c.modules.data.max_hp / 2;
    effect(c, FX + 11, worn && high);
    effect(c, FX + 12, worn && !high);
}
pub fn tick(
    world: &mut WorldChrMan,
    room: Room,
    targets: &[(FieldInsHandle, u8, u8)],
    party: bool,
) {
    let Some(p) = world.main_player.as_ref() else {
        return;
    };
    let me = bits(&p.chr_ins.field_ins_handle);
    melee::targets(world,targets);
    let flags = if live(&p.chr_ins) {
        equipped(&p.chr_asm.equipment_param_ids[17..=20])
    } else {
        0
    };
    let Ok(mut s) = STATE.lock() else { return };
    let now = Instant::now();
    if s.room != Some(room) || me != s.me || !s.fresh() {
        *s = State {
            me,
            room: Some(room),
            ..Default::default()
        };
    }
    if flags != s.worn {
        super::log(format!("CHARM equip mask={flags:03x}"));
    }
    FILTER.store(party || flags & (SCARAB | VEIL) != 0, Ordering::Relaxed);
    if flags != s.worn {
        s.hurt = None;
        s.burn.clear();
    }
    s.worn = flags;
    s.tick = Some(now);
    if !s.has(VEIL) {
        s.ward = None;
    }
    if !s.has(SCARAB) {
        s.chain = None;
    }
    if !s.has(SAC) || targets.is_empty() {
        s.spores = 0;
        s.next_spore = None;
        s.launch = None;
    }
    if flags == 0 && !party {
        s.foes.clear();
        s.spirits.clear();
        s.shield = Guard::default();
        return;
    }
    let here = pos(&p.chr_ins);
    let mut enemies = Vec::new();
    s.foes.clear();
    for (handle, _, _) in targets {
        let Some(c) = world
            .chr_ins_by_handle(handle)
            .filter(|c| live(c) && !c.debug_flags.disabled_hit())
        else {
            continue;
        };
        let mut center = pos(c);
        center[1] += (c.modules.physics.chr_hit_height * 0.5).clamp(0.6, 4.);
        let id = bits(handle);
        s.foes.push(id);
        enemies.push((id, center, distance(here, center)));
    }
    s.spirits.clear();
    if s.has(SCARAB) {
        s.spirits
            .extend(super::spirits::local_living_handles(world).iter().map(bits));
    }
    let hurt = s.hurt.take();
    let panic = hurt.is_some() && s.has(PANIC);
    let mut shots = Vec::new();
    if let Some(by) = hurt
        && s.has(CLOAK | VEIL)
        && ready(s.star_cd, now)
        && let Some(&(target, end, _)) = enemies.iter().find(|e| e.0 == by)
    {
        for (n, (x, z)) in [(-1.5, 0.7), (1.5, 0.7), (0., -1.5)]
            .into_iter()
            .enumerate()
        {
            shots.push((
                n,
                Aim {
                    owner: me,
                    target,
                    start: [end[0] + x, end[1] + 6. + n as f32 * 0.85, end[2] + z],
                    end,
                    at: now,
                },
            ));
        }
        s.star_cd = Some(now + Duration::from_secs(4));
    }
    let near = enemies
        .iter()
        .filter(|e| e.2 <= 15.)
        .min_by(|a, b| a.2.total_cmp(&b.2));
    if !targets.is_empty()
        && s.spore(now, near.is_some())
        && let Some(&(target, end, _)) = near
    {
        let start = [here[0], here[1] + 1.7, here[2]];
        shots.push((
            3,
            Aim {
                owner: me,
                target,
                start,
                end,
                at: now,
            },
        ));
    }
    let burn = std::mem::take(&mut s.burn);
    let hp = p.chr_ins.modules.data.hp;
    let guarding = party && s.has(SHIELD) && hp > p.chr_ins.modules.data.max_hp / 2;
    let paid = if party {
        s.shield.frame(world, here, guarding, now)
    } else {
        s.shield = Guard::default();
        0
    };
    drop(s);
    if flags & MAGMA != 0 {
        for (handle, _, _) in targets.iter().filter(|(h, _, _)| burn.contains(&bits(h))) {
            if let Some(c) = world.chr_ins_by_handle_mut(handle)
                && live(c)
                && distance(here, pos(c)) <= 6.0
            {
                c.remove_speffect(FX + 13);
                c.apply_speffect(FX + 13, false);
            }
        }
    }
    let Some(player) = world.main_player.as_mut() else {
        return;
    };
    let c = &mut player.chr_ins;
    if paid > 0 && hp > 1 {
        c.modules.data.hp = hp.saturating_sub(paid).max(1);
    }
    if panic {
        c.remove_speffect(FX + 10);
        c.apply_speffect(FX + 10, false);
    }
    for (slot, a) in shots {
        if let Ok(mut aim) = AIM.lock() {
            aim[slot] = Some(a);
        }
        c.apply_speffect(CAST + slot as i32, false);
    }
}
pub fn aim(data: &mut [u8; 0x110]) -> bool {
    if melee::aim(data){return true;}
    let id = i32::from_le_bytes(data[8..12].try_into().unwrap());
    if id == prism::ID {
        return prism::aim(data);
    }
    if !(CAST..CAST + 4).contains(&id) {
        return false;
    }
    let owner = u64::from_le_bytes(data[..8].try_into().unwrap());
    let Some(a) = AIM.try_lock().ok().and_then(|mut slots| {
        let entry = &mut slots[(id - CAST) as usize];
        if entry.is_some_and(|t| t.owner == owner && t.at.elapsed() < TTL) {
            entry.take()
        } else {
            None
        }
    }) else {
        return false;
    };
    pose(data, id, a)
}
fn pose(data: &mut [u8; 0x110], id: i32, a: Aim) -> bool {
    let delta = [
        a.end[0] - a.start[0],
        a.end[1] - a.start[1],
        a.end[2] - a.start[2],
    ];
    let len = distance(a.start, a.end);
    if !len.is_finite() || len < 0.01 {
        return false;
    }
    let dir = delta.map(|x| x / len);
    let flat = dir[0].hypot(dir[2]);
    let right = if flat > 0.001 {
        [dir[2] / flat, 0., -dir[0] / flat]
    } else {
        [1., 0., 0.]
    };
    let up = [
        dir[1] * right[2],
        dir[2] * right[0] - dir[0] * right[2],
        -dir[1] * right[0],
    ];
    // SpEffect 275 supplies a self-target and dummy 900. Emit the resolved
    // bullet directly so the game doesn't reapply the actor's attachment.
    for off in [0x08, 0x0c, 0x18, 0x1c] {
        data[off..off + 4].copy_from_slice(&(-1i32).to_le_bytes());
    }
    data[0x14..0x18].copy_from_slice(&id.to_le_bytes());
    data[0x20..0x28].copy_from_slice(&a.target.to_le_bytes());
    data[0xb0..0x100].fill(0);
    if a.target == u64::MAX {
        crate::star_stream::trial_point(data, a.end);
    }
    for (off, row) in [(0x50, right), (0x60, up), (0x70, dir), (0x80, a.start)] {
        for (i, value) in row
            .into_iter()
            .chain([if off == 0x80 { 1. } else { 0. }])
            .enumerate()
        {
            data[off + i * 4..off + i * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
    }
    #[cfg(not(test))]
    if crate::debug_menu::enabled() {
        crate::log(format!(
            "TERRA_EMIT id={id} from={:.2?} to={:.2?} target={:#x} point={}",
            a.start, a.end, a.target, data[0xb0]
        ));
    }
    true
}

// Only the wearer changes their own HP. A transfer is bounded by the observed ally HP loss.
#[derive(Default)]
struct Peer {
    hp: i32,
    near: bool,
    shield: Option<Instant>,
    last: u64,
    credit: i32,
    debit: i32,
    loss: Option<Instant>,
    notice: Option<Instant>,
    send: i32,
}
impl Peer {
    fn reconcile(&mut self, now: Instant) -> i32 {
        if self
            .loss
            .is_none_or(|t| now.saturating_duration_since(t) > Duration::from_secs(2))
        {
            self.credit = 0;
        }
        if self
            .notice
            .is_none_or(|t| now.saturating_duration_since(t) > Duration::from_secs(2))
        {
            self.debit = 0;
        }
        let transfer = self.credit.min(self.debit);
        self.credit -= transfer;
        self.debit -= transfer;
        transfer
    }
}
#[derive(Default)]
struct Guard {
    active: bool,
    peers: HashMap<u64, Peer>,
    announce: Option<Instant>,
    seq: u64,
    session: u64,
}
impl Guard {
    fn frame(&mut self, world: &WorldChrMan, origin: Pos, active: bool, now: Instant) -> i32 {
        let mut paid = 0;
        if self.active != active {
            self.announce = None;
        }
        self.active = active;
        for p in self.peers.values_mut() {
            p.near = false;
        }
        for p in world.player_chr_set.characters() {
            let id = p
                .player_session_holder
                .player_network_session
                .remote_identity;
            if id == 0
                || Some(id) == super::seamless::local_player()
                || distance(pos(&p.chr_ins), origin) > 15.0
                || !live(&p.chr_ins)
            {
                continue;
            }
            let peer = self.peers.entry(id).or_default();
            peer.near = true;
            let hp = p.chr_ins.modules.data.hp;
            if active && peer.hp > hp {
                peer.credit = peer.credit.saturating_add((peer.hp - hp) / 4);
                peer.loss = Some(now);
            }
            peer.hp = hp;
            if active {
                paid += peer.reconcile(now);
            } else {
                peer.credit = 0;
                peer.debit = 0;
            }
        }
        self.peers.retain(|_, p| p.near);
        paid
    }
    fn reduce(&mut self, dmg: i32) -> i32 {
        let Some((_, peer)) = self
            .peers
            .iter_mut()
            .filter(|(_, p)| {
                p.shield
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(900))
            })
            .min_by_key(|(id, _)| **id)
        else {
            return dmg;
        };
        let transfer = dmg / 5;
        peer.send = peer.send.saturating_add(transfer);
        dmg - transfer
    }
}
const TAG: &[u8; 4] = b"TSH1";
pub fn send(
    transport: &super::steam_messages::Transport,
    session: u64,
    roster: &erdtree_tower::party_roster::Roster,
) {
    let Ok(mut s) = STATE.try_lock() else { return };
    if !s.fresh() {
        return;
    }
    let Some(room) = s.room else { return };
    let g = &mut s.shield;
    if g.session != session {
        *g = Guard {
            session,
            ..Default::default()
        };
        return;
    }
    let now = Instant::now();
    let announce = g.active && ready(g.announce, now);
    if announce {
        g.announce = Some(now + Duration::from_millis(350));
    }
    let mut pending = vec![];
    for (&id, p) in &mut g.peers {
        if (announce || p.send > 0) && roster.members.contains(&id) {
            g.seq += 1;
            let value = std::mem::take(&mut p.send);
            let mut msg = TAG.to_vec();
            for n in [
                session,
                room.0,
                room.1 as u64,
                room.2 as u64,
                g.seq,
                value as u64,
                g.active as u64,
            ] {
                msg.extend(n.to_le_bytes());
            }
            pending.push((id, msg));
        }
    }
    drop(s);
    for (id, bytes) in pending {
        let _ = transport.send(id, &bytes);
    }
}
pub fn receive(peer: u64, session: u64, bytes: &[u8]) -> bool {
    if !bytes.starts_with(TAG) {
        return false;
    }
    if bytes.len() != 60 {
        return true;
    }
    let get = |i: usize| u64::from_le_bytes(bytes[4 + i * 8..12 + i * 8].try_into().unwrap());
    let Ok(mut s) = STATE.try_lock() else {
        return true;
    };
    if !s.fresh()
        || session != get(0)
        || s.shield.session != session
        || s.room
            .is_none_or(|r| r.0 != get(1) || r.1 as u64 != get(2) || r.2 as u64 != get(3))
    {
        return true;
    }
    let active = s.shield.active;
    let Some(p) = s.shield.peers.get_mut(&peer) else {
        return true;
    };
    if get(4) <= p.last || get(5) > 100000 || get(6) > 1 {
        return true;
    }
    p.last = get(4);
    p.shield = (get(6) == 1).then(Instant::now);
    if active && get(5) > 0 {
        p.debit = p.debit.saturating_add(get(5) as i32);
        p.notice = Some(Instant::now());
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slots() {
        assert_eq!(equipped(&[977100, 977102, 977102, -1]), CLOAK | VEIL);
        assert_eq!(equipped(&[977099, 977109]), 0);
    }
    #[test]
    fn ward_and_cooldown() {
        let t = Instant::now();
        let mut s = State {
            me: 1,
            foes: vec![2],
            worn: CLOAK | VEIL,
            ..Default::default()
        };
        s.hit(2, 1, 0, t);
        s.hit(2, 1, 0, t + Duration::from_secs(1));
        assert_eq!(s.ward, Some(t + Duration::from_millis(800)));
        s.hit(2, 1, 0, t + Duration::from_secs(6));
        assert_eq!(s.ward, Some(t + Duration::from_millis(6800)));
    }
    #[test]
    fn spores() {
        let mut s = State {
            worn: SAC,
            ..Default::default()
        };
        let t = Instant::now();
        for i in 0..16 {
            s.spore(t + Duration::from_secs(i), false);
        }
        assert_eq!(s.spores, 6);
        assert!(s.spore(t + Duration::from_secs(16), true));
        assert!(!s.spore(t + Duration::from_secs(16), true));
        s.worn = 0;
        s.spore(t, false);
        assert_eq!(s.spores, 0);
    }
    #[test]
    fn summons() {
        let t = Instant::now();
        let mut s = State {
            me: 1,
            foes: vec![2, 3],
            spirits: vec![4],
            worn: SCARAB,
            ..Default::default()
        };
        for _ in 0..9 {
            s.hit(4, 2, 0, t);
        }
        assert_eq!(s.stacks(2, t), 5);
        s.hit(1, 3, 0, t);
        assert_eq!(s.stacks(2, t), 5);
        s.hit(4, 3, 0, t);
        assert_eq!(s.stacks(2, t), 0);
        assert_eq!(s.stacks(3, t), 1);
        assert_eq!(s.stacks(3, t + Duration::from_secs(4)), 0);
    }
    #[test]
    fn transfer() {
        let mut g = Guard::default();
        let now = Instant::now();
        assert_eq!(g.reduce(100), 100);
        for id in [11, 12] {
            g.peers.entry(id).or_default().shield = Some(now);
        }
        assert_eq!(g.reduce(100), 80);
        assert_eq!(g.peers[&11].send, 20);
        assert_eq!(g.peers[&12].send, 0);
        let mut p = Peer {
            notice: Some(now),
            debit: 20,
            ..Default::default()
        };
        assert_eq!(p.reconcile(now), 0);
        p.credit = 20;
        p.loss = Some(now);
        assert_eq!(p.reconcile(now), 20);
        assert_eq!(p.reconcile(now), 0);
    }
}

#[cfg(test)]
mod trial_checks {
    use super::*;
    #[test]
    fn scarab_only_counts_own_prism_hits() {
        let mut state = State {
            me: 2,
            worn: SCARAB,
            foes: vec![9],
            ..Default::default()
        };
        let now = Instant::now();
        state.hit(3, 9, prism::ID, now);
        state.hit(2, 9, 9748214, now);
        assert_eq!(state.stacks(9, now), 0);
        for _ in 0..7 {
            state.hit(2, 9, prism::ID, now);
        }
        assert_eq!(state.stacks(9, now), 5);
        assert_eq!(state.stacks(9, now + Duration::from_secs(5)), 0);
    }
    #[test]
    fn projectiles_not_melee() {
        assert!(MELEE.contains(&707100));
        for id in [9799000, 9799020, 9799040, 9748120, 9748123, 40000] {
            assert!(!MELEE.contains(&id));
        }
    }
    #[test]
    fn aimed_cast_is_single_use_and_owned() {
        let mut data = [0u8; 0x110];
        data[8..12].copy_from_slice(&CAST.to_le_bytes());
        AIM.lock().unwrap()[0] = Some(Aim {
            owner: 4,
            target: 10,
            start: [0., 8., 0.],
            end: [0., 1., 0.],
            at: Instant::now(),
        });
        assert!(!aim(&mut data));
        data[0..8].copy_from_slice(&4u64.to_le_bytes());
        assert!(aim(&mut data));
        assert_eq!(&data[0x20..0x28], &10u64.to_le_bytes());
        assert_eq!(&data[0x74..0x78], &(-1f32).to_le_bytes());
        assert!(!aim(&mut data));
    }
    #[test]
    fn stale_share_not_charged() {
        let now = Instant::now();
        let mut p = Peer {
            credit: 200,
            loss: Some(now - Duration::from_secs(3)),
            notice: Some(now),
            debit: 50,
            ..Default::default()
        };
        assert_eq!(p.reconcile(now), 0);
    }
}
