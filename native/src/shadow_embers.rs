use eldenring::cs::{
    BehaviorParam_PC, ChrAsmHand, ChrIns, EquipParamWeapon, FieldInsHandle, PlayerIns,
    SoloParamRepository, WorldChrMan,
};
use erdtree_tower::{Class, Run, embers::Ember};
use fromsoftware_shared::FromStatic;
use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

static ACTIVE: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<Option<State>> = Mutex::new(None);
const SECOND: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Windows {
    critical: bool,
    ward: Option<Instant>,
    step: Option<Instant>,
    moon: Option<Instant>,
    combo: u8,
    last: Option<Instant>,
    mirror: Option<Instant>,
    rolling: bool,
    back: bool,
}
impl Windows {
    fn release(&mut self, now: Instant, attacker: bool, throwing: bool) -> bool {
        if attacker {
            self.critical = true;
        }
        if !self.critical || attacker || throwing {
            return false;
        }
        self.critical = false;
        self.ward = Some(now + 3 * SECOND);
        true
    }
    fn strike(&mut self, now: Instant, dual: bool) -> (u8, bool, bool) {
        if !dual
            || self
                .last
                .is_none_or(|t| now.duration_since(t) >= 3 * SECOND)
        {
            self.combo = 0;
        }
        if dual {
            self.combo = (self.combo + 1).min(10);
            self.last = Some(now);
        }
        (
            self.combo,
            self.step.take().is_some_and(|t| now < t),
            self.moon.take().is_some_and(|t| now < t),
        )
    }
}
struct State {
    owner: FieldInsHandle,
    addr: usize,
    x: f32,
    z: f32,
    win: Windows,
    dual: bool,
    kill: bool,
    poise: Option<FieldInsHandle>,
    burst: Option<[f32; 3]>,
}
pub fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}
pub fn ward(addr: usize) -> bool {
    active()
        && STATE.try_lock().is_ok_and(|g| {
            g.as_ref()
                .is_some_and(|s| s.addr == addr && s.win.ward.is_some_and(|t| Instant::now() < t))
        })
}
pub fn mirror(run: &Run) -> bool {
    run.has_class_passive(Class::Samurai) && run.embers.contains(&Ember::ShadowMirror)
}
pub fn burst(pos: Option<[f32; 3]>) -> Option<[f32; 3]> {
    let mut guard = STATE.lock().ok()?;
    std::mem::replace(&mut guard.as_mut()?.burst, pos)
}
pub fn poise(by: FieldInsHandle, target: FieldInsHandle) -> bool {
    active()
        && STATE.try_lock().is_ok_and(|mut g| {
            g.as_mut()
                .is_some_and(|s| s.owner == by && s.poise.take() == Some(target))
        })
}
fn dual(p: &PlayerIns) -> bool {
    if crate::dark_mechanics::grip_two_handed(p) != Some(false) {
        return false;
    }
    let Ok(params) = (unsafe { SoloParamRepository::instance() }) else {
        return false;
    };
    let [l, r] = [ChrAsmHand::Left, ChrAsmHand::Right].map(|h| {
        let id = p.chr_asm.equipment_param_ids[p.chr_asm.equipment.active_weapon_slot(h) as usize];
        if id <= 0 {
            return None;
        }
        params
            .get::<EquipParamWeapon>(id as u32)
            .or_else(|| params.get::<EquipParamWeapon>((id / 100 * 100) as u32))
            .map(|w| w.wep_type())
    });
    l == r && matches!(l, Some(1..=49 | 87..=95))
}
pub fn sync(world: &mut WorldChrMan, run: Option<&Run>) {
    let Some((r, p)) = run
        .filter(|r| r.has_class_passive(Class::Samurai))
        .zip(world.main_player.as_mut())
        .filter(|(_, p)| p.chr_ins.modules.data.hp > 0)
    else {
        if ACTIVE.swap(false, Ordering::AcqRel)
            && let Ok(mut g) = STATE.lock()
        {
            *g = None;
        }
        return;
    };
    let has = |e| r.embers.contains(&e);
    let paired = has(Ember::ShadowDance) && dual(p);
    let c = &mut p.chr_ins;
    let owner = c.field_ins_handle;
    let addr = std::ptr::from_ref(c) as usize;
    let Ok(mut guard) = STATE.lock() else { return };
    if guard
        .as_ref()
        .is_none_or(|s| s.owner != owner || s.addr != addr)
    {
        *guard = Some(State {
            owner,
            addr,
            x: 0.,
            z: 0.,
            win: Windows::default(),
            dual: false,
            kill: false,
            poise: None,
            burst: None,
        });
    }
    let Some(s) = guard.as_mut() else { return };
    s.poise = None;
    s.x = c.modules.physics.position.0;
    s.z = c.modules.physics.position.2;
    s.dual = paired;
    s.kill = has(Ember::ShadowKill);
    let w = &mut s.win;
    if !paired {
        w.combo = 0;
        w.last = None;
    }
    let now = Instant::now();
    let input = &c.modules.action_request.action_requests;
    let dodge = crate::dark_mechanics::vanilla_dodging();
    let back = input.backstep() || (w.back && dodge && !input.rolling());
    let roll = !back && (input.rolling() || (w.rolling && dodge));
    if roll && !w.rolling && has(Ember::ShadowMirror) && w.mirror.is_none_or(|t| now >= t) {
        let ph = &c.modules.physics;
        let x = ph.position;
        crate::fool::queue_echo(
            2100,
            [x.0, x.1, x.2],
            2.0 * ph.orientation.1.atan2(ph.orientation.3),
        );
        w.mirror = Some(now + 10 * SECOND);
    }
    if !roll && !back && (w.rolling || w.back) {
        w.step = Some(now + 2 * SECOND);
        w.moon = (has(Ember::ShadowMoon) && w.rolling).then_some(now + SECOND);
    }
    w.rolling = roll;
    w.back = back;
    if has(Ember::ShadowVoid) {
        let attacker = c
            .modules
            .action_flag
            .action_modifiers_flags
            .invincible_during_throw_attacker();
        let throwing = unsafe {
            std::ptr::addr_of!(c.modules.throw.throw_node.throw_state)
                .cast::<u32>()
                .read()
        } == 3;
        if w.release(now, attacker, throwing) {
            c.modules.data.stamina = c.modules.data.max_stamina;
        }
    } else {
        w.critical = false;
        w.ward = None;
    }
    ACTIVE.store(true, Ordering::Release);
}
fn behind(dx: f32, dz: f32, yaw: f32) -> bool {
    dx * yaw.sin() + dz * yaw.cos() > 0.5 * dx.hypot(dz)
}
pub fn damage(hit: &crate::damage::Hit, c: &ChrIns, value: i32) -> i32 {
    if value <= 0 || matches!(c.team_type, 0..=5 | 19 | 26 | 47) {
        return value;
    }
    let Ok(mut g) = STATE.try_lock() else {
        return value;
    };
    let Some(s) = g.as_mut().filter(|s| Some(s.owner) == hit.attacker) else {
        return value;
    };
    let mut bonus = 0;
    if s.kill
        && c.modules.data.max_hp > 0
        && i64::from(hit.hp_before) * 10 > i64::from(c.modules.data.max_hp) * 9
    {
        bonus += 60;
    }
    let pos = c.modules.physics.position;
    let q = c.modules.physics.orientation;
    if behind(s.x - pos.0, s.z - pos.2, 2.0 * q.1.atan2(q.3)) {
        bonus += 20;
    }
    let melee = unsafe { SoloParamRepository::instance() }
        .ok()
        .and_then(|p| p.get::<BehaviorParam_PC>(hit.behavior as u32))
        .is_some_and(|b| b.ref_type() == 0 && b.ref_id() == hit.atk && hit.atk > 0);
    if melee {
        let (n, step, moon) = s.win.strike(Instant::now(), s.dual);
        bonus += 5 * i32::from(n);
        if step {
            bonus += 30;
            s.poise = Some(hit.target);
        }
        if moon {
            bonus += 40;
        }
    }
    ((value as i64 * (100 + bonus) as i64 + 50) / 100).min(i32::MAX as i64) as i32
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shadow_release_excludes_throw_and_invincibility() {
        let mut w = Windows::default();
        let t = Instant::now();
        assert!(!w.release(t, false, true));
        assert!(!w.release(t, true, true));
        assert!(!w.release(t + 5 * SECOND, false, true));
        assert!(w.ward.is_none());
        assert!(w.release(t + 6 * SECOND, false, false));
        assert!(!w.release(t + 7 * SECOND, false, false));
        assert_eq!(w.ward, Some(t + 9 * SECOND));
    }
    #[test]
    fn shadow_combo_step_and_rear() {
        let t = Instant::now();
        let mut w = Windows {
            step: Some(t + 2 * SECOND),
            moon: Some(t + SECOND),
            ..Default::default()
        };
        assert_eq!(w.strike(t, true), (1, true, true));
        for i in 2..=12 {
            assert_eq!(w.strike(t, true), (i.min(10), false, false));
        }
        assert_eq!(w.strike(t + 3 * SECOND, true).0, 1);
        assert_eq!(w.strike(t + 3 * SECOND, false).0, 0);
        assert!(behind(0., 1., 0.));
        assert!(!behind(0., -1., 0.));
    }
}
