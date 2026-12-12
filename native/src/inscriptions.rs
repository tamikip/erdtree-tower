// 将负重和三项上限固定在第一行，避免按负重更新「致命舞步」时反复摘掉负重加成。
use std::sync::Mutex;
use eldenring::cs::{ChrIns, ChrInsExt, SoloParamRepository, SpEffectParam};
use fromsoftware_shared::FromStatic;
use erdtree_tower::inscription::Modifiers;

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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fatal_dance_cannot_cycle_marching_load_or_health() {
        use erdtree_tower::{embers::fatal_dance_stamina_cost_rate,inscription::Inscriptions,law::Law};
        assert!(Law::parse("2ZYFZFZZW").unwrap().burden());
        let mut base=Inscriptions{learned_traits:vec![6],equipped_traits:vec![6],..Default::default()}.modifiers();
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
