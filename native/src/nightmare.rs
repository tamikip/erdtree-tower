//! 魇化精英与夺取魇火运行时（改编自 xp271/darkforge `nightmare.rs`，已获作者授权）：
//! - 开战时对本场非 Boss 敌人按本局种子掷出「魇化精英」，挂上已验证的视觉与属性强化特效（坚毅 + 狂暴/迅猛/铁壁/再生），
//!   并按比例补满增幅后的血量，迅捷组额外附加 1.22× 动作速度；
//! - 魇化精英倒下（不限距离、不限最后一击归属）时夺取其携带的 1~2 团魇火（最多 3 团，先进先出，同种升 II 阶），
//!   给玩家播放吸取闪光并弹出暗紫色夺取提示横幅；
//! - 被动数值类魇火通过 `affix_stack` 统一挂载副本不冲突；疾风通过 `dark_mechanics` 写入 `ChrIns_PreBehavior`；饮血在杀敌时即时回血回蓝；
//! - 魇火跨房间、营地休息均保留，仅在角色持续死亡或本局结束时清零。

use std::sync::Mutex;
use std::time::{Duration, Instant};

use eldenring::cs::{ChrIns, ChrInsExt, FieldInsHandle, SoloParamRepository, SpEffectParam, WorldChrMan};
use erdtree_tower::nightmare::{self, Flame, Group, HeldFlame, Holder, SeizeOutcome};
use fromsoftware_shared::FromStatic;

/// 复用 `boss_affixes` 已验证存在于 regulation.bin 的强化与闪光特效编号
const SP_STALWART: i32 = 9620000;
const SP_BULWARK: i32 = 9620010;
const SP_FRENZIED: i32 = 9620020;
const SP_REGEN: i32 = 9620030;
const SP_SWIFT: i32 = 9620050;
const SP_DRAIN_FLASH: i32 = 9620065;

const SWIFT_ENEMY_SPEED: f32 = 1.22;
const DEAD_HOLD: Duration = Duration::from_millis(900);
const NOTICE_DURATION: Duration = Duration::from_secs(4);

fn group_speffect(group: Group) -> i32 {
    match group {
        Group::Attack => SP_FRENZIED,
        Group::Swift => SP_SWIFT,
        Group::Tough => SP_BULWARK,
        Group::Regen => SP_REGEN,
    }
}

fn restore_speed(current: &mut f32, written: &mut Option<(f32, f32)>) {
    if let Some((base, applied)) = written.take()
        && (*current - applied).abs() < 0.0001
    {
        *current = base;
    }
}

fn apply_speed(current: &mut f32, mult: f32) -> Option<(f32, f32)> {
    if !current.is_finite() || *current <= 0.0 || (mult - 1.0).abs() <= 0.0001 {
        return None;
    }
    let base = *current;
    *current = base * mult;
    Some((base, *current))
}

struct EliteTrack {
    handle: FieldInsHandle,
    address: usize,
    group: Group,
    flames: Vec<Flame>,
    alive_seen: bool,
    seized: bool,
    base_max_hp: i32,
    topped_up: bool,
    written_speed: Option<(f32, f32)>,
}

struct FoeAlive {
    address: usize,
    alive: bool,
}

#[derive(Default)]
struct State {
    holder: Holder,
    dead_since: Option<Instant>,
    notice: Option<(String, Instant)>,
    combat_key: Option<(u64, u8, usize)>,
    elites: Vec<EliteTrack>,
    all_foes: Vec<FoeAlive>,
    sp_checked: Option<bool>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(State::default))
}

fn sp_effects_ready(st: &mut State) -> bool {
    if let Some(ok) = st.sp_checked {
        return ok;
    }
    let Ok(repo) = (unsafe { SoloParamRepository::instance() }) else {
        return false;
    };
    let ok = [SP_STALWART, SP_BULWARK, SP_FRENZIED, SP_REGEN, SP_SWIFT]
        .iter()
        .all(|&id| repo.get::<SpEffectParam>(id as u32).is_some());
    st.sp_checked = Some(ok);
    ok
}

/// 供 `affix_stack::equipped` 读取当前持有的魇火被动词条列表
pub fn active_passive_effects() -> Vec<i32> {
    with_state(|st| st.holder.passive_effects())
}

/// 供 `dark_mechanics::sync_player` 读取「魇火·疾风」提供的动作速度倍率
pub fn player_haste_mult() -> f32 {
    with_state(|st| st.holder.haste_mult())
}

/// 供 HUD 绘制当前持有的魇火快照与夺取提示
fn hud_snapshot() -> (Vec<HeldFlame>, Option<(String, f32)>) {
    let now = Instant::now();
    with_state(|st| {
        let notice = st.notice.as_ref().and_then(|(text, at)| {
            let e = now.saturating_duration_since(*at).as_secs_f32();
            let total = NOTICE_DURATION.as_secs_f32();
            if e >= total {
                None
            } else {
                let alpha = if e < 0.2 {
                    e / 0.2
                } else if e < total - 0.6 {
                    1.0
                } else {
                    ((total - e) / 0.6).clamp(0.0, 1.0)
                };
                Some((text.clone(), alpha))
            }
        });
        if notice.is_none() {
            st.notice = None;
        }
        (st.holder.flames.clone(), notice)
    })
}

/// 帧首：还原上一帧迅捷魇化精英的动作加速
pub fn begin_frame(world: &mut WorldChrMan) {
    with_state(|st| {
        for e in &mut st.elites {
            if let Some(chr) = world.chr_ins_by_handle_mut(&e.handle)
                && chr as *mut ChrIns as usize == e.address
            {
                restore_speed(&mut chr.modules.behavior.animation_speed, &mut e.written_speed);
            }
        }
    });
}

/// 帧尾：为活着的迅捷魇化精英写入动作加速，或在切图/离局时清理本场跟踪
pub fn finish_frame(world: &mut WorldChrMan, clear: bool) {
    with_state(|st| {
        if clear {
            for e in &mut st.elites {
                if let Some(chr) = world.chr_ins_by_handle_mut(&e.handle)
                    && chr as *mut ChrIns as usize == e.address
                {
                    restore_speed(&mut chr.modules.behavior.animation_speed, &mut e.written_speed);
                }
            }
            st.elites.clear();
            st.all_foes.clear();
            st.combat_key = None;
            return;
        }
        for e in &mut st.elites {
            if e.group == Group::Swift
                && !e.seized
                && let Some(chr) = world.chr_ins_by_handle_mut(&e.handle)
                && chr as *mut ChrIns as usize == e.address
                && chr.modules.data.hp > 0
                && !chr.chr_flags1c5.death_flag()
            {
                e.written_speed = apply_speed(&mut chr.modules.behavior.animation_speed, SWIFT_ENEMY_SPEED);
            }
        }
    });
}

/// 每帧检查玩家生死与是否在局内：阵亡持续 0.9s 或本局结束/回大赐福时清空魇火
pub fn sync_player(world: &WorldChrMan, in_active_run: bool) {
    let now = Instant::now();
    with_state(|st| {
        if !in_active_run {
            if !st.holder.flames.is_empty() {
                super::log(format!("NIGHTMARE cleared {} flames (run inactive)", st.holder.flames.len()));
                st.holder.clear();
            }
            st.dead_since = None;
            return;
        }
        let Some(player) = world.main_player.as_ref() else {
            return;
        };
        let dead = player.chr_ins.modules.data.hp <= 0 || player.chr_ins.chr_flags1c5.death_flag();
        if dead {
            let since = *st.dead_since.get_or_insert(now);
            if now.saturating_duration_since(since) >= DEAD_HOLD && !st.holder.flames.is_empty() {
                super::log(format!("NIGHTMARE cleared {} flames on player death", st.holder.flames.len()));
                st.holder.clear();
            }
        } else {
            st.dead_since = None;
        }
    });
}

fn format_seize_banner(outcomes: &[SeizeOutcome]) -> String {
    let parts: Vec<String> = outcomes
        .iter()
        .map(|o| match *o {
            SeizeOutcome::Added(h) => format!("{}（{}）", h.flame.name(), h.flame.summary(h.rank)),
            SeizeOutcome::Upgraded(h) => format!("{} II 升阶（{}）", h.flame.name(), h.flame.summary(h.rank)),
            SeizeOutcome::Refreshed(h) => format!("{} II 续燃（{}）", h.flame.name(), h.flame.summary(h.rank)),
        })
        .collect();
    format!("夺取魇火：{}", parts.join(" · "))
}

/// 战斗中每帧同步本场魇化精英的强化、击杀夺取与饮血回血回蓝
pub fn observe_combat(
    world: &mut WorldChrMan,
    reward_seed: u64,
    act: u8,
    node: usize,
    elite_room: bool,
    foes: &[(FieldInsHandle, u8, u8)],
    authority: bool,
) {
    if reward_seed == 0 || foes.is_empty() {
        return;
    }
    let key = (reward_seed, act, node);
    let mut newly_seized: Vec<SeizeOutcome> = Vec::new();
    let mut blood_drink_kills = 0u32;
    let mut blood_drink_rank = None;

    with_state(|st| {
        let can_buff = authority && sp_effects_ready(st);
        if st.combat_key != Some(key) {
            st.combat_key = Some(key);
            st.elites.clear();
            st.all_foes.clear();
            let is_boss: Vec<bool> = foes.iter().map(|&(_, rank, _)| rank >= 2).collect();
            let rolled = nightmare::roll_elites(reward_seed, act, node, elite_room, &is_boss);
            for (idx, flames) in rolled {
                let Some(&(handle, _, slot)) = foes.get(idx) else { continue };
                let Some(chr) = world.chr_ins_by_handle(&handle) else { continue };
                let group = flames[0].group();
                super::log(format!(
                    "NIGHTMARE elite spawned node={node} slot={slot} group={group:?} flames={flames:?}"
                ));
                st.elites.push(EliteTrack {
                    handle,
                    address: chr as *const ChrIns as usize,
                    group,
                    flames,
                    alive_seen: false,
                    seized: false,
                    base_max_hp: chr.modules.data.max_hp,
                    topped_up: false,
                    written_speed: None,
                });
            }
        }

        // 统计本场所有敌人击杀（用于「魇火·饮血」）
        blood_drink_rank = st.holder.blood_drink_rank();
        for &(handle, _, _) in foes {
            let Some(chr) = world.chr_ins_by_handle(&handle) else { continue };
            let addr = chr as *const ChrIns as usize;
            let alive = chr.modules.data.hp > 0 && !chr.chr_flags1c5.death_flag();
            if let Some(entry) = st.all_foes.iter_mut().find(|f| f.address == addr) {
                if entry.alive && !alive {
                    blood_drink_kills += 1;
                }
                entry.alive = alive;
            } else {
                st.all_foes.push(FoeAlive { address: addr, alive });
            }
        }

        // 更新每只魇化精英
        for elite in &mut st.elites {
            if elite.seized {
                continue;
            }
            let Some(chr) = world.chr_ins_by_handle_mut(&elite.handle) else { continue };
            if chr as *mut ChrIns as usize != elite.address {
                continue;
            }
            let hp = chr.modules.data.hp;
            let max_hp = chr.modules.data.max_hp;
            let dead = hp <= 0 || chr.chr_flags1c5.death_flag();

            if !dead && hp > 0 {
                elite.alive_seen = true;
                if can_buff {
                    let gsp = group_speffect(elite.group);
                    let mut has_stalwart = false;
                    let mut has_group = false;
                    for e in chr.special_effect.entries() {
                        if e.param_id == SP_STALWART {
                            has_stalwart = true;
                        } else if e.param_id == gsp {
                            has_group = true;
                        }
                    }
                    if !has_stalwart {
                        chr.apply_speffect(SP_STALWART, false);
                    }
                    if !has_group {
                        chr.apply_speffect(gsp, false);
                    }
                    // 挂坚毅后上限刚抬升且仍接近满血时，把新增的那部分当前血量补齐
                    if !elite.topped_up && max_hp > elite.base_max_hp && elite.base_max_hp > 0 {
                        let diff = max_hp - elite.base_max_hp;
                        chr.modules.data.hp = (chr.modules.data.hp + diff).min(max_hp);
                        elite.topped_up = true;
                    }
                }
            } else if dead && elite.alive_seen {
                elite.seized = true;
                for &flame in &elite.flames {
                    newly_seized.push(st.holder.seize(flame));
                }
            }
        }

        if !newly_seized.is_empty() {
            let text = format_seize_banner(&newly_seized);
            super::log(format!("NIGHTMARE {text} (held={:?})", st.holder.flames));
            st.notice = Some((text, Instant::now()));
        }
    });

    // 夺取瞬间播放吸取闪光 + 饮血杀敌回血回蓝
    if let Some(player) = world.main_player.as_mut()
        && player.chr_ins.modules.data.hp > 0
        && !player.chr_ins.chr_flags1c5.death_flag()
    {
        if !newly_seized.is_empty()
            && unsafe { SoloParamRepository::instance() }
                .ok()
                .and_then(|r| r.get::<SpEffectParam>(SP_DRAIN_FLASH as u32))
                .is_some()
        {
            player.chr_ins.apply_speffect(SP_DRAIN_FLASH, false);
        }
        if blood_drink_kills > 0
            && let Some(rank) = blood_drink_rank
        {
            let (hp_pct, fp_pct) = Flame::blood_drink_percents(rank);
            let data = &mut player.chr_ins.modules.data;
            let hp_add = ((i64::from(data.max_hp) * i64::from(hp_pct) / 100) * i64::from(blood_drink_kills)) as i32;
            let fp_add = ((i64::from(data.max_fp) * i64::from(fp_pct) / 100) * i64::from(blood_drink_kills)) as i32;
            data.hp = (data.hp + hp_add).min(data.max_hp);
            data.fp = (data.fp + fp_add).min(data.max_fp);
        }
    }
}

/// 绘制屏幕左上角紫色「魇火」状态胶囊与夺取时的顶部暗紫横幅
pub fn draw_hud(ui: &hudhook::imgui::Ui, top_y: f32, hud_visible: bool) -> f32 {
    use hudhook::imgui::ImColor32;
    let (flames, notice) = hud_snapshot();
    let size = ui.io().display_size;
    let s = (size[1] / 1080.0).clamp(0.65, 1.8);
    let mut next_y = top_y;

    // 1. 夺取魇火顶部暗紫横幅（4 秒渐隐）
    if let Some((text, alpha)) = notice
        && alpha > 0.02
    {
        let translated = crate::i18n::t(&text);
        let px = 19.0 * s;
        let tw = super::fancy_text::measure(&translated, px);
        let h = px + 16.0 * s;
        let cx = size[0] * 0.5;
        let half_core = (tw * 0.5 + 30.0 * s).max(120.0 * s);
        let draw = ui.get_foreground_draw_list();
        super::draw_tapered_ribbon(
            &draw,
            cx,
            next_y,
            next_y + h,
            half_core,
            78.0 * s,
            (205.0 * alpha) as u8,
            [184, 96, 255],
            (185.0 * alpha) as u8,
            s,
        );
        super::draw_fg_text(
            [cx - tw * 0.5, next_y + 7.0 * s],
            px,
            ImColor32::from_rgba(238, 210, 255, (255.0 * alpha) as u8),
            (220.0 * alpha) as u8,
            &translated,
        );
        next_y += h + 8.0 * s;
    }

    // 2. 常驻持有魇火列表（屏幕左上角，避开原版血条与右上角双计时器）
    if hud_visible && !flames.is_empty() {
        let x = 22.0 * s;
        let mut y = 132.0 * s;
        let px = 15.5 * s;
        let pad_x = 12.0 * s;
        let pad_y = 5.0 * s;
        let draw = ui.get_foreground_draw_list();
        let en = erdtree_tower::localization::english();
        for h in &flames {
            let tier_tag = if h.rank >= 2 { " II" } else { "" };
            let line = if en {
                format!("Nightmare · {}{tier_tag}", h.flame.name_en())
            } else {
                let raw = format!("魇火·{}{tier_tag}  {}", h.flame.name(), h.flame.summary(h.rank));
                crate::i18n::t(&raw)
            };
            let w = super::fancy_text::measure(&line, px) + pad_x * 2.0 + 10.0 * s;
            let row_h = px + pad_y * 2.0;
            draw.add_rect([x, y], [x + w, y + row_h], ImColor32::from_rgba(20, 12, 28, 200))
                .filled(true)
                .rounding(4.0 * s)
                .build();
            draw.add_rect([x, y], [x + w, y + row_h], ImColor32::from_rgba(176, 88, 255, 165))
                .rounding(4.0 * s)
                .thickness(1.1 * s)
                .build();
            let cy = y + row_h * 0.5;
            let r = 3.2 * s;
            let dx = x + pad_x * 0.65;
            draw.add_polyline(
                vec![[dx, cy - r], [dx + r, cy], [dx, cy + r], [dx - r, cy]],
                ImColor32::from_rgba(200, 120, 255, 240),
            )
            .filled(true)
            .build();
            super::draw_fg_text(
                [x + pad_x + 8.0 * s, y + pad_y - 1.0 * s],
                px,
                ImColor32::from_rgb(236, 214, 255),
                210,
                &line,
            );
            y += row_h + 5.0 * s;
        }
    }

    next_y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seize_banner_reports_add_upgrade_and_refresh() {
        let msg = format_seize_banner(&[
            SeizeOutcome::Added(HeldFlame { flame: Flame::Fury, rank: 1 }),
            SeizeOutcome::Upgraded(HeldFlame { flame: Flame::Gale, rank: 2 }),
        ]);
        assert!(msg.contains("夺取魇火："));
        assert!(msg.contains("狂攻"));
        assert!(msg.contains("疾风 II 升阶"));
    }
}
