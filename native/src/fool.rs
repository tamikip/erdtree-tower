//! 内置职业「愚者」（`tower:fool` · 窃影幻化）：
//! - 击败任意敌人（含原版、22 位褪色者 NPC 及拓展包全部 184 只怪物）时自动收录其「影牌」（上限 6 张，持久化到 `run.extensions.custom_state["tower:fool_deck"]`）。
//! - 战斗中按 `V` 切牌、按 `B` 消耗专注唤出所选怪物的友方全招式幻影替身（`team_type = 47`，保留完整原版 AI 招式池），
//!   同时愚者本体进入 4 秒「虚影潜行」（半透明幽影 + 30% 减伤）。
//! - 替身由独立管理器维护，离场/胜负/重唤时自动遣散，不掉落卢恩与物品，不干扰胜利计数与联机同步。

use std::{
    collections::VecDeque,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

use eldenring::cs::{ChrDebugSpawnRequest, FieldInsHandle, WorldChrMan};
use erdtree_tower::{
    Class, NodeKind, Run,
    plugin_api::{ClassRules, CustomClassDef, MAX_CUSTOM_STATE_VALUE_BYTES},
};
use fromsoftware_shared::F32Vector4;
use hudhook::imgui::{Condition, ImColor32, Key, Ui, WindowFlags};

use crate::enemies::Enemy;

pub const CLASS_ID: &str = "tower:fool";
const DECK_STATE_KEY: &str = "tower:fool_deck";
const MAX_DECK: usize = 6;

const PHANTOM_DURATION: Duration = Duration::from_secs(25);
const SUMMON_COOLDOWN: Duration = Duration::from_secs(6);
const VEIL_DURATION: Duration = Duration::from_secs(4);
const SPAWN_BIND_TIMEOUT: Duration = Duration::from_secs(4);
const TOAST_DURATION: Duration = Duration::from_secs(4);

const FOOL_PORTRAIT_W: u32 = 220;
const FOOL_PORTRAIT_H: u32 = 210;
const FOOL_PORTRAIT: &[u8] = include_bytes!("fool_portrait.rgba");

pub fn is_fool(run: &Run) -> bool {
    run.extensions.custom_class.as_deref() == Some(CLASS_ID)
}

/// 注册内置职业「愚者」及其油画立绘到职业列表（不计入外部联机插件指纹）。
pub fn register() {
    let def = CustomClassDef {
        id: CLASS_ID.to_owned(),
        name: "愚者".to_owned(),
        role: "窃影 · 幻化替身".to_owned(),
        passive_name: "窃影".to_owned(),
        passive_desc: "击败任意敌人可收录其影牌（上限 6 张，含拓展包怪物与首领）。战斗中按 V 切牌、按 B 消耗专注唤出该怪物的全招式友方替身，同时自身进入 4 秒虚影潜行（减伤 30%）。".to_owned(),
        base_class: Class::Confessor,
        starting_items: Vec::new(),
        starting_talisman: 6010, // 隐身面纱
        rules: ClassRules {
            flags: ClassRules::REPLACE_KIT | ClassRules::DISABLE_BASE_PASSIVE,
            // 槽位顺序：[左手1, 右手1, 左手2, 右手2, 左手3, 右手3]
            weapons: [33_000_000, 1_030_000, 31_330_000, 0, 0, 0],
            ammo: [0; 4],
            ammo_count: [0; 4],
            // 黑刀全套
            armor: [180_000, 180_100, 180_200, 180_300],
            // 辉石魔砾 + 黑夜彗星
            spells: [4000, 4620],
        },
    };
    crate::plugin_host::register_builtin_class(
        def,
        Some((FOOL_PORTRAIT_W, FOOL_PORTRAIT_H, FOOL_PORTRAIT)),
    );
}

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
        if spec.model == 1000 || (spec.model <= 0 && chara_init <= 0) {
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
        if p[0].is_empty() {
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
    if out.is_empty() {
        out.push(ShadowCard::starter());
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

fn scaled_phantom_hp(act: u8, tier: u8) -> i32 {
    let base: f32 = match act {
        1 => 950.0,
        2 => 1850.0,
        3 => 3100.0,
        _ => 4400.0,
    };
    let mult: f32 = match tier {
        2 => 1.75,
        1 => 1.35,
        _ => 1.0,
    };
    (base * mult).round().clamp(400.0, 12000.0) as i32
}

#[derive(Clone, Copy)]
enum HudCommand {
    Cycle(isize),
    Select(usize),
    Summon,
}

#[derive(Clone, Default)]
struct HudSnapshot {
    active: bool,
    in_combat: bool,
    deck: Vec<(String, u8, i32, bool)>,
    selected: usize,
    phantom_name: Option<String>,
    phantom_left_secs: f32,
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

struct PendingPhantom {
    card: ShadowCard,
    act: u8,
    requested_at: Instant,
}

struct ActivePhantom {
    name: String,
    handle: FieldInsHandle,
    address: usize,
    expires: Instant,
}

#[derive(Default)]
pub struct Manager {
    run_seed: Option<u64>,
    deck: Vec<ShadowCard>,
    selected: usize,
    pending: Option<PendingPhantom>,
    active: Option<ActivePhantom>,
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
        chr.debug_flags.set_character_disabled(true);
    }
}

impl Manager {
    fn ensure_deck(&mut self, run: &mut Run) {
        let raw = run.extensions.custom_state.get(DECK_STATE_KEY).cloned();
        if self.run_seed != Some(run.seed) || self.deck.is_empty() {
            self.run_seed = Some(run.seed);
            self.deck = raw.as_deref().map_or_else(|| vec![ShadowCard::starter()], decode_deck);
            self.selected = self.selected.min(self.deck.len().saturating_sub(1));
            if raw.is_none() {
                let _ = run.extensions.set_state(DECK_STATE_KEY, encode_deck(&self.deck));
            }
        }
    }

    fn save_deck(&self, run: &mut Run) {
        let _ = run.extensions.set_state(DECK_STATE_KEY, encode_deck(&self.deck));
    }

    fn set_toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now() + TOAST_DURATION));
    }

    fn restore_player_veil(&mut self, world: &mut WorldChrMan) {
        if self.veil_applied {
            if let Some(player) = world.main_player.as_mut() {
                player.chr_ins.base_transparency = 1.0;
                player.chr_ins.base_transparency_modifier = 1.0;
            }
            self.veil_applied = false;
        }
        self.veil_until = None;
        self.veil_last_hp = None;
    }

    pub fn clear(&mut self, world: &mut WorldChrMan) {
        if let Some(a) = self.active.take() {
            dismiss_chr(world, &a.handle, a.address);
        }
        self.pending = None;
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
            self.set_toast(format!("✦ 窃影收录：「{name}」"));
            crate::log(format!("FOOL stole shadow card: {name} (deck={})", self.deck.len()));
        }
    }

    pub fn sync_idle(&mut self, world: &mut WorldChrMan, run: Option<&mut Run>) {
        if self.active.is_some() || self.pending.is_some() || self.veil_applied {
            self.clear(world);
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
        if let Some(card) = self.deck.get(self.selected)
            && let Some(form_idx) = crate::possess::form_index_by_model(card.model)
        {
            crate::possess::select_form_silent(form_idx);
        }
    }

    pub fn tick_combat(
        &mut self,
        world: &mut WorldChrMan,
        run: &mut Run,
        dead_specs: &[Enemy],
        player_dead: bool,
    ) {
        if !is_fool(run) {
            let _ = take_cmds();
            if let Ok(mut hud) = HUD_STATE.lock() {
                hud.active = false;
            }
            return;
        }
        self.ensure_deck(run);
        if !dead_specs.is_empty() {
            self.steal_from_specs(run, dead_specs);
        }
        let now = Instant::now();
        if player_dead {
            self.clear(world);
            self.publish_hud(true, 0);
            return;
        }

        // 1. 维护 4 秒虚影潜行（半透明 + 30% 减伤）
        if let Some(until) = self.veil_until {
            if now >= until {
                self.restore_player_veil(world);
            } else if let Some(player) = world.main_player.as_mut() {
                player.chr_ins.base_transparency = 0.34;
                player.chr_ins.base_transparency_modifier = 0.34;
                self.veil_applied = true;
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

        // 2. 维护活跃替身生命周期
        if let Some(act) = &self.active {
            let expired = now >= act.expires;
            let alive = world
                .chr_ins_by_handle(&act.handle)
                .filter(|c| std::ptr::from_ref(*c) as usize == act.address)
                .is_some_and(|c| {
                    c.modules.data.hp > 0
                        && !c.chr_flags1c5.death_flag()
                        && !c.debug_flags.character_disabled()
                });
            if expired || !alive {
                let old = self.active.take().unwrap();
                if expired {
                    dismiss_chr(world, &old.handle, old.address);
                }
            }
        }

        // 3. 绑定待生成的怪影替身
        if let Some(pending) = &self.pending {
            let mut bound = None;
            if let Some(created) = world.debug_chr_creator.last_created_chr {
                let chr = unsafe { created.as_ref() };
                let handle = chr.field_ins_handle;
                let address = std::ptr::from_ref(chr) as usize;
                let dup = self.active.as_ref().is_some_and(|a| a.handle == handle);
                if !dup
                    && chr.npc_id == pending.card.model
                    && chr.npc_param_id == pending.card.npc
                    && chr.modules.data.hp > 0
                    && !chr.chr_flags1c5.death_flag()
                {
                    bound = Some((handle, address, pending.card.clone(), pending.act));
                }
            }
            if let Some((handle, address, card, act)) = bound {
                if let Some(chr) = world.chr_ins_by_handle_mut(&handle) {
                    chr.team_type = 47; // SpiritSummon：对所有敌对怪物主动进攻，对玩家与队友零友伤
                    chr.chr_flags1c6.set_had_dropped_item(true);
                    chr.chr_flags1c6.set_has_dropped_runes(true);
                    chr.base_transparency = 0.78;
                    chr.base_transparency_modifier = 0.78;
                    let hp = scaled_phantom_hp(act, card.tier);
                    chr.modules.data.max_hp = hp;
                    chr.modules.data.hp = hp;
                    crate::log(format!(
                        "FOOL_SUMMON bound {} model={} npc={} hp={} team=47",
                        card.name, card.model, card.npc, hp
                    ));
                }
                self.active = Some(ActivePhantom {
                    name: card.name,
                    handle,
                    address,
                    expires: now + PHANTOM_DURATION,
                });
                self.pending = None;
                world.debug_chr_creator.last_created_chr = None;
            } else if now.duration_since(pending.requested_at) >= SPAWN_BIND_TIMEOUT {
                crate::log(format!("FOOL_SUMMON bind timed out: {}", pending.card.name));
                self.pending = None;
                self.set_toast("唤影未能响应，请稍后重试");
            }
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
                HudCommand::Summon => self.try_summon(world, run.act, now),
                _ => {}
            }
        }

        let fp = world
            .main_player
            .as_ref()
            .map_or(0, |p| p.chr_ins.modules.data.fp);
        self.publish_hud(true, fp);
    }

    fn try_summon(&mut self, world: &mut WorldChrMan, act: u8, now: Instant) {
        if self.pending.is_some() || world.debug_chr_creator.spawn {
            return;
        }
        if let Some(cd) = self.cooldown_until
            && now < cd
        {
            return;
        }
        let Some(card) = self.deck.get(self.selected).cloned() else {
            return;
        };
        let cost = card.fp_cost();
        let Some((pos, yaw, cur_fp)) = world.main_player.as_ref().map(|p| {
            let ph = &p.chr_ins.modules.physics;
            let yaw = ph.orientation.1;
            let px = ph.position.0 + yaw.sin() * 2.8;
            let py = ph.position.1 + 0.15;
            let pz = ph.position.2 + yaw.cos() * 2.8;
            ([px, py, pz], yaw, p.chr_ins.modules.data.fp)
        }) else {
            return;
        };
        if cur_fp < cost {
            self.set_toast(format!("专注值不足（需要 {cost} FP）"));
            return;
        }

        // 遣散上一只替身
        if let Some(old) = self.active.take() {
            dismiss_chr(world, &old.handle, old.address);
        }

        // 扣除专注 + 开启 4 秒虚影潜行
        if let Some(player) = world.main_player.as_mut() {
            player.chr_ins.modules.data.fp = (cur_fp - cost).max(0);
            self.veil_last_hp = Some(player.chr_ins.modules.data.hp);
        }
        self.veil_until = Some(now + VEIL_DURATION);
        self.cooldown_until = Some(now + SUMMON_COOLDOWN);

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
                event_entity_id: 0,
                talk_id: -1,
                pos_x: pos[0],
                pos_y: pos[1],
                pos_z: pos[2],
            },
        );
        self.set_toast(format!("✦ 唤影：「{}」", card.name));
        self.pending = Some(PendingPhantom {
            card,
            act,
            requested_at: now,
        });
    }

    pub fn on_victory(&mut self, world: &mut WorldChrMan, run: &mut Run, specs: &[Enemy]) {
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
                .map(|c| {
                    (
                        c.name.clone(),
                        c.tier,
                        c.fp_cost(),
                        crate::possess::form_index_by_model(c.model).is_some(),
                    )
                })
                .collect();
            hud.selected = self.selected.min(self.deck.len().saturating_sub(1));
            hud.phantom_name = self.active.as_ref().map(|a| a.name.clone());
            hud.phantom_left_secs = self
                .active
                .as_ref()
                .map_or(0.0, |a| a.expires.saturating_duration_since(now).as_secs_f32());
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

/// 屏幕左下角「愚者牌库」微型星夜黑金 HUD（仅选用愚者职业时显示）。
pub fn draw_hud(ui: &Ui, visible: bool) {
    if !visible {
        return;
    }
    let snap = match HUD_STATE.lock() {
        Ok(s) if s.active && !s.deck.is_empty() => s.clone(),
        _ => return,
    };

    if !ui.io().want_text_input {
        if ui.is_key_pressed(Key::V) {
            push_cmd(HudCommand::Cycle(1));
        }
        if snap.in_combat && ui.is_key_pressed(Key::B) {
            push_cmd(HudCommand::Summon);
        }
    }

    let size = ui.io().display_size;
    let s = (size[0] / 1600.0).min(size[1] / 900.0).clamp(0.65, 1.5);
    let w = 296.0 * s;
    let h = 114.0 * s;
    let x = 28.0 * s;
    let y = size[1] - 252.0 * s;

    let flags = WindowFlags::NO_TITLE_BAR
        | WindowFlags::NO_RESIZE
        | WindowFlags::NO_MOVE
        | WindowFlags::NO_SCROLLBAR
        | WindowFlags::NO_SAVED_SETTINGS
        | WindowFlags::NO_BACKGROUND
        | WindowFlags::NO_FOCUS_ON_APPEARING;

    ui.window("##fool_hud")
        .position([x, y], Condition::Always)
        .size([w, h + 34.0 * s], Condition::Always)
        .flags(flags)
        .build(|| {
            let draw = ui.get_window_draw_list();
            let now = Instant::now();

            // 顶部轻提示（窃影收录 / 唤影反馈）
            if let Some((msg, exp)) = &snap.toast
                && now < *exp
            {
                let fade = exp.saturating_duration_since(now).as_secs_f32().min(0.6) / 0.6;
                let a = (fade * 235.0) as u8;
                draw.add_rect_filled_multicolor(
                    [x, y],
                    [x + w, y + 26.0 * s],
                    ImColor32::from_rgba(12, 14, 24, (a as f32 * 0.82) as u8),
                    ImColor32::from_rgba(12, 14, 24, (a as f32 * 0.20) as u8),
                    ImColor32::from_rgba(12, 14, 24, (a as f32 * 0.20) as u8),
                    ImColor32::from_rgba(12, 14, 24, (a as f32 * 0.82) as u8),
                );
                ui.set_cursor_screen_pos([x + 10.0 * s, y + 4.0 * s]);
                ui.text_colored([0.96, 0.86, 0.60, fade], msg);
            }

            let cy = y + 30.0 * s;
            // 黑金星夜卡片底
            draw.add_rect_filled_multicolor(
                [x, cy],
                [x + w, cy + h],
                ImColor32::from_rgba(10, 13, 24, 212),
                ImColor32::from_rgba(8, 10, 19, 198),
                ImColor32::from_rgba(6, 8, 15, 218),
                ImColor32::from_rgba(10, 12, 22, 224),
            );
            draw.add_rect([x, cy], [x + w, cy + h], ImColor32::from_rgba(216, 186, 126, 120))
                .rounding(5.0 * s)
                .thickness(1.0 * s)
                .build();
            draw.add_line(
                [x + 12.0 * s, cy + 1.0 * s],
                [x + w - 12.0 * s, cy + 1.0 * s],
                ImColor32::from_rgba(244, 220, 166, 175),
            )
            .thickness(1.0 * s)
            .build();

            let (ref name, tier, cost, can_possess) = snap.deck[snap.selected];
            let tier_color = match tier {
                2 => [0.97, 0.82, 0.44, 1.0],
                1 => [0.76, 0.68, 0.98, 1.0],
                _ => [0.88, 0.91, 0.96, 1.0],
            };
            let tier_tag = match tier {
                2 => "首领",
                1 => "精英",
                _ => "怪影",
            };

            // 第 1 行：标题 + 状态
            ui.set_cursor_screen_pos([x + 12.0 * s, cy + 8.0 * s]);
            ui.text_colored(
                [0.89, 0.78, 0.56, 0.95],
                format!("◇ 愚者牌库 ({}/{})", snap.deck.len(), MAX_DECK),
            );
            let status_text = if snap.veil_left_secs > 0.1 {
                format!("虚影潜行 {:.0}s", snap.veil_left_secs.ceil())
            } else if snap.phantom_left_secs > 0.1 {
                format!("替身 {:.0}s", snap.phantom_left_secs.ceil())
            } else if snap.cooldown_left_secs > 0.1 {
                format!("冷却 {:.0}s", snap.cooldown_left_secs.ceil())
            } else if snap.in_combat {
                "就绪".to_owned()
            } else {
                "战前整备".to_owned()
            };
            let st_col = if snap.veil_left_secs > 0.1 {
                [0.58, 0.84, 1.0, 1.0]
            } else if snap.phantom_left_secs > 0.1 {
                [0.95, 0.83, 0.54, 1.0]
            } else if snap.cooldown_left_secs > 0.1 {
                [0.72, 0.68, 0.62, 0.85]
            } else {
                [0.64, 0.92, 0.76, 0.95]
            };
            ui.set_cursor_screen_pos([x + w - 98.0 * s, cy + 8.0 * s]);
            ui.text_colored(st_col, status_text);

            // 第 2 行：当前影牌名
            ui.set_cursor_screen_pos([x + 12.0 * s, cy + 34.0 * s]);
            ui.text_colored(tier_color, format!("[{tier_tag}] {name}"));

            // 第 3 行：牌位点（可点选）
            for i in 0..snap.deck.len() {
                let px = x + 12.0 * s + (i as f32) * 26.0 * s;
                let py = cy + 62.0 * s;
                let on = i == snap.selected;
                let c = match snap.deck[i].1 {
                    2 => ImColor32::from_rgba(242, 206, 114, if on { 255 } else { 115 }),
                    1 => ImColor32::from_rgba(182, 162, 246, if on { 255 } else { 115 }),
                    _ => ImColor32::from_rgba(206, 214, 228, if on { 245 } else { 95 }),
                };
                draw.add_rect([px, py], [px + 20.0 * s, py + 12.0 * s], c)
                    .filled(on)
                    .rounding(2.0 * s)
                    .build();
                ui.set_cursor_screen_pos([px, py]);
                if ui.invisible_button(format!("##fcard_{i}"), [20.0 * s, 12.0 * s]) {
                    push_cmd(HudCommand::Select(i));
                }
            }

            // 第 4 行：操作提示
            ui.set_cursor_screen_pos([x + 12.0 * s, cy + 84.0 * s]);
            let fp_ok = snap.player_fp >= cost;
            let summon_col = if snap.in_combat && snap.cooldown_left_secs <= 0.05 && fp_ok {
                [0.95, 0.84, 0.58, 0.96]
            } else {
                [0.64, 0.62, 0.58, 0.78]
            };
            ui.text_colored([0.78, 0.76, 0.70, 0.88], "[V] 切牌");
            ui.same_line_with_spacing(0.0, 14.0 * s);
            ui.text_colored(summon_col, format!("[B] 唤影 {cost}FP"));
            if can_possess {
                ui.same_line_with_spacing(0.0, 12.0 * s);
                ui.text_colored([0.98, 0.84, 0.44, 0.98], "[N] 附身");
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
