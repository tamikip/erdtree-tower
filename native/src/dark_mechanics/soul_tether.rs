use super::{
    ChrInsExt, FieldInsHandle, IN_CONVERGENCE, Instant, Mutex, Ordering, WorldChrMan, handle_bits,
};
use std::sync::atomic::AtomicBool;

const ATTACK: i32 = 62900;
const CURSE: i32 = 1622400;
const RECOVERY: i32 = 1622415;
static ACTIVE: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<State> = Mutex::new(State {
    owner: None,
    targets: Vec::new(),
    damage: 0,
});

struct Target {
    handle: FieldInsHandle,
    since: Instant,
    confirmed: bool,
    killed: bool,
}

#[derive(Default)]
struct State {
    owner: Option<(u64, i32)>,
    targets: Vec<Target>,
    damage: i32,
}

impl State {
    fn hit(
        &mut self,
        attacker: Option<u64>,
        target: FieldInsHandle,
        atk: i32,
        damage: i32,
        dead: bool,
    ) {
        let Some((owner, _)) = self.owner else { return };
        if handle_bits(target) == owner {
            return;
        }
        if let Some(t) = self
            .targets
            .iter_mut()
            .find(|t| handle_bits(t.handle) == handle_bits(target))
        {
            if t.confirmed {
                self.damage = self.damage.saturating_add(damage);
                t.killed |= dead;
            } else if atk == ATTACK && attacker == Some(owner) {
                t.since = Instant::now();
            }
        } else if !dead && atk == ATTACK && attacker == Some(owner) {
            self.targets.push(Target {
                handle: target,
                since: Instant::now(),
                confirmed: false,
                killed: false,
            });
        }
    }

    fn poll(
        &mut self,
        owner: Option<(u64, i32)>,
        now: Instant,
        mut cursed: impl FnMut(&FieldInsHandle) -> Option<bool>,
    ) -> (i32, usize) {
        if owner.is_none() || self.owner != owner {
            self.targets.clear();
            self.owner = owner;
            self.damage = 0;
            return (0, 0);
        }
        let mut ended = 0;
        self.targets.retain_mut(|t| {
            let status = if t.killed {
                Some(false)
            } else {
                cursed(&t.handle)
            };
            match status {
                Some(true) => {
                    t.confirmed = true;
                    true
                }
                Some(false) if t.confirmed => {
                    ended += 1;
                    false
                }
                Some(false) => now.saturating_duration_since(t.since).as_millis() < 500,
                None => false,
            }
        });
        // 原版未给出持续吸血比例，按实际扣血的 1% 累计小额伤害。
        let heal = self.damage / 100;
        self.damage = if self.targets.is_empty() {
            0
        } else {
            self.damage % 100
        };
        (heal, ended)
    }
}

pub(crate) fn hit(
    attacker: Option<FieldInsHandle>,
    target: FieldInsHandle,
    atk: i32,
    damage: i32,
    dead: bool,
) {
    if !IN_CONVERGENCE.load(Ordering::Relaxed) || (atk != ATTACK && !ACTIVE.load(Ordering::Acquire))
    {
        return;
    }
    if let Ok(mut state) = STATE.lock() {
        state.hit(attacker.map(handle_bits), target, atk, damage, dead);
        ACTIVE.store(!state.targets.is_empty(), Ordering::Release);
    }
}

pub(super) fn sync(world: &mut WorldChrMan, now: Instant) {
    if !IN_CONVERGENCE.load(Ordering::Relaxed) {
        return;
    }
    let owner = world
        .main_player
        .as_ref()
        .filter(|p| {
            p.chr_ins.modules.data.hp > 0
                && !p.chr_ins.chr_flags1c5.death_flag()
                && i32::from(p.current_block_id) >= 0
        })
        .map(|p| {
            (
                handle_bits(p.chr_ins.field_ins_handle),
                i32::from(p.current_block_id),
            )
        });
    let Ok(mut state) = STATE.lock() else { return };
    let (heal, ended) = state.poll(owner, now, |h| {
        let c = world.chr_ins_by_handle(h)?;
        Some(
            c.modules.data.hp > 0
                && !c.chr_flags1c5.death_flag()
                && c.special_effect.entries().any(|e| e.param_id == CURSE),
        )
    });
    ACTIVE.store(!state.targets.is_empty(), Ordering::Release);
    drop(state);
    if heal == 0 && ended == 0 {
        return;
    }
    let Some(player) = world.main_player.as_mut() else {
        return;
    };
    let data = &mut player.chr_ins.modules.data;
    if heal > 0 && data.hp > 0 && data.hp < data.max_hp {
        data.hp = data.hp.saturating_add(heal).min(data.max_hp);
    }
    for _ in 0..ended {
        player.chr_ins.apply_speffect(RECOVERY, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eldenring::cs::{BlockId, FieldInsSelector};

    #[test]
    fn only_confirmed_local_tethers_pay_once_even_when_refreshed() {
        let h = FieldInsHandle {
            selector: FieldInsSelector(7),
            block_id: BlockId::from(-1),
        };
        let mut s = State::default();
        let owner = Some((1, 2));
        let now = Instant::now();
        s.poll(owner, now, |_| None);
        s.hit(Some(2), h, ATTACK, 100, false);
        assert!(s.targets.is_empty());
        s.hit(Some(1), h, ATTACK, 100, false);
        assert_eq!(s.poll(owner, now, |_| Some(false)), (0, 0));
        s.poll(owner, now, |_| Some(true));
        s.hit(Some(1), h, ATTACK, 40, false);
        s.hit(Some(2), h, 5, 65, false);
        assert_eq!(s.poll(owner, now, |_| Some(true)), (1, 0));
        assert_eq!(s.poll(owner, now, |_| Some(false)), (0, 1));
        assert_eq!(s.poll(owner, now, |_| Some(false)), (0, 0));
    }

    #[test]
    fn death_pays_but_unload_warp_and_unconfirmed_hits_do_not() {
        let h = FieldInsHandle {
            selector: FieldInsSelector(7),
            block_id: BlockId::from(-1),
        };
        for mode in 0..4 {
            let mut s = State::default();
            let owner = Some((1, 2));
            let now = Instant::now();
            s.poll(owner, now, |_| None);
            s.hit(Some(1), h, ATTACK, 1, false);
            s.poll(owner, now, |_| Some(mode != 3));
            if mode == 0 {
                s.hit(None, h, 3, 100, true);
            }
            let next = if mode == 1 { Some((1, 3)) } else { owner };
            let result = s.poll(next, now + std::time::Duration::from_secs(1), |_| {
                (mode != 2).then_some(false)
            });
            assert_eq!(result, if mode == 0 { (1, 1) } else { (0, 0) });
            assert!(s.targets.is_empty());
        }
    }
}
