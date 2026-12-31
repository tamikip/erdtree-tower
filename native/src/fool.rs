//! 内置职业「愚者」（`tower:fool` · 窃影幻化）：
//! - 击败任意敌人（含原版、22 位褪色者 NPC 及拓展包全部 184 只怪物）时自动收录其「影牌」（上限 6 张，持久化到 `run.extensions.custom_state["tower:fool_deck"]`）。
//! - 战斗中按 `V` 切牌、按 `B` 消耗专注唤出所选怪物的友方全招式幻影替身（`team_type = 47`，保留完整原版 AI 招式池），
//!   同时愚者本体进入 4 秒「虚影潜行」（半透明幽影 + 30% 减伤）。
//! - 替身由独立管理器维护，离场/胜负/重唤时自动遣散，不掉落卢恩与物品，不干扰胜利计数与联机同步。

use std::{
    collections::VecDeque,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use eldenring::cs::{
    ChrDebugSpawnRequest, ChrInsExt, FieldInsHandle, NpcThinkParam, SoloParamRepository, WorldChrMan,
};
use eldenring::rotation::Quaternion;
use erdtree_tower::{
    Class, NodeKind, Run, embers::Ember,
    plugin_api::MAX_CUSTOM_STATE_VALUE_BYTES,
};
use fromsoftware_shared::{F32Vector4, FromStatic};
use hudhook::imgui::{Condition, ImColor32, StyleVar, TextureId, Ui, WindowFlags};

use crate::enemies::Enemy;

pub const CLASS_ID: &str = "tower:fool";
const DECK_STATE_KEY: &str = "tower:fool_deck";
const MAX_DECK: usize = 6;

const PHANTOM_DURATION: Duration = Duration::from_secs(15);
const SUMMON_COOLDOWN: Duration = Duration::from_secs(6);
const VEIL_DURATION: Duration = Duration::from_secs(4);
const SPAWN_BIND_TIMEOUT: Duration = Duration::from_secs(12);
/// 愚者唤影替身专属实体标签：每帧清扫超时或切场后延迟落地的孤儿幻影怪。
pub const PHANTOM_ENTITY_TAG: i32 = 959_999_779;
const TOAST_DURATION: Duration = Duration::from_secs(4);
const HUD_SHOW_DURATION: Duration = Duration::from_secs(4);
const HUD_FADE_SECS: f32 = 0.55;

static PHANTOM_ACTIVE: AtomicBool = AtomicBool::new(false);
static VEIL_ACTIVE: AtomicBool = AtomicBool::new(false);
static LAST_CYCLE_AT: Mutex<Option<Instant>> = Mutex::new(None);
static TEXT_INPUT_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn veil_active() -> bool {
    VEIL_ACTIVE.load(Ordering::Acquire)
}

pub fn recent_cycle(window: Duration) -> bool {
    LAST_CYCLE_AT
        .try_lock()
        .ok()
        .and_then(|g| *g)
        .is_some_and(|t| t.elapsed() <= window)
}

fn mark_cycle_now() {
    if let Ok(mut g) = LAST_CYCLE_AT.lock() {
        *g = Some(Instant::now());
    }
}

#[derive(Clone, Copy, Debug)]
struct PhantomPower {
    handle: FieldInsHandle,
    atk_mult: f32,
    cut_mult: f32,
}

static LIVE_PHANTOM_POWER: Mutex<Vec<PhantomPower>> = Mutex::new(Vec::new());

pub fn phantom_active() -> bool {
    PHANTOM_ACTIVE.load(Ordering::Acquire)
}

pub fn is_phantom(handle: FieldInsHandle) -> bool {
    phantom_active() && LIVE_PHANTOM_POWER.lock().is_ok_and(|v| v.iter().any(|p| p.handle == handle))
}

pub fn active_phantom_handles() -> Vec<FieldInsHandle> {
    LIVE_PHANTOM_POWER.lock().map(|v| v.iter().map(|p| p.handle).collect()).unwrap_or_default()
}

fn publish_phantoms(active: &[ActivePhantom]) {
    if let Ok(mut live) = LIVE_PHANTOM_POWER.lock() {
        live.clear();
        live.extend(active.iter().map(|a| a.power));
        PHANTOM_ACTIVE.store(!live.is_empty(), Ordering::Release);
    }
}

pub fn scale_phantom_damage(hit: &crate::damage::Hit, damage: i32) -> i32 {
    if !phantom_active() || damage <= 0 {
        return damage;
    }
    let Ok(live) = LIVE_PHANTOM_POWER.lock() else { return damage };
    let Some(p) = live.iter().find(|p| hit.attacker == Some(p.handle) || hit.target == p.handle) else {
        return damage;
    };
    let handle = p.handle;
    if hit.attacker == Some(handle) && hit.target != handle {
        if p.atk_mult == 0.0 { return 0; }
        if (p.atk_mult - 1.0).abs() > 0.005 {
            return ((damage as f32) * p.atk_mult)
                .round()
                .clamp(1.0, (damage.saturating_mul(7)) as f32) as i32;
        }
    } else if hit.target == handle && hit.attacker != Some(handle) && (p.cut_mult - 1.0).abs() > 0.005 {
        return ((damage as f32) * p.cut_mult)
            .round()
            .clamp(1.0, (damage.saturating_mul(2)) as f32) as i32;
    }
    damage
}

const LOW_AGGRO: i32 = 296010;
const ECHO_DURATION: Duration = Duration::from_secs(5);

struct Echo {
    model: i32,
    pos: [f32; 3],
    yaw: f32,
    queued: Instant,
}

static ECHO: Mutex<Option<Echo>> = Mutex::new(None);

pub fn queue_echo(model: i32, pos: [f32; 3], yaw: f32) {
    if let Ok(mut q) = ECHO.lock() {
        *q = Some(Echo { model, pos, yaw, queued: Instant::now() });
    }
}

// 伤害回调只记账。下一次世界更新再改牌库、回复生命、向替身转移扣血。
#[derive(Default)]
struct Defense {
    player: usize,
    vessel: usize,
    player_hp: i32,
    shield: i32,
    shield_until: Option<Instant>,
    share_budget: i32,
    share_due: i32,
    can_save: bool,
    saved: bool,
    consume_due: bool,
    immune_until: Option<Instant>,
}

static DEFENSE: LazyLock<Mutex<Defense>> = LazyLock::new(|| Mutex::new(Defense::default()));
static DEFENDING: AtomicBool = AtomicBool::new(false);

impl Defense {
    fn curtain(&mut self, remaining: i32, cap: i32, now: Instant) {
        let bonus = remaining.saturating_mul(3) / 10;
        if bonus > 0 {
            let prev = if self.shield_until.is_some_and(|t| now < t) { self.shield } else { 0 };
            self.shield = (prev + bonus).min(cap.max(0) / 4);
            self.shield_until = Some(now + Duration::from_secs(10));
        }
    }

    fn protect(&mut self, target: usize, hp: i32, mut damage: i32, now: Instant) -> i32 {
        if target == 0 || (self.player != target && self.vessel != target) || damage <= 0 {
            return damage;
        }
        if self.immune_until.is_some_and(|t| now < t) {
            return 0;
        }
        if self.shield_until.is_some_and(|t| now < t) {
            let absorbed = self.shield.min(damage);
            damage -= absorbed;
            self.shield -= absorbed;
        }
        let shared = (damage.saturating_mul(35) / 100).min(self.share_budget);
        self.share_budget -= shared;
        self.share_due += shared;
        damage -= shared;
        // 附身容器使用超大血量锚点，实际伤害按帧同步回玩家。
        let effective_hp = if target == self.vessel { self.player_hp } else { hp };
        if self.can_save && !self.saved && effective_hp > 0 && damage >= effective_hp {
            self.saved = true;
            self.consume_due = true;
            self.immune_until = Some(now + Duration::from_secs(3));
            return effective_hp - 1;
        }
        self.player_hp = effective_hp.saturating_sub(damage);
        damage
    }
}

pub fn protect_player(target: usize, hp: i32, damage: i32) -> i32 {
    if damage <= 0 || !DEFENDING.load(Ordering::Acquire) {
        return damage;
    }
    DEFENSE.lock().map_or(damage, |mut d| d.protect(target, hp, damage, Instant::now()))
}

#[derive(Clone, Copy)]
struct Summon {
    echo: bool,
    spent: bool,
    last_card: bool,
    duration: Duration,
}

impl Summon {
    fn card(run: &Run, count: usize, roll: u64) -> Self {
        let spent = !run.embers.contains(&Ember::FoolSleeve) || roll % 100 >= 35;
        let last_card = spent && count == 1 && run.embers.contains(&Ember::FoolLastCard);
        let base = if run.embers.contains(&Ember::FoolSolo) { Duration::from_secs(20) } else { PHANTOM_DURATION };
        Self { echo: false, spent, last_card, duration: if last_card { base + base / 2 } else { base } }
    }
}

pub fn is_fool(run: &Run) -> bool {
    run.class == Class::Fool || run.extensions.custom_class.as_deref() == Some(CLASS_ID)
}

/// 愚者已晋升为正式职业 `Class::Fool`，此函数仅保留空壳兼容旧调用点。
#[allow(dead_code)]
pub fn register() {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShadowCard {
    pub name: String,
    pub model: i32,
    pub npc: i32,
    pub think: i32,
    pub chara_init: i32,
    /// 0 = 普通, 1 = 精英, 2 = 首领
    pub tier: u8,
}

impl ShadowCard {
    pub fn starter() -> Self {
        Self {
            name: "黑刀刺客".to_owned(),
            model: 2100,
            npc: 21_000_820,
            think: 21_000_000,
            chara_init: 0,
            tier: 1,
        }
    }

    pub fn from_enemy(spec: &Enemy) -> Option<Self> {
        let chara_init = crate::tarnished_foes::chara_init_for(spec);
        if spec.retired || matches!(spec.model, 1000 | 5662) || (spec.model <= 0 && chara_init <= 0) {
            return None;
        }
        let tier = match spec.kind {
            NodeKind::Boss => 2,
            NodeKind::Elite => 1,
            _ => 0,
        };
        let clean_name: String = spec
            .name
            .chars()
            .filter(|&c| c != '|' && c != ';' && c != '\n' && c != '\r')
            .take(16)
            .collect();
        if clean_name.is_empty() {
            return None;
        }
        Some(Self {
            name: clean_name,
            model: spec.model,
            npc: spec.npc,
            think: spec.think as i32,
            chara_init,
            tier,
        })
    }

    pub fn key(&self) -> (i32, i32, i32) {
        (self.model, self.npc, self.chara_init)
    }

    pub fn fp_cost(&self) -> i32 {
        match self.tier {
            2 => 55,
            1 => 35,
            _ => 20,
        }
    }
}

pub fn encode_deck(deck: &[ShadowCard]) -> String {
    let mut out = String::new();
    for card in deck.iter().take(MAX_DECK) {
        let mut entry = format!(
            "{}|{}|{}|{}|{}|{}",
            card.name, card.model, card.npc, card.think, card.chara_init, card.tier
        );
        // 保证整条状态不超过 512 字节限制
        let needed = entry.len() + usize::from(!out.is_empty());
        if out.len() + needed > MAX_CUSTOM_STATE_VALUE_BYTES {
            let short_name: String = card.name.chars().take(6).collect();
            entry = format!(
                "{}|{}|{}|{}|{}|{}",
                short_name, card.model, card.npc, card.think, card.chara_init, card.tier
            );
            if out.len() + entry.len() + usize::from(!out.is_empty()) > MAX_CUSTOM_STATE_VALUE_BYTES {
                break;
            }
        }
        if !out.is_empty() {
            out.push(';');
        }
        out.push_str(&entry);
    }
    out
}

pub fn decode_deck(raw: &str) -> Vec<ShadowCard> {
    let mut out = Vec::new();
    for item in raw.split(';').filter(|s| !s.is_empty()) {
        let p: Vec<&str> = item.split('|').collect();
        if p.len() != 6 {
            continue;
        }
        let (Ok(model), Ok(npc), Ok(think), Ok(chara_init), Ok(tier)) = (
            p[1].parse::<i32>(),
            p[2].parse::<i32>(),
            p[3].parse::<i32>(),
            p[4].parse::<i32>(),
            p[5].parse::<u8>(),
        ) else {
            continue;
        };
        if p[0].is_empty() || model == 5662 {
            continue;
        }
        out.push(ShadowCard {
            name: p[0].to_owned(),
            model,
            npc,
            think,
            chara_init,
            tier: tier.min(2),
        });
        if out.len() >= MAX_DECK {
            break;
        }
    }
    out
}

/// 将新影牌加入牌库：去重；满 6 张时优先替换最旧的最低品阶影牌，保护首领/精英牌。
pub fn insert_card(deck: &mut Vec<ShadowCard>, card: ShadowCard) -> bool {
    if deck.iter().any(|c| c.key() == card.key()) {
        return false;
    }
    if deck.len() < MAX_DECK {
        deck.push(card);
        return true;
    }
    // 找最低品阶里最早收录的一张（跳过高于新卡品阶的卡；同阶时覆盖最旧）
    let min_tier = deck.iter().map(|c| c.tier).min().unwrap_or(0);
    if min_tier > card.tier {
        return false;
    }
    if let Some(pos) = deck.iter().position(|c| c.tier == min_tier) {
        deck.remove(pos);
        deck.push(card);
        true
    } else {
        false
    }
}

/// 计算一次性影牌替身的自适应强度：`(最大生命, 攻击倍率, 承伤倍率)`。
/// 综合当前幕数、玩家最高两项输出属性、幽影树庇佑、玩家血量上限与怪物原始品阶（平抑低幕首领过强、抬高高幕普通怪实用性）。
pub fn adaptive_phantom_scales(
    act: u8,
    tier: u8,
    stats: [u32; 5],
    scadutree_blessing: u8,
    player_max_hp: i32,
) -> (i32, f32, f32) {
    let mut sorted = stats;
    sorted.sort_unstable();
    let top2 = (sorted[3] as f32 + sorted[4] as f32) * 0.5;
    // 主属性从 15 起步为 1.0x，随构筑成长平滑抬升至 ~2.15x
    let stat_scale = (1.0 + ((top2 - 15.0).max(0.0) / 60.0) * 1.05).clamp(0.90, 2.25);
    let scadu = f32::from(scadutree_blessing.min(20));
    let scadu_atk = 1.0 + 0.04 * scadu;
    let scadu_cut = 1.0 / (1.0 + 0.03 * scadu);

    let act_base_hp: f32 = match act {
        0 | 1 => 1100.0,
        2 => 2100.0,
        3 => 3400.0,
        _ => 4800.0,
    };
    let tier_hp_mult: f32 = match tier {
        2 => 1.80,
        1 => 1.35,
        _ => 1.00,
    };
    let p_hp = (player_max_hp.max(400) as f32).clamp(400.0, 5000.0);
    let blended_hp = (act_base_hp * 0.55 + p_hp * 1.45)
        * tier_hp_mult
        * (0.85 + 0.15 * stat_scale)
        * (1.0 + 0.025 * scadu);
    let hp = blended_hp.round().clamp(500.0, 16000.0) as i32;

    // 按品阶与幕数归一化：前期首领不至于一刀秒全图，后期普通怪也能打出可观输出
    let tier_act_atk: f32 = match (tier, act) {
        (0, 0 | 1) => 0.95,
        (0, 2) => 1.22,
        (0, 3) => 1.52,
        (0, _) => 1.88,
        (1, 0 | 1) => 0.78,
        (1, 2) => 0.98,
        (1, 3) => 1.22,
        (1, _) => 1.50,
        (_, 0 | 1) => 0.62,
        (_, 2) => 0.80,
        (_, 3) => 1.02,
        (_, _) => 1.28,
    };
    let atk_mult = (tier_act_atk * stat_scale * scadu_atk).clamp(0.35, 4.5);

    let tier_cut: f32 = match tier {
        2 => 0.78,
        1 => 0.86,
        _ => 0.94,
    };
    let cut_mult = (tier_cut * scadu_cut).clamp(0.35, 1.0);
    (hp, atk_mult, cut_mult)
}

#[derive(Clone, Copy)]
enum HudCommand {
    Cycle(isize),
    Select(usize),
    Summon,
}

#[derive(Clone)]
struct HudCard {
    name: String,
    tier: u8,
    fp_cost: i32,
    icon_id: Option<u32>,
    can_possess: bool,
}

#[derive(Clone, Default)]
struct HudSnapshot {
    active: bool,
    in_combat: bool,
    deck: Vec<HudCard>,
    selected: usize,
    last_cycle_at: Option<Instant>,
    hud_visible_until: Option<Instant>,
    phantom_name: Option<String>,
    phantom_left_secs: f32,
    phantom_duration: f32,
    veil_duration: f32,
    cooldown_duration: f32,
    cooldown_left_secs: f32,
    veil_left_secs: f32,
    player_fp: i32,
    toast: Option<(String, Instant)>,
}

static HUD_STATE: LazyLock<Mutex<HudSnapshot>> = LazyLock::new(|| Mutex::new(HudSnapshot::default()));
static COMMANDS: LazyLock<Mutex<VecDeque<HudCommand>>> = LazyLock::new(|| Mutex::new(VecDeque::new()));

fn push_cmd(cmd: HudCommand) {
    if let Ok(mut q) = COMMANDS.lock() {
        if q.len() < 8 {
            q.push_back(cmd);
        }
    }
}

fn take_cmds() -> Vec<HudCommand> {
    COMMANDS
        .lock()
        .map(|mut q| q.drain(..).collect())
        .unwrap_or_default()
}

fn take_cycle_cmds() -> Vec<HudCommand> {
    let Ok(mut q) = COMMANDS.lock() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut rest = VecDeque::new();
    while let Some(cmd) = q.pop_front() {
        match cmd {
            HudCommand::Cycle(_) | HudCommand::Select(_) => out.push(cmd),
            HudCommand::Summon => rest.push_back(cmd),
        }
    }
    *q = rest;
    out
}

fn card_icon_id(model: i32) -> Option<u32> {
    erdtree_tower::possess_rewards::lookup_by_model(model)
        .and_then(|def| crate::reward_ui::possess_form_icon(def.id))
}

struct SavedThink {
    id: u32,
    team_attack_effectivity: u8,
    do_admirer: u8,
    eye_dist: u16,
    eye_ang_x: u8,
    eye_ang_y: u8,
    disable_dark: u8,
    disable_local_steering: u8,
}

fn boost_phantom_think(think_id: i32, saved: &mut Option<SavedThink>) {
    let Ok(id) = u32::try_from(think_id) else {
        return;
    };
    if saved.as_ref().is_some_and(|s| s.id == id) {
        return;
    }
    restore_phantom_think(saved);
    let Ok(repo) = (unsafe { SoloParamRepository::instance_mut() }) else {
        return;
    };
    let Some(row) = repo.get_mut::<NpcThinkParam>(id) else {
        return;
    };
    *saved = Some(SavedThink {
        id,
        team_attack_effectivity: row.team_attack_effectivity(),
        do_admirer: row.think_attr_do_admirer(),
        eye_dist: row.eye_dist(),
        eye_ang_x: row.eye_ang_x(),
        eye_ang_y: row.eye_ang_y(),
        disable_dark: row.disable_dark(),
        disable_local_steering: row.disable_local_steering(),
    });
    // 关闭友军轮流出手谦让与绕圈围观，并拉满全向视野，让 B 唤出的影牌怪落地即全力追击出手
    row.set_team_attack_effectivity(0);
    row.set_think_attr_do_admirer(0);
    if row.eye_dist() < 120 {
        row.set_eye_dist(120);
    }
    if row.eye_ang_x() < 180 {
        row.set_eye_ang_x(180);
    }
    if row.eye_ang_y() < 180 {
        row.set_eye_ang_y(180);
    }
    row.set_disable_dark(1);
    row.set_disable_local_steering(0);
}

fn restore_phantom_think(saved: &mut Option<SavedThink>) {
    let Some(orig) = saved.take() else {
        return;
    };
    let Ok(repo) = (unsafe { SoloParamRepository::instance_mut() }) else {
        return;
    };
    if let Some(row) = repo.get_mut::<NpcThinkParam>(orig.id) {
        row.set_team_attack_effectivity(orig.team_attack_effectivity);
        row.set_think_attr_do_admirer(orig.do_admirer);
        row.set_eye_dist(orig.eye_dist);
        row.set_eye_ang_x(orig.eye_ang_x);
        row.set_eye_ang_y(orig.eye_ang_y);
        row.set_disable_dark(orig.disable_dark);
        row.set_disable_local_steering(orig.disable_local_steering);
    }
}

fn is_friendly_team(team: u8) -> bool {
    matches!(team, 0 | 1 | 2 | 3 | 4 | 5 | 47 | 48)
}

fn nearest_hostile_pos(world: &WorldChrMan, from: [f32; 3], exclude: Option<FieldInsHandle>) -> Option<[f32; 3]> {
    let phandle = world.main_player.as_ref().map(|p| p.chr_ins.field_ins_handle);
    let allies = crate::spirits::all_handles(world);
    let mut best: Option<(f32, [f32; 3])> = None;
    for chr in world.chr_sets.iter().flatten().flat_map(|s| s.characters()) {
        let h = chr.field_ins_handle;
        if Some(h) == phandle
            || Some(h) == exclude
            || allies.contains(&h)
            || is_friendly_team(chr.team_type)
            || chr.npc_id == 1000
            || chr.modules.data.hp <= 0
            || chr.chr_flags1c5.death_flag()
            || chr.debug_flags.character_disabled()
        {
            continue;
        }
        let p = chr.modules.physics.position;
        let dx = p.0 - from[0];
        let dy = p.1 - from[1];
        let dz = p.2 - from[2];
        let dsq = dx * dx + dy * dy + dz * dz;
        if best.is_none_or(|(b, _)| dsq < b) {
            best = Some((dsq, [p.0, p.1, p.2]));
        }
    }
    best.map(|(_, p)| p)
}

fn yaw_to_quat(yaw: f32) -> Quaternion {
    Quaternion(0.0, (yaw * 0.5).sin(), 0.0, (yaw * 0.5).cos())
}

struct PendingPhantom {
    card: ShadowCard,
    act: u8,
    requested_at: Instant,
    target_yaw: f32,
    summon: Summon,
}

struct ActivePhantom {
    last_position: Option<[f32; 3]>,
    power: PhantomPower,
    think: i32,
    summon: Summon,
    name: String,
    handle: FieldInsHandle,
    address: usize,
    expires: Instant,
    last_nudge: Instant,
}

#[derive(Default)]
pub struct Manager {
    sweep: crate::spawn_guard::OrphanSweep,
    run_seed: Option<u64>,
    deck: Vec<ShadowCard>,
    deck_dirty: bool,
    stolen_this_fight: Vec<(i32, i32, i32)>,
    selected: usize,
    last_cycle_at: Option<Instant>,
    hud_visible_until: Option<Instant>,
    prev_v_down: bool,
    prev_b_down: bool,
    pending: Option<PendingPhantom>,
    active: Vec<ActivePhantom>,
    saved_think: Vec<SavedThink>,
    aggro_applied: bool,
    in_combat: bool,
    solo: bool,
    impostor: bool,
    cooldown_until: Option<Instant>,
    veil_until: Option<Instant>,
    veil_last_hp: Option<i32>,
    veil_applied: bool,
    toast: Option<(String, Instant)>,
}

fn dismiss_chr(world: &mut WorldChrMan, handle: &FieldInsHandle, address: usize) {
    if let Some(chr) = world
        .chr_ins_by_handle_mut(handle)
        .filter(|c| std::ptr::from_ref(&**c) as usize == address)
    {
        chr.modules.data.hp = 0;
        chr.chr_flags1c5.set_death_flag(true);
        chr.base_transparency = 0.0;
        chr.base_transparency_modifier = 0.0;
        chr.debug_flags.set_character_disabled(true);
    }
}

impl Manager {
    fn ensure_deck(&mut self, run: &mut Run) {
        let raw = run.extensions.custom_state.get(DECK_STATE_KEY).cloned();
        if self.run_seed != Some(run.seed) {
            self.run_seed = Some(run.seed);
            self.deck_dirty = false;
            self.hud_visible_until = None;
            self.deck = match raw.as_deref() {
                None => vec![ShadowCard::starter()],
                Some("") => Vec::new(),
                Some(s) => {
                    let d = decode_deck(s);
                    if d.is_empty() { vec![ShadowCard::starter()] } else { d }
                }
            };
            self.selected = self.selected.min(self.deck.len().saturating_sub(1));
            if raw.is_none() {
                let _ = run.extensions.set_state(DECK_STATE_KEY, encode_deck(&self.deck));
            }
        }
    }

    fn save_deck(&mut self, run: &mut Run) {
        let _ = run.extensions.set_state(DECK_STATE_KEY, encode_deck(&self.deck));
        self.deck_dirty = true;
    }

    /// 每帧无条件轮询快捷键（大厅、营地、地图、传送、冷却、变身、战斗全阶段均可随时按 `V` / `Shift+V` 切牌；
    /// 战斗中按 `B` 消耗当前影牌唤影），并同步 `deck_dirty` 到 `view.run` 防止被战斗副本覆盖。
    pub fn poll_hotkeys(&mut self, world: &WorldChrMan, run: Option<&mut Run>, in_combat: bool) {
        let Some(run) = run.filter(|r| is_fool(r)) else {
            self.prev_v_down = false;
            self.prev_b_down = false;
            if let Ok(mut hud) = HUD_STATE.lock() {
                hud.active = false;
            }
            return;
        };
        self.ensure_deck(run);
        if self.deck_dirty {
            let _ = run.extensions.set_state(DECK_STATE_KEY, encode_deck(&self.deck));
            self.deck_dirty = false;
        }

        let cycle_ok = crate::input::foreground()
            && !TEXT_INPUT_ACTIVE.load(Ordering::Acquire)
            && !crate::debug_menu::open()
            && !crate::run_screen::active()
            && !crate::dance_ui::active();
        let summon_ok = cycle_ok
            && !crate::input::CAPTURE.load(Ordering::Acquire)
            && !crate::input::menu_input_active();

        let (v_down, shift_down, b_down) = {
            use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};
            let down = |vk: u16| unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
            let vk_cycle = crate::options::vk(erdtree_tower::options::Hotkey::FoolCycle);
            let vk_summon = crate::options::vk(erdtree_tower::options::Hotkey::FoolSummon);
            // 同步适配手柄：LB + 十字键上 = 随时切牌（V），LB + 十字键下 = 消耗唤影（B）
            let pad = if cycle_ok {
                crate::possess::read_xinput_buttons()
            } else {
                None
            };
            let pad_lb = pad.is_some_and(|(btns, _, _)| (btns & 0x0100) != 0);
            let pad_v = pad_lb && pad.is_some_and(|(btns, _, _)| (btns & 0x0001) != 0);
            let pad_b = summon_ok && pad_lb && pad.is_some_and(|(btns, _, _)| (btns & 0x0002) != 0);
            (
                (cycle_ok && vk_cycle.is_some_and(down)) || pad_v,
                cycle_ok && down(VK_SHIFT.0),
                (summon_ok && vk_summon.is_some_and(down)) || pad_b,
            )
        };

        let mut changed = false;
        if v_down && !self.prev_v_down {
            self.touch_hud();
            if self.deck.is_empty() {
                self.set_toast("影牌已耗尽，击败敌人可窃取新影牌");
            } else {
                let delta = if shift_down { -1 } else { 1 };
                self.cycle(delta);
                self.last_cycle_at = Some(Instant::now());
                mark_cycle_now();
            }
            changed = true;
        }
        if b_down && !self.prev_b_down {
            self.touch_hud();
            if in_combat {
                push_cmd(HudCommand::Summon);
            } else {
                self.set_toast("仅可在战斗中消耗影牌唤影");
            }
            changed = true;
        }
        self.prev_v_down = v_down;
        self.prev_b_down = b_down;

        for cmd in take_cycle_cmds() {
            match cmd {
                HudCommand::Cycle(delta) => {
                    self.touch_hud();
                    if !self.deck.is_empty() {
                        self.cycle(delta);
                        self.last_cycle_at = Some(Instant::now());
                        mark_cycle_now();
                    }
                    changed = true;
                }
                HudCommand::Select(idx) if idx < self.deck.len() => {
                    self.touch_hud();
                    if self.selected != idx {
                        self.selected = idx;
                        self.last_cycle_at = Some(Instant::now());
                    }
                    changed = true;
                }
                _ => {}
            }
        }

        // 即使不在 sync_idle / tick_combat 路径（例如传送中、敌人未绑定、打开地图时），也始终保持 HUD 快照最新
        if changed || HUD_STATE.try_lock().is_ok_and(|h| !h.active) {
            let fp = world
                .main_player
                .as_ref()
                .map_or(0, |p| p.chr_ins.modules.data.fp);
            self.publish_hud(in_combat, fp);
        }
    }

    fn touch_hud(&mut self) {
        self.hud_visible_until = Some(Instant::now() + HUD_SHOW_DURATION);
    }

    fn set_toast(&mut self, text: impl Into<String>) {
        let now = Instant::now();
        self.toast = Some((text.into(), now + TOAST_DURATION));
        self.hud_visible_until = Some(now + HUD_SHOW_DURATION.max(TOAST_DURATION));
    }

    fn restore_player_veil(&mut self, world: &mut WorldChrMan) {
        if self.veil_applied {
            if !crate::possess::active() && let Some(player) = world.main_player.as_mut() {
                player.chr_ins.base_transparency = 1.0;
                player.chr_ins.base_transparency_modifier = 1.0;
            }
            self.veil_applied = false;
        }
        VEIL_ACTIVE.store(false, Ordering::Release);
        self.veil_until = None;
        self.veil_last_hp = None;
    }

    fn sweep_orphan_phantoms(&mut self, world: &mut WorldChrMan, force:bool) {
        if !self.sweep.due(world,Instant::now(),force||self.pending.is_some()) { return; }
        let mut orphans: Vec<(FieldInsHandle, usize)> = Vec::new();
        for chr in world
            .chr_sets
            .iter()
            .flatten()
            .flat_map(|set| set.characters())
        {
            if chr.event_entity_id != PHANTOM_ENTITY_TAG as u32 {
                continue;
            }
            let handle = chr.field_ins_handle;
            let addr = std::ptr::from_ref(chr) as usize;
            let tracked = self
                .active
                .iter()
                .any(|a| a.handle == handle && a.address == addr);
            let is_current_pending = self.pending.as_ref().is_some_and(|p| {
                chr.npc_id == p.card.model
                    && chr.npc_param_id == p.card.npc
                    && world
                        .debug_chr_creator
                        .last_created_chr
                        .is_some_and(|ptr| ptr.as_ptr() as usize == addr)
            });
            if !tracked && !is_current_pending {
                orphans.push((handle, addr));
            }
        }
        for (handle, addr) in orphans {
            if let Some(chr) = world
                .chr_ins_by_handle_mut(&handle)
                .filter(|c| std::ptr::from_ref(&**c) as usize == addr)
            {
                chr.team_type = 47;
                chr.event_entity_id = 0;
            }
            dismiss_chr(world, &handle, addr);
            crate::log(format!("FOOL_SUMMON swept orphan phantom handle={handle}"));
        }
    }

    pub fn clear(&mut self, world: &mut WorldChrMan) {
        for a in self.active.drain(..) {
            if let Some(chr) = world
                .chr_ins_by_handle_mut(&a.handle)
                .filter(|c| std::ptr::from_ref(&**c) as usize == a.address)
            {
                chr.event_entity_id = 0;
            }
            dismiss_chr(world, &a.handle, a.address);
        }
        if let Some(p) = self.pending.take() {
            if world.debug_chr_creator.init_data.npc_param_id == p.card.npc
                && world.debug_chr_creator.init_data.event_entity_id == PHANTOM_ENTITY_TAG
            {
                world.debug_chr_creator.spawn = false;
                world.debug_chr_creator.last_created_chr = None;
            }
        }
        self.sweep_orphan_phantoms(world,true);
        self.restore_unused_thinks();
        publish_phantoms(&[]);
        self.apply_aggro(world, false);
        self.in_combat = false;
        self.stolen_this_fight.clear();
        DEFENDING.store(false, Ordering::Release);
        if let Ok(mut d) = DEFENSE.lock() {
            *d = Defense::default();
        }
        if let Ok(mut q) = ECHO.lock() {
            *q = None;
        }
        crate::spawn_guard::set_fool_spawning(false);
        self.cooldown_until = None;
        self.restore_player_veil(world);
    }

    pub fn steal_from_specs(&mut self, run: &mut Run, specs: &[Enemy]) {
        if !is_fool(run) {
            return;
        }
        self.ensure_deck(run);
        let mut added_last = None;
        for spec in specs {
            if let Some(card) = ShadowCard::from_enemy(spec) {
                // 死亡名单逐帧重传，胜利时还会重放完整阵容。
                if self.stolen_this_fight.contains(&card.key()) { continue; }
                self.stolen_this_fight.push(card.key());
                let name = card.name.clone();
                if insert_card(&mut self.deck, card) {
                    added_last = Some(name);
                }
            }
        }
        if let Some(name) = added_last {
            self.selected = self.deck.len().saturating_sub(1);
            self.sync_selected_possess_form();
            self.save_deck(run);
            self.set_toast(format!("★ 窃影收录：「{name}」"));
            crate::log(format!("FOOL stole shadow card: {name} (deck={})", self.deck.len()));
        }
    }

    pub fn sync_idle(&mut self, world: &mut WorldChrMan, run: Option<&mut Run>) {
        if self.in_combat || !self.active.is_empty() || self.pending.is_some() || self.veil_applied {
            self.clear(world);
        } else {
            self.sweep_orphan_phantoms(world,false);
        }
        let Some(run) = run.filter(|r| is_fool(r)) else {
            let _ = take_cmds();
            if let Ok(mut hud) = HUD_STATE.lock() {
                hud.active = false;
            }
            return;
        };
        self.ensure_deck(run);
        for cmd in take_cmds() {
            match cmd {
                HudCommand::Cycle(delta) => {
                    self.cycle(delta);
                    self.sync_selected_possess_form();
                }
                HudCommand::Select(idx) if idx < self.deck.len() => {
                    self.selected = idx;
                    self.sync_selected_possess_form();
                }
                HudCommand::Summon => self.set_toast("仅可在战斗中唤出怪影替身"),
                _ => {}
            }
        }
        let fp = world
            .main_player
            .as_ref()
            .map_or(0, |p| p.chr_ins.modules.data.fp);
        self.publish_hud(false, fp);
    }

    fn cycle(&mut self, delta: isize) {
        if self.deck.is_empty() {
            return;
        }
        let len = self.deck.len() as isize;
        self.selected = (self.selected as isize + delta).rem_euclid(len) as usize;
    }

    fn sync_selected_possess_form(&self) {
        if crate::possess::active() || crate::possess::fool_loadout_active() {
            return;
        }
        if let Some(card) = self.deck.get(self.selected)
            && let Some(form_idx) = crate::possess::form_index_by_model(card.model)
        {
            crate::possess::select_form_silent(form_idx);
        }
    }

    fn apply_aggro(&mut self, world: &mut WorldChrMan, active: bool) {
        if !active && !self.aggro_applied {
            return;
        }
        let Some(player) = world.main_player.as_mut() else { return };
        let chr = &mut player.chr_ins;
        if active {
            if !chr.special_effect.entries().any(|e| e.param_id == LOW_AGGRO) {
                chr.apply_speffect(LOW_AGGRO, false);
                self.aggro_applied = true;
            }
        } else {
            chr.remove_speffect(LOW_AGGRO);
            self.aggro_applied = false;
        }
    }

    fn restore_unused_thinks(&mut self) {
        let mut i = 0;
        while i < self.saved_think.len() {
            let id = self.saved_think[i].id as i32;
            if self.active.iter().any(|a| a.think == id) || self.pending.as_ref().is_some_and(|p| p.card.think == id) {
                i += 1;
            } else {
                restore_phantom_think(&mut Some(self.saved_think.swap_remove(i)));
            }
        }
    }

    fn settle_defense(&mut self, world: &mut WorldChrMan, run: &mut Run) {
        let Ok(mut d) = DEFENSE.lock() else { return };
        let mut due = std::mem::take(&mut d.share_due);
        let consume = std::mem::take(&mut d.consume_due);
        let immune = d.immune_until;
        drop(d);
        for a in self.active.iter().filter(|a| !a.summon.echo) {
            if due <= 0 { break; }
            if let Some(chr) = world.chr_ins_by_handle_mut(&a.handle)
                .filter(|c| std::ptr::from_ref(&**c) as usize == a.address && c.modules.data.hp > 0)
            {
                let take = due.min(chr.modules.data.hp);
                chr.modules.data.hp -= take;
                due -= take;
                if chr.modules.data.hp == 0 { chr.chr_flags1c5.set_death_flag(true); }
            }
        }
        if consume && !self.deck.is_empty() {
            let idx = crate::party::random_entropy().unwrap_or(run.seed) as usize % self.deck.len();
            let card = self.deck.remove(idx);
            self.selected = self.selected.min(self.deck.len().saturating_sub(1));
            self.save_deck(run);
            if let Some(player) = world.main_player.as_mut() {
                let data = &mut player.chr_ins.modules.data;
                if data.hp > 0 {
                    data.hp = (data.hp + data.max_hp.saturating_mul(35) / 100).min(data.max_hp);
                }
            }
            self.veil_until = self.veil_until.max(immune);
            self.veil_last_hp = None;
            self.set_toast(format!("命运的玩笑 · 消耗「{}」免死，虚影无敌 3 秒", card.name));
        }
    }

    fn publish_defense(&self, world: &WorldChrMan, run: &Run) {
        let vessel = crate::possess::active_vessel_handle()
            .and_then(|h| world.chr_ins_by_handle(&h))
            .map_or(0, |c| std::ptr::from_ref(c) as usize);
        let Ok(mut d) = DEFENSE.lock() else { return };
        d.player = world.main_player.as_ref().map_or(0, |p| std::ptr::from_ref(&p.chr_ins) as usize);
        d.vessel = vessel;
        d.player_hp = world.main_player.as_ref().map_or(0, |p| p.chr_ins.modules.data.hp);
        d.can_save = !self.deck.is_empty() && run.embers.contains(&Ember::FoolJoke);
        d.share_budget = if run.embers.contains(&Ember::FoolScapegoat) {
            self.active.iter().filter(|a| !a.summon.echo)
                .filter_map(|a| world.chr_ins_by_handle(&a.handle).filter(|c| std::ptr::from_ref(*c) as usize == a.address))
                .map(|c| c.modules.data.hp.max(0)).sum::<i32>().saturating_sub(d.share_due).max(0)
        } else { 0 };
        DEFENDING.store(d.can_save || d.share_budget > 0 || d.shield > 0 || d.immune_until.is_some(), Ordering::Release);
    }

    pub fn tick_combat(
        &mut self,
        world: &mut WorldChrMan,
        run: &mut Run,
        dead_specs: &[Enemy],
        player_dead: bool,
    ) {
        let mirror = crate::shadow_embers::mirror(run);
        if !is_fool(run) && !mirror {
            if self.in_combat { self.clear(world); } else { self.sweep_orphan_phantoms(world,false); }
            let _ = take_cmds();
            if let Ok(mut hud) = HUD_STATE.lock() {
                hud.active = false;
            }
            return;
        }
        if !mirror { self.ensure_deck(run); }
        self.in_combat = true;
        self.solo = run.embers.contains(&Ember::FoolSolo);
        self.impostor = run.embers.contains(&Ember::FoolImpostor);
        if !mirror { self.settle_defense(world, run); }
        if !mirror && !dead_specs.is_empty() {
            self.steal_from_specs(run, dead_specs);
        }
        let now = Instant::now();
        if player_dead {
            self.clear(world);
            if !mirror { self.publish_hud(true, 0); }
            return;
        }

        // 1. 虚影潜行（半透明 + 30% 减伤）
        if let Some(until) = self.veil_until {
            if now >= until {
                self.restore_player_veil(world);
            } else if let Some(player) = world.main_player.as_mut() {
                VEIL_ACTIVE.store(true, Ordering::Release);
                if !crate::possess::active() {
                    player.chr_ins.base_transparency = 0.34;
                    player.chr_ins.base_transparency_modifier = 0.34;
                    self.veil_applied = true;
                }
                let cur_hp = player.chr_ins.modules.data.hp;
                let max_hp = player.chr_ins.modules.data.max_hp;
                if let Some(prev) = self.veil_last_hp
                    && cur_hp > 0
                    && cur_hp < prev
                {
                    let lost = prev - cur_hp;
                    let refund = ((lost as f32) * 0.30).round() as i32;
                    if refund > 0 {
                        player.chr_ins.modules.data.hp = (cur_hp + refund).min(max_hp);
                    }
                }
                self.veil_last_hp = Some(player.chr_ins.modules.data.hp);
            }
        }

        // 2. 维护活跃替身生命周期 + 远离敌人时自动朝向/影袭拉近，避免发呆逛街
        for i in (0..self.active.len()).rev() {
            let act = &mut self.active[i];
            let expired = now >= act.expires;
            let live_pos = world
                .chr_ins_by_handle(&act.handle)
                .filter(|c| std::ptr::from_ref(*c) as usize == act.address)
                .filter(|c| {
                    c.modules.data.hp > 0
                        && !c.chr_flags1c5.death_flag()
                        && !c.debug_flags.character_disabled()
                })
                .map(|c| {
                    let p = c.modules.physics.position;
                    let ta = &c.modules.time_act;
                    let anim = ta.anim_queue.get(ta.read_idx as usize).map_or(-1, |a| a.anim_id);
                    ([p.0, p.1, p.2], anim)
                });
            if let Some((pos, _)) = live_pos { act.last_position = Some(pos); }
            if expired || live_pos.is_none() {
                let old = self.active.remove(i);
                if mirror && old.summon.echo
                    && let Some(c) = world.chr_ins_by_handle_mut(&old.handle)
                    && std::ptr::from_ref(c) as usize == old.address
                {
                    let p = c.modules.physics.position;
                    crate::shadow_embers::burst(Some([p.0,p.1,p.2]));
                    crate::transmog::play_chr_sfx(c,450622);
                } else if mirror && old.summon.echo {
                    crate::shadow_embers::burst(old.last_position);
                }
                if expired && live_pos.is_some() && !old.summon.echo && run.embers.contains(&Ember::FoolCurtain) {
                    let hp = world.chr_ins_by_handle(&old.handle).map_or(0, |c| c.modules.data.hp);
                    let cap = world.main_player.as_ref().map_or(0, |p| p.chr_ins.modules.data.max_hp);
                    if let Ok(mut d) = DEFENSE.lock() {
                        d.curtain(hp, cap, now);
                        self.set_toast(format!("谢幕演出 · 护盾 {}，持续 10 秒", d.shield));
                    }
                }
                if expired {
                    dismiss_chr(world, &old.handle, old.address);
                }
                publish_phantoms(&self.active);
            } else if !mirror && let Some((cpos, anim)) = live_pos
                && now.duration_since(act.last_nudge) >= Duration::from_millis(900)
            {
                let motion = anim % 1_000_000;
                let attacking = (3000..4000).contains(&motion) || (30000..=49999).contains(&motion);
                if !attacking
                    && let Some(epos) = nearest_hostile_pos(world, cpos, Some(act.handle))
                {
                    let dx = epos[0] - cpos[0];
                    let dz = epos[2] - cpos[2];
                    let flat_dist = (dx * dx + dz * dz).sqrt();
                    let face_yaw = (-dx).atan2(-dz);
                    let q = yaw_to_quat(face_yaw);
                    if let Some(chr) = world
                        .chr_ins_by_handle_mut(&act.handle)
                        .filter(|c| std::ptr::from_ref(&**c) as usize == act.address)
                    {
                        chr.team_type = 47;
                        chr.modules.physics.orientation = q;
                        chr.modules.physics.interpolated_orientation = q;
                        // 超过 11m 仍未出手时直接影步贴脸（3.2m 处），强制立刻接战
                        if flat_dist > 11.0 {
                            let inv = 1.0 / flat_dist.max(0.001);
                            let nx = epos[0] - dx * inv * 3.2;
                            let ny = epos[1] + 0.15;
                            let nz = epos[2] - dz * inv * 3.2;
                            let ph = &mut chr.modules.physics;
                            ph.position.0 = nx;
                            ph.position.1 = ny;
                            ph.position.2 = nz;
                            ph.last_update_position = ph.position;
                            ph.chr_proxy_pos_update_requested = true;
                        }
                    }
                    act.last_nudge = now;
                }
            }
        }

        // 3. 绑定待生成的怪影替身
        if let Some(pending) = &self.pending {
            let mut bound = None;
            let live_created = world
                .debug_chr_creator
                .last_created_chr
                .and_then(|ptr| {
                    let target = ptr.as_ptr() as usize;
                    world
                        .chr_sets
                        .iter()
                        .flatten()
                        .flat_map(|s| s.characters())
                        .find(|c| std::ptr::from_ref(*c) as usize == target)
                })
                .or_else(|| {
                    world
                        .chr_sets
                        .iter()
                        .flatten()
                        .flat_map(|s| s.characters())
                        .find(|c| {
                            c.event_entity_id == PHANTOM_ENTITY_TAG as u32
                                && c.npc_id == pending.card.model
                                && c.npc_param_id == pending.card.npc
                                && !self.active.iter().any(|a| a.handle == c.field_ins_handle)
                        })
                });
            if let Some(chr) = live_created {
                let handle = chr.field_ins_handle;
                let address = std::ptr::from_ref(chr) as usize;
                let dup = self.active.iter().any(|a| a.handle == handle);
                let loaded = matches!(
                    unsafe { chr.chr_set_entry.as_ref() }.chr_load_status,
                    eldenring::cs::ChrLoadStatus::Active | eldenring::cs::ChrLoadStatus::ReadyForActivation
                );
                if !dup
                    && loaded
                    && chr.event_entity_id == PHANTOM_ENTITY_TAG as u32
                    && chr.npc_id == pending.card.model
                    && chr.npc_param_id == pending.card.npc
                    && chr.modules.data.hp > 0
                    && !chr.chr_flags1c5.death_flag()
                {
                    bound = Some((handle, address, pending.card.clone(), pending.act, pending.target_yaw));
                }
            }
            if let Some((handle, address, card, act, target_yaw)) = bound {
                let (stats, scadu, p_max_hp) = world.main_player.as_ref().map_or(
                    ([15, 15, 15, 15, 15], 0, 1000),
                    |p| {
                        let g = unsafe { p.player_game_data.as_ref() };
                        (
                            [g.strength, g.dexterity, g.intelligence, g.faith, g.arcane],
                            g.scadutree_blessing,
                            p.chr_ins.modules.data.max_hp,
                        )
                    },
                );
                let summon = pending.summon;
                let (mut hp, mut atk_mult, cut_mult) =
                    adaptive_phantom_scales(act, card.tier, stats, scadu, p_max_hp);
                if summon.last_card {
                    hp = hp * 14 / 10;
                    atk_mult *= 1.4;
                }
                let q = yaw_to_quat(target_yaw);
                if let Some(chr) = world.chr_ins_by_handle_mut(&handle) {
                    chr.team_type = 47; // SpiritSummon：对所有敌对怪物主动进攻，对玩家与队友零友伤
                    chr.chr_flags1c6.set_had_dropped_item(true);
                    chr.chr_flags1c6.set_has_dropped_runes(true);
                    if mirror {
                        chr.apply_speffect(360500, false);
                        atk_mult = 0.0;
                    }
                    chr.base_transparency = if mirror { 0.42 } else { 0.78 };
                    chr.base_transparency_modifier = 0.78;
                    chr.modules.physics.orientation = q;
                    chr.modules.physics.interpolated_orientation = q;
                    chr.modules.data.base_hp = hp;
                    chr.modules.data.max_uncapped_hp = hp;
                    chr.modules.data.max_hp = hp;
                    chr.modules.data.hp = hp;
                    crate::log(format!(
                        "FOOL_SUMMON bound {} model={} npc={} hp={} atk_x={:.2} cut_x={:.2} team=47",
                        card.name, card.model, card.npc, hp, atk_mult, cut_mult
                    ));
                }
                if !summon.echo && self.active.iter().filter(|a| !a.summon.echo).count() >= if self.solo { 2 } else { 1 }
                    && let Some(i) = self.active.iter().position(|a| !a.summon.echo)
                {
                    let old = self.active.remove(i);
                    dismiss_chr(world, &old.handle, old.address);
                }
                self.active.push(ActivePhantom {
                    last_position: world.chr_ins_by_handle(&handle).map(|c| {
                        let p = c.modules.physics.position;
                        [p.0, p.1, p.2]
                    }),
                    power: PhantomPower { handle, atk_mult, cut_mult },
                    think: card.think,
                    summon,
                    name: card.name,
                    handle,
                    address,
                    expires: now + summon.duration,
                    last_nudge: now,
                });
                publish_phantoms(&self.active);
                self.pending = None;
                crate::spawn_guard::set_fool_spawning(false);
                world.debug_chr_creator.last_created_chr = None;
            } else if now.duration_since(pending.requested_at) >= SPAWN_BIND_TIMEOUT {
                let failed = self.pending.take().unwrap();
                let failed_card = failed.card;
                if world.debug_chr_creator.init_data.npc_param_id == failed_card.npc
                    && world.debug_chr_creator.init_data.event_entity_id == PHANTOM_ENTITY_TAG
                {
                    world.debug_chr_creator.spawn = false;
                    world.debug_chr_creator.last_created_chr = None;
                }
                crate::spawn_guard::set_fool_spawning(false);
                crate::log(format!("FOOL_SUMMON bind timed out: {}", failed_card.name));
                if failed.summon.spent && insert_card(&mut self.deck, failed_card) {
                    self.selected = self.deck.len().saturating_sub(1);
                    self.save_deck(run);
                    self.set_toast("唤影未能响应，已退回该影牌");
                } else if !failed.summon.echo {
                    self.set_toast("唤影未能响应，影牌仍在牌库中");
                }
            }
        }

        self.restore_unused_thinks();
        self.apply_aggro(world, if mirror { !self.active.is_empty() } else { self.impostor && self.active.iter().any(|a| !a.summon.echo) });

        self.sweep_orphan_phantoms(world,false);

        if mirror {
            let _ = take_cmds();
            self.try_echo(world, run, now);
            return;
        }
        // 4. 处理 HUD / 快捷键指令
        for cmd in take_cmds() {
            match cmd {
                HudCommand::Cycle(delta) => {
                    self.cycle(delta);
                    self.sync_selected_possess_form();
                }
                HudCommand::Select(idx) if idx < self.deck.len() => {
                    self.selected = idx;
                    self.sync_selected_possess_form();
                }
                HudCommand::Summon => self.try_summon(world, run, now),
                _ => {}
            }
        }

        let fp = world
            .main_player
            .as_ref()
            .map_or(0, |p| p.chr_ins.modules.data.fp);
        self.try_echo(world, run, now);
        self.publish_defense(world, run);
        self.publish_hud(true, fp);
    }

    fn try_echo(&mut self, world: &mut WorldChrMan, run: &Run, now: Instant) {
        if self.pending.is_some() || (!run.embers.contains(&Ember::FoolEcho) && !crate::shadow_embers::mirror(run)) || crate::spawn_guard::busy_for_fool(world) {
            return;
        }
        let Some(e) = ECHO.lock().ok().and_then(|mut q| q.take()) else { return };
        if now.saturating_duration_since(e.queued) >= ECHO_DURATION {
            return;
        }
        let Some(form) = crate::possess::FORMS.iter().find(|f| f.model == e.model) else { return };
        let card = ShadowCard {
            name: format!("残响·{}", form.short_name),
            model: form.model,
            npc: form.npc,
            think: form.think,
            chara_init: 0,
            tier: if erdtree_tower::possess_rewards::lookup(form.id).is_none_or(|d| d.is_boss()) { 2 } else { 1 },
        };
        let summon = Summon { echo: true, spent: false, last_card: false, duration: ECHO_DURATION };
        self.spawn(world, PendingPhantom { card, act: run.act, requested_at: now, target_yaw: e.yaw, summon }, e.pos);
    }

    fn try_summon(&mut self, world: &mut WorldChrMan, run: &mut Run, now: Instant) {
        if self.pending.is_some() {
            return;
        }
        if crate::spawn_guard::busy_for_fool(world) {
            self.set_toast("敌人生成中，请稍候再唤影");
            return;
        }
        if let Some(cd) = self.cooldown_until
            && now < cd
        {
            return;
        }
        if self.deck.is_empty() {
            self.set_toast("影牌已耗尽，击败敌人可窃取新影牌");
            return;
        }
        let idx = self.selected.min(self.deck.len() - 1);
        let card = self.deck[idx].clone();
        let cost = card.fp_cost();
        let Some((ppos, player_yaw, cur_fp)) = world.main_player.as_ref().map(|p| {
            let ph = &p.chr_ins.modules.physics;
            // orientation 是四元数 (0, sin(yaw/2), 0, cos(yaw/2))，不能直接把 .1 当欧拉角用
            let yaw = 2.0 * ph.orientation.1.atan2(ph.orientation.3);
            ([ph.position.0, ph.position.1, ph.position.2], yaw, p.chr_ins.modules.data.fp)
        }) else {
            return;
        };
        if cur_fp < cost {
            self.set_toast(format!("专注值不足（需要 {cost} FP）"));
            return;
        }
        // 优先直接刷在最近敌对目标身前 3.2m（距离玩家不超过 12m）并正对敌人，彻底避免背对发呆
        let (pos, yaw) = if let Some(epos) = nearest_hostile_pos(world, ppos, None) {
            let dx = epos[0] - ppos[0];
            let dz = epos[2] - ppos[2];
            let dist = (dx * dx + dz * dz).sqrt();
            let dir_yaw = (-dx).atan2(-dz);
            let spawn_dist = if dist <= 4.5 {
                (dist * 0.55).max(1.8)
            } else {
                (dist - 3.0).clamp(2.8, 12.0)
            };
            let inv = 1.0 / dist.max(0.001);
            let sx = ppos[0] + dx * inv * spawn_dist;
            let sz = ppos[2] + dz * inv * spawn_dist;
            let sy = if dist <= 15.0 { epos[1].max(ppos[1]) + 0.15 } else { ppos[1] + 0.15 };
            ([sx, sy, sz], dir_yaw)
        } else {
            (
                [ppos[0] - player_yaw.sin() * 2.8, ppos[1] + 0.15, ppos[2] - player_yaw.cos() * 2.8],
                player_yaw,
            )
        };

        let roll = crate::party::random_entropy().unwrap_or(run.seed);
        let summon = Summon::card(run, self.deck.len(), roll);
        if summon.spent {
            self.deck.remove(idx);
            self.selected = self.selected.min(self.deck.len().saturating_sub(1));
            self.save_deck(run);
        }
        if let Some(player) = world.main_player.as_mut() {
            player.chr_ins.modules.data.fp = (cur_fp - cost).max(0);
            self.veil_last_hp = Some(player.chr_ins.modules.data.hp);
        }
        self.veil_until = Some(now + if self.impostor { VEIL_DURATION * 2 } else { VEIL_DURATION });
        VEIL_ACTIVE.store(true, Ordering::Release);
        self.cooldown_until = Some(now + if self.solo { SUMMON_COOLDOWN / 2 } else { SUMMON_COOLDOWN });
        let label = if !summon.spent { "袖中藏牌 · 保留" } else if summon.last_card { "最后一张牌" } else { "消耗影牌唤影" };
        self.set_toast(format!("★ {label}：「{}」（余 {} 张）", card.name, self.deck.len()));
        self.spawn(world, PendingPhantom { card, act: run.act, requested_at: now, target_yaw: yaw, summon }, pos);
    }

    fn spawn(&mut self, world: &mut WorldChrMan, pending: PendingPhantom, pos: [f32; 3]) {
        let card = &pending.card;
        let yaw = pending.target_yaw;
        if !self.saved_think.iter().any(|s| s.id as i32 == card.think) {
            let mut saved = None;
            boost_phantom_think(card.think, &mut saved);
            self.saved_think.extend(saved);
        }
        unsafe {
            let bytes = &mut world.debug_chr_creator.init_data as *mut _ as *mut u8;
            bytes
                .add(0x10)
                .cast::<F32Vector4>()
                .write(F32Vector4(0.0, yaw, 0.0, 0.0));
            bytes.add(0xc8).write(u8::from(card.model == 0));
        }
        world.debug_chr_creator.last_created_chr = None;
        crate::spawn_guard::spawn(
            world,
            &ChrDebugSpawnRequest {
                chr_id: card.model,
                npc_param_id: card.npc,
                npc_think_param_id: card.think,
                chara_init_param_id: card.chara_init,
                event_entity_id: PHANTOM_ENTITY_TAG,
                talk_id: -1,
                pos_x: pos[0],
                pos_y: pos[1],
                pos_z: pos[2],
            },
        );
        self.pending = Some(pending);
        crate::spawn_guard::set_fool_spawning(true);
    }

    pub fn on_victory(&mut self, world: &mut WorldChrMan, run: &mut Run, specs: &[Enemy]) {
        if is_fool(run) { self.settle_defense(world, run); }
        self.steal_from_specs(run, specs);
        self.clear(world);
        if is_fool(run) {
            let fp = world
                .main_player
                .as_ref()
                .map_or(0, |p| p.chr_ins.modules.data.fp);
            self.publish_hud(false, fp);
        }
    }

    fn publish_hud(&mut self, in_combat: bool, player_fp: i32) {
        let now = Instant::now();
        if self.toast.as_ref().is_some_and(|(_, exp)| now >= *exp) {
            self.toast = None;
        }
        if let Ok(mut hud) = HUD_STATE.lock() {
            hud.active = true;
            hud.in_combat = in_combat;
            hud.deck = self
                .deck
                .iter()
                .map(|c| HudCard {
                    name: c.name.clone(),
                    tier: c.tier,
                    fp_cost: c.fp_cost(),
                    icon_id: card_icon_id(c.model),
                    can_possess: crate::possess::form_index_by_model(c.model).is_some(),
                })
                .collect();
            hud.selected = self.selected.min(self.deck.len().saturating_sub(1));
            hud.last_cycle_at = self.last_cycle_at;
            hud.hud_visible_until = self.hud_visible_until;
            hud.phantom_name = self.active.last().map(|a| a.name.clone());
            hud.phantom_left_secs = self.active.last()
                .map_or(0.0, |a| a.expires.saturating_duration_since(now).as_secs_f32());
            hud.phantom_duration = self.active.last().map_or(1.0, |a| a.summon.duration.as_secs_f32());
            hud.veil_duration = if self.impostor { 8.0 } else { 4.0 };
            hud.cooldown_duration = if self.solo { 3.0 } else { 6.0 };
            hud.cooldown_left_secs = self
                .cooldown_until
                .map_or(0.0, |c| c.saturating_duration_since(now).as_secs_f32());
            hud.veil_left_secs = self
                .veil_until
                .map_or(0.0, |v| v.saturating_duration_since(now).as_secs_f32());
            hud.player_fp = player_fp;
            hud.toast = self.toast.clone();
        }
    }
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> ImColor32 {
    ImColor32::from_rgba(r, g, b, a)
}

fn draw_diamond(draw: &hudhook::imgui::DrawListMut<'_>, cx: f32, cy: f32, r: f32, col: ImColor32) {
    draw.add_polyline(
        vec![[cx, cy - r], [cx + r, cy], [cx, cy + r], [cx - r, cy]],
        col,
    )
    .filled(true)
    .build();
}

fn draw_pill(
    ui: &Ui,
    draw: &hudhook::imgui::DrawListMut<'_>,
    x: f32,
    y: f32,
    text: &str,
    bg: ImColor32,
    border: ImColor32,
    text_col: [f32; 4],
    s: f32,
) -> f32 {
    let ts = ui.calc_text_size(text);
    let pad_x = 6.0 * s;
    let h = ts[1] + 4.0 * s;
    let w = ts[0] + pad_x * 2.0;
    draw.add_rect([x, y], [x + w, y + h], bg)
        .filled(true)
        .rounding(3.0 * s)
        .build();
    draw.add_rect([x, y], [x + w, y + h], border)
        .rounding(3.0 * s)
        .thickness(1.0 * s)
        .build();
    ui.set_cursor_screen_pos([x + pad_x, y + 2.0 * s]);
    ui.text_colored(text_col, text);
    w
}

/// 屏幕左上角血蓝精条下方「愚者牌库」暗金星夜塔罗 HUD（仅选用愚者职业时显示）。
pub fn draw_hud(ui: &Ui, icon: &mut dyn FnMut(u32) -> Option<TextureId>, visible: bool) {
    TEXT_INPUT_ACTIVE.store(ui.io().want_text_input, Ordering::Release);
    if !visible {
        return;
    }
    let snap = match HUD_STATE.lock() {
        Ok(s) if s.active => s.clone(),
        _ => return,
    };
    let now = Instant::now();
    let Some(until) = snap.hud_visible_until else {
        return;
    };
    let left = until.saturating_duration_since(now).as_secs_f32();
    if left <= 0.0 {
        return;
    }
    let hud_alpha = (left / HUD_FADE_SECS).clamp(0.0, 1.0);
    let rgba = |r: u8, g: u8, b: u8, a: u8| rgba(r, g, b, (f32::from(a) * hud_alpha) as u8);
    let _alpha_style = ui.push_style_var(StyleVar::Alpha(hud_alpha));

    let size = ui.io().display_size;
    let s = (size[0] / 1600.0).min(size[1] / 900.0).clamp(0.68, 1.45);
    let w = 352.0 * s;
    let toast_h = 28.0 * s;
    let card_h = 154.0 * s;
    let x = 24.0 * s;
    let y = (148.0 * s).min((size[1] - (toast_h + card_h + 24.0 * s)).max(16.0 * s));

    let flags = WindowFlags::NO_TITLE_BAR
        | WindowFlags::NO_RESIZE
        | WindowFlags::NO_MOVE
        | WindowFlags::NO_SCROLLBAR
        | WindowFlags::NO_SAVED_SETTINGS
        | WindowFlags::NO_BACKGROUND
        | WindowFlags::NO_FOCUS_ON_APPEARING;

    ui.window("##fool_hud")
        .position([x, y], Condition::Always)
        .size([w, toast_h + card_h + 12.0 * s], Condition::Always)
        .flags(flags)
        .build(|| {
            ui.set_window_font_scale(0.80 * s);
            let draw = ui.get_window_draw_list();

            // 切牌瞬间的金色流光脉冲（0.28s）
            let pulse = snap
                .last_cycle_at
                .map(|t| (1.0 - now.saturating_duration_since(t).as_secs_f32() / 0.28).clamp(0.0, 1.0))
                .unwrap_or(0.0);

            // 顶部浮动轻提示（窃影收录 / 消耗唤影 / 状态反馈）
            if let Some((msg, exp)) = &snap.toast
                && now < *exp
            {
                let fade = (exp.saturating_duration_since(now).as_secs_f32() / 0.55).clamp(0.0, 1.0);
                let lift = (1.0 - fade) * 4.0 * s;
                let ty = y - lift;
                let a = (fade * 228.0) as u8;
                draw.add_rect_filled_multicolor(
                    [x, ty],
                    [x + w, ty + 24.0 * s],
                    rgba(14, 17, 29, a),
                    rgba(14, 17, 29, (a as f32 * 0.28) as u8),
                    rgba(10, 12, 22, (a as f32 * 0.28) as u8),
                    rgba(10, 12, 22, a),
                );
                draw.add_line(
                    [x, ty],
                    [x + w * 0.65, ty],
                    rgba(232, 198, 128, (fade * 165.0) as u8),
                )
                .thickness(1.0 * s)
                .build();
                ui.set_cursor_screen_pos([x + 10.0 * s, ty + 3.0 * s]);
                ui.text_colored([0.97, 0.87, 0.62, fade], msg);
            }

            let cy = y + toast_h + 4.0 * s;
            let cur_tier = snap.deck.get(snap.selected).map(|c| c.tier);
            let (accent_rgba, accent_f4, accent_dim) = match cur_tier {
                Some(2) => (
                    rgba(246, 204, 108, 255),
                    [0.98, 0.83, 0.45, 1.0],
                    rgba(246, 204, 108, 52),
                ),
                Some(1) => (
                    rgba(182, 152, 252, 255),
                    [0.78, 0.68, 1.0, 1.0],
                    rgba(182, 152, 252, 48),
                ),
                Some(_) => (
                    rgba(176, 204, 236, 255),
                    [0.84, 0.91, 0.98, 1.0],
                    rgba(176, 204, 236, 44),
                ),
                None => (
                    rgba(142, 134, 120, 180),
                    [0.68, 0.65, 0.60, 0.9],
                    rgba(142, 134, 120, 32),
                ),
            };

            // 1. 卡片投影 + 暗黑星夜琉璃底
            draw.add_rect([x + 2.0 * s, cy + 3.0 * s], [x + w + 2.0 * s, cy + card_h + 3.0 * s], rgba(0, 0, 0, 115))
                .filled(true)
                .rounding(6.0 * s)
                .build();
            draw.add_rect_filled_multicolor(
                [x, cy],
                [x + w, cy + card_h],
                rgba(13, 16, 28, 228),
                rgba(9, 11, 21, 212),
                rgba(6, 8, 16, 224),
                rgba(11, 13, 24, 234),
            );
            // 顶部极淡暖金辉光带
            draw.add_rect_filled_multicolor(
                [x + 1.0 * s, cy + 1.0 * s],
                [x + w - 1.0 * s, cy + 30.0 * s],
                rgba(218, 186, 124, (24.0 + pulse * 36.0) as u8),
                rgba(218, 186, 124, 8),
                rgba(218, 186, 124, 0),
                rgba(218, 186, 124, 0),
            );
            // 左侧品阶色脊柱光条
            draw.add_rect(
                [x + 1.0 * s, cy + 6.0 * s],
                [x + 4.0 * s, cy + card_h - 6.0 * s],
                accent_rgba,
            )
            .filled(true)
            .rounding(2.0 * s)
            .build();
            // 双层细金边框 + 顶部高光丝线
            let border_alpha = (132.0 + pulse * 100.0).min(245.0) as u8;
            draw.add_rect([x, cy], [x + w, cy + card_h], rgba(214, 182, 120, border_alpha))
                .rounding(6.0 * s)
                .thickness((1.0 + pulse * 0.6) * s)
                .build();
            draw.add_rect(
                [x + 2.0 * s, cy + 2.0 * s],
                [x + w - 2.0 * s, cy + card_h - 2.0 * s],
                rgba(246, 228, 184, 24),
            )
            .rounding(4.5 * s)
            .thickness(0.8 * s)
            .build();
            draw.add_line(
                [x + 18.0 * s, cy + 0.8 * s],
                [x + w - 18.0 * s, cy + 0.8 * s],
                rgba(248, 224, 170, (170.0 + pulse * 75.0).min(255.0) as u8),
            )
            .thickness(1.2 * s)
            .build();
            draw_diamond(&draw, x + 11.0 * s, cy + 16.0 * s, 3.2 * s, rgba(232, 198, 128, 220));

            // 2. 标题栏：左标题 + 张数胶囊 + 右动态状态胶囊
            ui.set_cursor_screen_pos([x + 19.0 * s, cy + 7.5 * s]);
            ui.text_colored([0.93, 0.82, 0.59, 0.96], "愚者 · 影牌");

            let count_txt = format!("{}/{}", snap.deck.len(), MAX_DECK);
            let title_w = ui.calc_text_size("愚者 · 影牌")[0];
            draw_pill(
                ui,
                &draw,
                x + 25.0 * s + title_w,
                cy + 6.0 * s,
                &count_txt,
                rgba(28, 32, 48, 210),
                rgba(214, 182, 120, 110),
                [0.92, 0.84, 0.66, 0.95],
                s,
            );

            let (status_text, st_bg, st_bd, st_col) = if snap.veil_left_secs > 0.1 {
                (
                    format!("虚影潜行 {:.0}s", snap.veil_left_secs.ceil()),
                    rgba(22, 46, 72, 220),
                    rgba(126, 206, 255, 180),
                    [0.68, 0.90, 1.0, 1.0],
                )
            } else if snap.phantom_left_secs > 0.1 {
                (
                    format!("替身 {:.0}s", snap.phantom_left_secs.ceil()),
                    rgba(56, 44, 18, 220),
                    rgba(242, 202, 112, 185),
                    [0.98, 0.86, 0.54, 1.0],
                )
            } else if snap.cooldown_left_secs > 0.1 {
                (
                    format!("冷却 {:.0}s", snap.cooldown_left_secs.ceil()),
                    rgba(34, 34, 42, 210),
                    rgba(156, 146, 130, 130),
                    [0.78, 0.74, 0.68, 0.92],
                )
            } else if snap.deck.is_empty() {
                (
                    "牌库已空".to_owned(),
                    rgba(36, 30, 34, 210),
                    rgba(150, 126, 126, 120),
                    [0.74, 0.68, 0.66, 0.88],
                )
            } else if snap.in_combat {
                (
                    "可唤影".to_owned(),
                    rgba(18, 46, 36, 220),
                    rgba(120, 218, 168, 175),
                    [0.66, 0.95, 0.78, 1.0],
                )
            } else {
                (
                    "整备 · 可切牌".to_owned(),
                    rgba(34, 32, 44, 210),
                    rgba(206, 178, 124, 135),
                    [0.88, 0.80, 0.62, 0.94],
                )
            };
            let st_w = ui.calc_text_size(&status_text)[0] + 12.0 * s;
            draw_pill(
                ui,
                &draw,
                x + w - st_w - 10.0 * s,
                cy + 6.0 * s,
                &status_text,
                st_bg,
                st_bd,
                st_col,
                s,
            );

            // 3. 主卡区（左肖像徽章 + 右名称/品阶/自适应/FP）
            let hero_x = x + 12.0 * s;
            let hero_y = cy + 32.0 * s;
            let hero_w = w - 24.0 * s;
            let hero_h = 54.0 * s;
            draw.add_rect([hero_x, hero_y], [hero_x + hero_w, hero_y + hero_h], rgba(16, 20, 34, 175))
                .filled(true)
                .rounding(4.0 * s)
                .build();
            draw.add_rect(
                [hero_x, hero_y],
                [hero_x + hero_w, hero_y + hero_h],
                if pulse > 0.05 { accent_rgba } else { accent_dim },
            )
            .rounding(4.0 * s)
            .thickness((1.0 + pulse * 0.5) * s)
            .build();

            let icon_side = 44.0 * s;
            let ix = hero_x + 5.0 * s;
            let iy = hero_y + 5.0 * s;
            draw.add_rect([ix, iy], [ix + icon_side, iy + icon_side], rgba(8, 10, 18, 235))
                .filled(true)
                .rounding(4.0 * s)
                .build();
            draw.add_rect([ix, iy], [ix + icon_side, iy + icon_side], accent_rgba)
                .rounding(4.0 * s)
                .thickness(1.1 * s)
                .build();

            if let Some(card) = snap.deck.get(snap.selected) {
                if let Some(tex) = card.icon_id.and_then(|id| icon(id)) {
                    draw.add_image(tex, [ix + 1.5 * s, iy + 1.5 * s], [ix + icon_side - 1.5 * s, iy + icon_side - 1.5 * s])
                        .col(rgba(255, 255, 255, 255))
                        .build();
                } else {
                    // 无预设图鉴贴图的普通/拓展怪：绘制精致星夜塔罗纹章
                    let cx = ix + icon_side * 0.5;
                    let cmy = iy + icon_side * 0.5;
                    draw.add_circle([cx, cmy], 13.0 * s, accent_dim).thickness(1.1 * s).build();
                    draw_diamond(&draw, cx, cmy, 8.5 * s, accent_dim);
                    draw_diamond(&draw, cx, cmy, 4.8 * s, accent_rgba);
                }

                let tx = ix + icon_side + 9.0 * s;
                let tier_tag = match card.tier {
                    2 => "首领",
                    1 => "精英",
                    _ => "怪影",
                };
                let tag_bg = match card.tier {
                    2 => rgba(64, 48, 16, 220),
                    1 => rgba(44, 34, 72, 220),
                    _ => rgba(28, 38, 54, 220),
                };
                let tag_w = draw_pill(ui, &draw, tx, hero_y + 5.0 * s, tier_tag, tag_bg, accent_rgba, accent_f4, s);

                // 名称（超长自动截断保留可读性）
                let name_x = tx + tag_w + 6.0 * s;
                let max_name_w = (hero_x + hero_w - 6.0 * s - name_x).max(40.0 * s);
                let mut shown_name = card.name.clone();
                while shown_name.chars().count() > 2 && ui.calc_text_size(&shown_name)[0] > max_name_w {
                    shown_name.pop();
                }
                if shown_name.len() < card.name.len() {
                    shown_name.pop();
                    shown_name.push('…');
                }
                ui.set_cursor_screen_pos([name_x, hero_y + 7.0 * s]);
                ui.text_colored([0.97, 0.94, 0.87, 0.98], &shown_name);

                // 次行：一次性 · 自适应 + 右侧 FP 胶囊
                let w1 = draw_pill(
                    ui,
                    &draw,
                    tx,
                    hero_y + 29.0 * s,
                    "一次性",
                    rgba(52, 28, 24, 195),
                    rgba(226, 146, 108, 125),
                    [0.95, 0.74, 0.60, 0.95],
                    s,
                );
                let _w2 = draw_pill(
                    ui,
                    &draw,
                    tx + w1 + 5.0 * s,
                    hero_y + 29.0 * s,
                    "强度自适应",
                    rgba(20, 38, 54, 195),
                    rgba(126, 188, 224, 115),
                    [0.72, 0.88, 0.98, 0.92],
                    s,
                );

                let fp_ok = snap.player_fp >= card.fp_cost;
                let fp_txt = format!("{} FP", card.fp_cost);
                let fp_w = ui.calc_text_size(&fp_txt)[0] + 12.0 * s;
                let (fp_bg, fp_bd, fp_col) = if fp_ok {
                    (rgba(22, 38, 64, 215), rgba(132, 186, 244, 155), [0.74, 0.90, 1.0, 0.98])
                } else {
                    (rgba(62, 22, 26, 215), rgba(220, 108, 108, 160), [0.98, 0.62, 0.62, 0.98])
                };
                draw_pill(
                    ui,
                    &draw,
                    hero_x + hero_w - fp_w - 5.0 * s,
                    hero_y + 29.0 * s,
                    &fp_txt,
                    fp_bg,
                    fp_bd,
                    fp_col,
                    s,
                );
            } else {
                // 空牌库纹章
                let cx = ix + icon_side * 0.5;
                let cmy = iy + icon_side * 0.5;
                draw.add_circle([cx, cmy], 12.0 * s, rgba(130, 122, 110, 90))
                    .thickness(1.0 * s)
                    .build();
                draw_diamond(&draw, cx, cmy, 5.2 * s, rgba(160, 148, 128, 110));

                let tx = ix + icon_side + 9.0 * s;
                ui.set_cursor_screen_pos([tx, hero_y + 8.0 * s]);
                ui.text_colored([0.82, 0.78, 0.72, 0.94], "影牌已耗尽 · 击败敌人窃取新牌");
                ui.set_cursor_screen_pos([tx, hero_y + 30.0 * s]);
                ui.text_colored([0.64, 0.62, 0.58, 0.86], "一次性消耗 · 攻防血量随幕数与属性自适应");
            }

            // 4. 动态进度条（潜行 / 替身存活 / 冷却）或星金装饰分隔线
            let bar_y = cy + 91.0 * s;
            let bar_h = 3.2 * s;
            let (prog, prog_col) = if snap.veil_left_secs > 0.05 {
                ((snap.veil_left_secs / snap.veil_duration).clamp(0.0, 1.0), rgba(118, 210, 255, 235))
            } else if snap.phantom_left_secs > 0.05 {
                ((snap.phantom_left_secs / snap.phantom_duration).clamp(0.0, 1.0), rgba(244, 206, 116, 235))
            } else if snap.cooldown_left_secs > 0.05 {
                ((snap.cooldown_left_secs / snap.cooldown_duration).clamp(0.0, 1.0), rgba(186, 152, 110, 195))
            } else {
                (0.0, rgba(214, 182, 120, 70))
            };
            draw.add_rect([hero_x, bar_y], [hero_x + hero_w, bar_y + bar_h], rgba(255, 255, 255, 22))
                .filled(true)
                .rounding(1.6 * s)
                .build();
            if prog > 0.005 {
                draw.add_rect([hero_x, bar_y], [hero_x + hero_w * prog, bar_y + bar_h], prog_col)
                    .filled(true)
                    .rounding(1.6 * s)
                    .build();
            }

            // 5. 6 槽塔罗牌轨（支持鼠标悬停预览与点击秒切，随时有效）
            let rail_y = cy + 99.0 * s;
            let slot_h = 21.0 * s;
            let gap = 5.0 * s;
            let slot_w = (hero_w - gap * ((MAX_DECK - 1) as f32)) / (MAX_DECK as f32);
            for i in 0..MAX_DECK {
                let sx = hero_x + (i as f32) * (slot_w + gap);
                let has_card = i < snap.deck.len();
                let selected = has_card && i == snap.selected;
                let lift = if selected { 2.0 * s } else { 0.0 };
                let sy = rail_y - lift;

                ui.set_cursor_screen_pos([sx, sy]);
                let clicked = has_card && ui.invisible_button(format!("##fcard_{i}"), [slot_w, slot_h]);
                let hovered = has_card && ui.is_item_hovered();
                if clicked {
                    push_cmd(HudCommand::Select(i));
                }

                if let Some(card) = snap.deck.get(i) {
                    let (fill_c, rim_c, txt_c) = match card.tier {
                        2 => (
                            if selected { rgba(218, 174, 72, 95) } else if hovered { rgba(218, 174, 72, 48) } else { rgba(32, 28, 22, 190) },
                            if selected { rgba(248, 214, 126, 255) } else { rgba(224, 184, 96, 130) },
                            if selected { [1.0, 0.94, 0.72, 1.0] } else { [0.92, 0.80, 0.52, 0.88] },
                        ),
                        1 => (
                            if selected { rgba(154, 124, 232, 95) } else if hovered { rgba(154, 124, 232, 48) } else { rgba(26, 24, 38, 190) },
                            if selected { rgba(202, 178, 255, 255) } else { rgba(166, 140, 232, 130) },
                            if selected { [0.95, 0.90, 1.0, 1.0] } else { [0.78, 0.70, 0.96, 0.88] },
                        ),
                        _ => (
                            if selected { rgba(138, 174, 214, 92) } else if hovered { rgba(138, 174, 214, 46) } else { rgba(22, 26, 36, 190) },
                            if selected { rgba(196, 222, 248, 255) } else { rgba(152, 176, 204, 118) },
                            if selected { [0.95, 0.98, 1.0, 1.0] } else { [0.78, 0.85, 0.94, 0.86] },
                        ),
                    };
                    draw.add_rect([sx, sy], [sx + slot_w, sy + slot_h], fill_c)
                        .filled(true)
                        .rounding(3.0 * s)
                        .build();
                    draw.add_rect([sx, sy], [sx + slot_w, sy + slot_h], rim_c)
                        .rounding(3.0 * s)
                        .thickness(if selected { 1.4 * s } else { 1.0 * s })
                        .build();
                    if selected {
                        draw.add_line(
                            [sx + 6.0 * s, sy + 1.2 * s],
                            [sx + slot_w - 6.0 * s, sy + 1.2 * s],
                            rgba(255, 244, 208, 235),
                        )
                        .thickness(1.3 * s)
                        .build();
                    }
                    let label: String = card.name.chars().take(2).collect();
                    let lsz = ui.calc_text_size(&label);
                    ui.set_cursor_screen_pos([sx + (slot_w - lsz[0]) * 0.5, sy + (slot_h - lsz[1]) * 0.5]);
                    ui.text_colored(txt_c, &label);

                    if hovered {
                        let tname = match card.tier {
                            2 => "首领",
                            1 => "精英",
                            _ => "怪影",
                        };
                        ui.tooltip_text(format!("[{tname}] {} · 消耗 {} FP（一次性）", card.name, card.fp_cost));
                    }
                } else {
                    draw.add_rect([sx, sy], [sx + slot_w, sy + slot_h], rgba(14, 16, 24, 120))
                        .filled(true)
                        .rounding(3.0 * s)
                        .build();
                    draw.add_rect([sx, sy], [sx + slot_w, sy + slot_h], rgba(186, 162, 118, 42))
                        .rounding(3.0 * s)
                        .thickness(0.9 * s)
                        .build();
                    let idx_lbl = format!("{}", i + 1);
                    let lsz = ui.calc_text_size(&idx_lbl);
                    ui.set_cursor_screen_pos([sx + (slot_w - lsz[0]) * 0.5, sy + (slot_h - lsz[1]) * 0.5]);
                    ui.text_colored([0.52, 0.49, 0.44, 0.45], &idx_lbl);
                }
            }

            // 6. 底部按键提示条（微缩键帽样式，动态跟随自定义键位）
            let k_cycle = crate::options::short_label(erdtree_tower::options::Hotkey::FoolCycle);
            let k_summon = crate::options::short_label(erdtree_tower::options::Hotkey::FoolSummon);
            let k_toggle = crate::options::short_label(erdtree_tower::options::Hotkey::PossessToggle);
            let foot_y = cy + 126.0 * s;
            let mut fx = hero_x;
            let v_bd = if pulse > 0.05 { rgba(248, 218, 134, 240) } else { rgba(206, 178, 124, 125) };
            let kw_v = draw_pill(ui, &draw, fx, foot_y, k_cycle, rgba(24, 28, 42, 225), v_bd, [0.96, 0.88, 0.68, 0.98], s);
            fx += kw_v + 4.0 * s;
            ui.set_cursor_screen_pos([fx, foot_y + 2.0 * s]);
            ui.text_colored([0.82, 0.79, 0.72, 0.92], "随时切牌");
            fx += ui.calc_text_size("随时切牌")[0] + 12.0 * s;

            let can_summon = snap.in_combat
                && snap.cooldown_left_secs <= 0.05
                && snap.deck.get(snap.selected).is_some_and(|c| snap.player_fp >= c.fp_cost);
            let (b_bg, b_bd, b_key_col, b_txt_col) = if can_summon {
                (rgba(48, 38, 18, 225), rgba(242, 204, 114, 195), [1.0, 0.90, 0.60, 1.0], [0.96, 0.86, 0.60, 0.98])
            } else {
                (rgba(22, 24, 34, 200), rgba(132, 124, 112, 95), [0.68, 0.65, 0.60, 0.82], [0.64, 0.62, 0.58, 0.78])
            };
            let kw_b = draw_pill(ui, &draw, fx, foot_y, k_summon, b_bg, b_bd, b_key_col, s);
            fx += kw_b + 4.0 * s;
            ui.set_cursor_screen_pos([fx, foot_y + 2.0 * s]);
            ui.text_colored(b_txt_col, "消耗唤影");

            // 右侧辅助提示（附身可用标记或替身名）
            if let Some(pname) = &snap.phantom_name {
                let p_short: String = pname.chars().take(6).collect();
                let label = format!("★ {p_short}");
                let lw = ui.calc_text_size(&label)[0];
                ui.set_cursor_screen_pos([hero_x + hero_w - lw, foot_y + 2.0 * s]);
                ui.text_colored([0.96, 0.84, 0.52, 0.95], &label);
            } else if snap.deck.get(snap.selected).is_some_and(|c| c.can_possess) {
                let label = format!("[{k_toggle}] 可附身");
                let lw = ui.calc_text_size(&label)[0];
                ui.set_cursor_screen_pos([hero_x + hero_w - lw, foot_y + 2.0 * s]);
                ui.text_colored([0.96, 0.82, 0.46, 0.92], &label);
            } else if snap.deck.len() > 1 {
                let label = format!("Shift+{k_cycle} 反切");
                let lw = ui.calc_text_size(&label)[0];
                ui.set_cursor_screen_pos([hero_x + hero_w - lw, foot_y + 2.0 * s]);
                ui.text_colored([0.62, 0.60, 0.56, 0.72], &label);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleeve_and_last_card_require_actual_consumption() {
        let mut run = Run::new(1, Class::Fool);
        run.embers.extend([Ember::FoolSleeve, Ember::FoolLastCard, Ember::FoolSolo]);
        let retained = Summon::card(&run, 1, 34);
        assert!(!retained.spent && !retained.last_card);
        assert_eq!(retained.duration, Duration::from_secs(20));
        let last = Summon::card(&run, 1, 35);
        assert!(last.spent && last.last_card);
        assert_eq!(last.duration, Duration::from_secs(30));
        assert!(!Summon::card(&run, 2, 35).last_card);
        run.embers.retain(|e| *e != Ember::FoolSolo);
        assert_eq!(Summon::card(&run, 1, 99).duration, Duration::from_millis(22500));
        run.extensions.set_state(DECK_STATE_KEY, "").unwrap();
        let mut m = Manager::default();
        m.ensure_deck(&mut run);
        assert!(m.deck.is_empty());
    }

    #[test]
    fn shield_then_share_then_joke_are_capped_and_once_only() {
        let now = Instant::now();
        let mut d = Defense { player: 1, vessel: 2, player_hp: 200, share_budget: 500, can_save: true, ..Default::default() };
        d.curtain(2000, 1000, now);
        assert_eq!(d.shield, 250);
        assert_eq!(d.protect(9, 200, 700, now), 700);
        assert_eq!(d.protect(1, 200, 350, now), 65);
        assert_eq!(d.share_due, 35);
        assert_eq!(d.protect(2, 90000, 300, now), 134);
        assert!(d.consume_due && d.saved);
        assert_eq!(d.protect(1, 1, 500, now), 0);
        assert_eq!(d.protect(1, 350, 1000, now + Duration::from_secs(3)), 650);
        assert_eq!(d.share_due, 490);
        assert_eq!(d.protect(1, 350, 1000, now + Duration::from_secs(4)), 990);
        d.curtain(200, 1000, now);
        assert_eq!(d.shield, 60);
        assert_eq!(d.protect(1, 350, 100, now + Duration::from_secs(10)), 100);
    }

    #[test]
    fn consumed_cards_are_not_reissued_by_repeated_kill_reports() {
        let mut run = Run::new(1, Class::Fool);
        let mut m = Manager::default();
        let enemy = Enemy {
            name: "Elite", model: 3000, npc: 30000000, think: 30000000,
            act: 1, kind: NodeKind::Elite, bar: 0, retired: false, dlc: false,
            solo: false, appended: false, extended: false,
        };
        m.steal_from_specs(&mut run, &[enemy]);
        assert_eq!(m.deck.pop().unwrap().model, 3000);
        m.save_deck(&mut run);
        m.steal_from_specs(&mut run, &[enemy]);
        assert!(!m.deck.iter().any(|c| c.model == 3000));
        m.stolen_this_fight.clear();
        m.steal_from_specs(&mut run, &[enemy]);
        assert_eq!(m.deck.pop().unwrap().model, 3000);
    }

    #[test]
    fn deck_roundtrip_and_tier_eviction() {
        let mut deck = vec![ShadowCard::starter()];
        for i in 0..5 {
            assert!(insert_card(
                &mut deck,
                ShadowCard {
                    name: format!("普通怪{i}"),
                    model: 3000 + i,
                    npc: 30000000 + i,
                    think: 30000000,
                    chara_init: 0,
                    tier: 0,
                }
            ));
        }
        assert_eq!(deck.len(), MAX_DECK);
        // 插入 Boss 牌应替换最旧的普通怪（tier=0），保留起手精英牌
        assert!(insert_card(
            &mut deck,
            ShadowCard {
                name: "“米凯拉的锋刃”玛莲妮亚".to_owned(),
                model: 2120,
                npc: 950_000_292,
                think: 21_200_000,
                chara_init: 0,
                tier: 2,
            }
        ));
        assert_eq!(deck.len(), MAX_DECK);
        assert!(deck.iter().any(|c| c.model == 2100));
        assert!(deck.iter().any(|c| c.model == 2120));
        assert!(!deck.iter().any(|c| c.model == 3000));

        let encoded = encode_deck(&deck);
        assert!(encoded.len() <= MAX_CUSTOM_STATE_VALUE_BYTES);
        let decoded = decode_deck(&encoded);
        assert_eq!(decoded, deck);
        // 消耗完毕后空牌库不再自动重生起手牌
        assert!(decode_deck("").is_empty());
    }

    #[test]
    fn adaptive_phantom_scales_grow_with_act_stats_and_blessing() {
        let (hp_early, atk_early, cut_early) =
            adaptive_phantom_scales(1, 1, [15, 15, 10, 10, 10], 0, 800);
        let (hp_late, atk_late, cut_late) =
            adaptive_phantom_scales(3, 1, [60, 55, 15, 15, 10], 12, 1800);
        assert!(hp_late > hp_early * 2);
        assert!(atk_late > atk_early * 2.0);
        assert!(cut_late < cut_early);
        // 第 1 幕首领基础倍率低于普通怪以防碾压，但生命上限更高
        let (hp_boss, atk_boss, _) =
            adaptive_phantom_scales(1, 2, [20, 20, 10, 10, 10], 0, 900);
        let (hp_norm, atk_norm, _) =
            adaptive_phantom_scales(1, 0, [20, 20, 10, 10, 10], 0, 900);
        assert!(hp_boss > hp_norm);
        assert!(atk_boss < atk_norm);
    }
}
