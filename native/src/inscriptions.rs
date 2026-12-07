// 局外铭刻运行时同步：将当前角色已装配的「跨职业特质 + 黄金树核心 + 超载风险」汇总后写入
// SpEffectParam 9670150/9670151（双行轮换，避免同帧修改在身效果不刷新）并在旅程进行中持续施加。
use std::sync::Mutex;
use eldenring::cs::{ChrIns, ChrInsExt, SoloParamRepository, SpEffectParam};
use fromsoftware_shared::FromStatic;
use erdtree_tower::{Phase, Run, inscription::Modifiers};

pub const SLOTS: [i32; 2] = [9670150, 9670151];

static ACTIVE: Mutex<Modifiers> = Mutex::new(Modifiers::NEUTRAL);

/// 刷新当前角色的局外铭刻缓存（进入角色、开局或档案修改铭刻后调用）
pub fn refresh(owner: (u32, i32)) -> Modifiers {
    let m = super::legacy::load(owner).inscription_modifiers();
    if let Ok(mut guard) = ACTIVE.lock() {
        *guard = m;
    }
    m
}

pub fn current() -> Modifiers {
    ACTIVE.lock().map(|g| *g).unwrap_or_default()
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
        && eq_f(row.stamina_attack_rate(), m.stamina_attack_rate)
        && eq_f(row.slash_damage_cut_rate(), m.phys_taken_rate)
        && eq_f(row.magic_damage_cut_rate(), m.elem_taken_rate)
        && eq_f(row.change_hp_estus_flask_correct_rate(), m.flask_heal_rate)
        && eq_f(row.change_mp_estus_flask_correct_rate(), m.fp_flask_rate)
        && eq_f(row.consume_stamina_rate(), m.stamina_cost_rate)
        && eq_f(row.arts_consumption_rate(), m.arts_cost_rate)
        && eq_f(row.magic_consumption_rate(), m.spell_cost_rate)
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
    row.set_stamina_attack_rate(m.stamina_attack_rate);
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
    row.set_miracle_consumption_rate(m.spell_cost_rate);
    row.set_change_poison_resist_point(m.resist_point);
    row.set_change_disease_resist_point(m.resist_point);
    row.set_change_blood_resist_point(m.resist_point);
    row.set_change_curse_resist_point(m.resist_point);
    row.set_change_freeze_resist_point(m.resist_point);
    row.set_change_sleep_resist_point(m.resist_point);
    row.set_change_madness_resist_point(m.resist_point);
    row.set_have_soul_rate(m.rune_gain_rate);
}

/// 每帧同步：仅在旅程进行中挂上铭刻效果，死亡/通关/大赐福自动摘除
pub fn sync(chr: &mut ChrIns, run: Option<&Run>) {
    let active = run.is_some_and(|r| !matches!(r.phase, Phase::Dead | Phase::Won));
    let m = current();
    let present: Vec<i32> = chr.special_effect.entries().map(|e| e.param_id).collect();
    if !active || m.is_neutral() {
        for id in SLOTS {
            if present.contains(&id) {
                chr.remove_speffect(id);
            }
        }
        return;
    }
    let Ok(params) = (unsafe { SoloParamRepository::instance_mut() }) else { return };
    if let Some(id) = SLOTS.iter().copied().find(|&id| {
        present.contains(&id) && params.get::<SpEffectParam>(id as u32).is_some_and(|r| matches_row(r, &m))
    }) {
        for other in SLOTS {
            if other != id && present.contains(&other) {
                chr.remove_speffect(other);
            }
        }
        return;
    }
    let Some(free) = SLOTS.into_iter().find(|id| !present.contains(id)) else {
        for id in SLOTS {
            if present.contains(&id) {
                chr.remove_speffect(id);
            }
        }
        return;
    };
    let Some(row) = params.get_mut::<SpEffectParam>(free as u32) else { return };
    write_row(row, &m);
    for id in SLOTS {
        if id != free && present.contains(&id) {
            chr.remove_speffect(id);
        }
    }
    chr.apply_speffect(free, false);
}
