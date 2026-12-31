//! 愚者联机远程视觉镜像（Remote Fool Puppet）：
//! - 当队友使用愚者附身变身时，房主通过 `Order::FoolPoses` 广播其形态、朝向与动作序号；
//! - 本机在队友的远程 `PlayerIns` 实时 60 FPS 坐标上刷出一只纯视觉怪物镜像（`team_type = 0` 中立无伤害、无碰撞、无仇恨），
//!   同步播放相同的攻击/翻滚/移动动画，并暂时隐藏队友的人形本体，解除变身或换房后自动清理并恢复人形。

use std::{
    collections::{HashMap, HashSet},
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use eldenring::{
    cs::{
        ChrActions, ChrDebugSpawnRequest, ChrIns, ChrLoadStatus, FieldInsHandle, NpcParam,
        NpcThinkParam, OmissionMode, SoloParamRepository, WorldChrMan,
    },
    position::HavokPosition,
    rotation::Quaternion,
};
use erdtree_tower::party_game::FoolPose;
use fromsoftware_shared::{F32Vector4, FromStatic};

const SPAWN_TIMEOUT: Duration = Duration::from_secs(12);
const ANIM_HOLD: Duration = Duration::from_millis(850);
/// 联机远程视觉镜像专属实体标签：每帧清扫快速变身/取消残留的孤儿镜像怪，绝不产生野生敌怪。
pub const PUPPET_ENTITY_TAG: i32 = 959_999_778;

static PUPPET_ACTIVE: AtomicBool = AtomicBool::new(false);
static ACTIVE_HANDLES: LazyLock<Mutex<Vec<FieldInsHandle>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

pub fn active() -> bool {
    PUPPET_ACTIVE.load(Ordering::Acquire)
}

pub fn is_puppet(handle: FieldInsHandle) -> bool {
    if !active() {
        return false;
    }
    ACTIVE_HANDLES
        .try_lock()
        .ok()
        .is_some_and(|list| list.contains(&handle))
}

fn sync_active_handles(peers: &HashMap<u64, PeerPuppet>) {
    PUPPET_ACTIVE.store(!peers.is_empty(), Ordering::Release);
    if let Ok(mut list) = ACTIVE_HANDLES.lock() {
        list.clear();
        list.extend(peers.values().map(|p| p.handle));
    }
}

fn live_created_puppet(world: &WorldChrMan) -> Option<&ChrIns> {
    let target = world.debug_chr_creator.last_created_chr?.as_ptr() as usize;
    world
        .chr_sets
        .iter()
        .flatten()
        .flat_map(|s| s.characters())
        .find(|c| std::ptr::from_ref(*c) as usize == target)
        .map(|c| &*c)
}

fn cancel_pending_creator(world: &mut WorldChrMan, form_idx: u16, peers: &HashMap<u64, PeerPuppet>) {
    let forms = crate::possess::forms();
    let Some(form) = forms.get(form_idx as usize) else {
        return;
    };
    if world.debug_chr_creator.init_data.npc_param_id == form.npc
        && world.debug_chr_creator.init_data.event_entity_id == PUPPET_ENTITY_TAG
    {
        world.debug_chr_creator.spawn = false;
    }
    if let Some((h, addr, tagged)) = live_created_puppet(world).map(|c| {
        (
            c.field_ins_handle,
            std::ptr::from_ref(c) as usize,
            c.event_entity_id == PUPPET_ENTITY_TAG as u32,
        )
    }) {
        if tagged && !peers.values().any(|p| p.handle == h && p.address == addr) {
            dismiss_puppet(world, &h, addr);
            world.debug_chr_creator.last_created_chr = None;
        }
    }
}

fn sweep_orphan_puppets(
    peers: &HashMap<u64, PeerPuppet>,
    pending: Option<&PendingPuppet>,
    world: &mut WorldChrMan,
) {
    let forms = crate::possess::forms();
    let mut orphans: Vec<(FieldInsHandle, usize)> = Vec::new();
    for chr in world
        .chr_sets
        .iter()
        .flatten()
        .flat_map(|set| set.characters())
    {
        if chr.event_entity_id != PUPPET_ENTITY_TAG as u32 {
            continue;
        }
        let handle = chr.field_ins_handle;
        let addr = std::ptr::from_ref(chr) as usize;
        if peers.values().any(|p| p.handle == handle && p.address == addr) {
            continue;
        }
        if let Some(pend) = pending
            && let Some(form) = forms.get(pend.form_idx as usize)
            && chr.npc_id == form.model
            && chr.npc_param_id == form.npc
            && world
                .debug_chr_creator
                .last_created_chr
                .is_some_and(|ptr| ptr.as_ptr() as usize == addr)
        {
            continue;
        }
        orphans.push((handle, addr));
    }
    for (handle, addr) in orphans {
        dismiss_puppet(world, &handle, addr);
        crate::log(format!("FOOL_PUPPET swept orphan puppet handle={handle}"));
    }
}

struct PeerPuppet {
    form_idx: u16,
    block: i32,
    handle: FieldInsHandle,
    address: usize,
    yaw: f32,
    last_anim_seq: u32,
    last_moving: u8,
    anim_until: Instant,
}

struct PendingPuppet {
    peer_id: u64,
    form_idx: u16,
    block: i32,
    requested_at: Instant,
}

#[derive(Default)]
pub struct Manager {
    sweep: crate::spawn_guard::OrphanSweep,
    peers: HashMap<u64, PeerPuppet>,
    hidden_players: HashSet<u64>,
    pending: Option<PendingPuppet>,
}

fn yaw_to_quat(yaw: f32) -> Quaternion {
    let half = yaw * 0.5;
    Quaternion(0.0, half.sin(), 0.0, half.cos())
}

fn step_yaw(current: f32, target: f32, max_delta: f32) -> f32 {
    let diff = (target - current + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    current + diff.clamp(-max_delta, max_delta)
}

fn configure_visual_puppet(chr: &mut ChrIns) {
    // 使用友方骨灰阵营 47（SpiritSummon），防止播放攻击动画时对队友触发碰撞、硬直或击飞；
    // 同时 damage.rs 对所有远程镜像的攻击伤害一律归零，确保纯视觉不干扰战斗。
    chr.team_type = 47;
    chr.chr_flags1c5.set_is_invincible(true);
    chr.debug_flags.set_disabled_hit(true);
    chr.debug_flags.set_disabled_secondary_actions(true);
    chr.chr_flags1c4.set_no_gravity(true);
    chr.chr_flags1c4.set_force_update(true);
    chr.chr_flags1c4.set_skip_omission_mode_updates(true);
    chr.omission_mode_override = OmissionMode::Normal;
    chr.chr_flags1c6.set_had_dropped_item(true);
    chr.chr_flags1c6.set_has_dropped_runes(true);
    chr.chr_ctrl.flags.set_disable_player_collision(true);
    chr.chr_ctrl
        .flags
        .set_disable_character_capsule_collision(true);
    chr.modules.action_request.npc_action_id = -1;
    chr.modules.action_request.action_requests = ChrActions(0);
    chr.modules.action_request.new_action_presses = ChrActions(0);
    chr.modules.action_request.queued_action_inputs = ChrActions(0);
}

fn dismiss_puppet(world: &mut WorldChrMan, handle: &FieldInsHandle, address: usize) {
    if let Some(chr) = world
        .chr_ins_by_handle_mut(handle)
        .filter(|c| std::ptr::from_ref(&**c) as usize == address)
    {
        chr.team_type = 47;
        chr.event_entity_id = 0;
        chr.chr_flags1c5.set_is_invincible(true);
        chr.debug_flags.set_disabled_hit(true);
        chr.debug_flags.set_disabled_secondary_actions(true);
        let ph = &mut chr.modules.physics;
        ph.position.1 -= 200.0;
        ph.last_update_position = ph.position;
        ph.chr_proxy_pos_update_requested = true;
        chr.chr_flags1c4.set_no_gravity(true);
        chr.debug_flags.set_character_disabled(true);
        chr.debug_flags.set_force_unloaded(true);
        chr.base_transparency = 0.0;
        chr.base_transparency_modifier = 0.0;
    }
}

fn restore_remote_player(world: &mut WorldChrMan, peer_id: u64) {
    let handles: Vec<FieldInsHandle> = world
        .player_chr_set
        .characters()
        .filter(|p| {
            p.player_session_holder
                .player_network_session
                .remote_identity
                == peer_id
        })
        .map(|p| p.chr_ins.field_ins_handle)
        .collect();
    for h in handles {
        if let Some(chr) = world.chr_ins_by_handle_mut(&h) {
            chr.base_transparency = 1.0;
            chr.base_transparency_modifier = 1.0;
        }
    }
}

impl Manager {
    pub fn clear(&mut self, world: &mut WorldChrMan) {
        let active=self.pending.is_some() || !self.peers.is_empty() || !self.hidden_players.is_empty();
        if !self.sweep.due(world,Instant::now(),active) { return; }
        if let Some(p) = self.pending.take() {
            cancel_pending_creator(world, p.form_idx, &self.peers);
        }
        for (_, puppet) in self.peers.drain() {
            dismiss_puppet(world, &puppet.handle, puppet.address);
        }
        for peer_id in self.hidden_players.drain() {
            restore_remote_player(world, peer_id);
        }
        sweep_orphan_puppets(&self.peers, None, world);
        sync_active_handles(&self.peers);
        crate::spawn_guard::set_puppet_spawning(false);
    }

    pub fn tick(
        &mut self,
        world: &mut WorldChrMan,
        local_id: u64,
        poses: &[(u64, FoolPose)],
        local_block: i32,
    ) {
        let forms = crate::possess::forms();
        let now = Instant::now();
        let mut wanted: HashMap<u64, FoolPose> = HashMap::new();
        for &(peer_id, pose) in poses {
            if peer_id == 0
                || peer_id == local_id
                || pose.block != local_block
                || (pose.form_idx as usize) >= forms.len()
            {
                continue;
            }
            wanted.insert(peer_id, pose);
        }

        // 1. 清理已解除变身、切换形态或离开当前区块的队友镜像
        let stale_peers: Vec<u64> = self
            .peers
            .iter()
            .filter_map(|(&peer_id, puppet)| {
                let keep = wanted
                    .get(&peer_id)
                    .is_some_and(|p| p.form_idx == puppet.form_idx && p.block == puppet.block);
                (!keep).then_some(peer_id)
            })
            .collect();
        if !stale_peers.is_empty() {
            for peer_id in stale_peers {
                if let Some(puppet) = self.peers.remove(&peer_id) {
                    dismiss_puppet(world, &puppet.handle, puppet.address);
                }
            }
            sync_active_handles(&self.peers);
        }
        let restore_ids: Vec<u64> = self
            .hidden_players
            .iter()
            .copied()
            .filter(|id| !wanted.contains_key(id))
            .collect();
        for peer_id in restore_ids {
            self.hidden_players.remove(&peer_id);
            restore_remote_player(world, peer_id);
        }
        if let Some(p) = &self.pending {
            let still_wanted = wanted
                .get(&p.peer_id)
                .is_some_and(|w| w.form_idx == p.form_idx && w.block == p.block);
            if !still_wanted || now.duration_since(p.requested_at) >= SPAWN_TIMEOUT {
                let expired = self.pending.take().unwrap();
                cancel_pending_creator(world, expired.form_idx, &self.peers);
            }
        }
        crate::spawn_guard::set_puppet_spawning(self.pending.is_some());

        // 2. 绑定异步刷出的远程视觉镜像怪物
        if let Some(pend) = &self.pending {
            let form = &forms[pend.form_idx as usize];
            let mut bound = None;
            let candidate = live_created_puppet(world).or_else(|| {
                world
                    .chr_sets
                    .iter()
                    .flatten()
                    .flat_map(|s| s.characters())
                    .find(|c| {
                        c.event_entity_id == PUPPET_ENTITY_TAG as u32
                            && c.npc_id == form.model
                            && c.npc_param_id == form.npc
                            && !self.peers.values().any(|p| p.handle == c.field_ins_handle)
                    })
                    .map(|c| &*c)
            });
            if let Some(chr) = candidate {
                let handle = chr.field_ins_handle;
                let address = std::ptr::from_ref(chr) as usize;
                let already_owned = self.peers.values().any(|p| p.handle == handle);
                let loaded = matches!(
                    unsafe { chr.chr_set_entry.as_ref() }.chr_load_status,
                    ChrLoadStatus::Active | ChrLoadStatus::ReadyForActivation
                );
                if !already_owned
                    && loaded
                    && chr.event_entity_id == PUPPET_ENTITY_TAG as u32
                    && chr.npc_id == form.model
                    && chr.npc_param_id == form.npc
                    && chr.modules.data.hp > 0
                    && !chr.chr_flags1c5.death_flag()
                {
                    bound = Some((pend.peer_id, pend.form_idx, pend.block, handle, address));
                }
            }
            if let Some((peer_id, form_idx, block, handle, address)) = bound {
                let pose = wanted.get(&peer_id).copied();
                let yaw = pose.map_or(0.0, |p| p.yaw_mrad as f32 / 1000.0);
                if let Some(chr) = world.chr_ins_by_handle_mut(&handle) {
                    configure_visual_puppet(chr);
                    chr.base_transparency = 1.0;
                    chr.base_transparency_modifier = 1.0;
                    chr.modules.event.idle_anim_id = forms[form_idx as usize].anim_idle;
                    chr.modules.physics.orientation = yaw_to_quat(yaw);
                    chr.modules.physics.interpolated_orientation = chr.modules.physics.orientation;
                }
                self.peers.insert(
                    peer_id,
                    PeerPuppet {
                        form_idx,
                        block,
                        handle,
                        address,
                        yaw,
                        last_anim_seq: pose.map_or(0, |p| p.anim_seq),
                        last_moving: 255,
                        anim_until: now,
                    },
                );
                self.pending = None;
                sync_active_handles(&self.peers);
                crate::spawn_guard::set_puppet_spawning(false);
                world.debug_chr_creator.last_created_chr = None;
                crate::log(format!(
                    "FOOL_PUPPET bound peer={peer_id} form={} model={}",
                    forms[form_idx as usize].name, forms[form_idx as usize].model
                ));
            }
        }

        // 3. 收集同区块内所有变身队友的实时 60 FPS 坐标，并隐藏其人形本体
        let mut peer_positions: HashMap<u64, HavokPosition> = HashMap::new();
        let mut hide_handles: Vec<(u64, FieldInsHandle)> = Vec::new();
        for p in world.player_chr_set.characters() {
            let pid = p
                .player_session_holder
                .player_network_session
                .remote_identity;
            if wanted.contains_key(&pid) {
                peer_positions.insert(pid, p.chr_ins.modules.physics.position);
                hide_handles.push((pid, p.chr_ins.field_ins_handle));
            }
        }
        for (pid, h) in hide_handles {
            if let Some(chr) = world.chr_ins_by_handle_mut(&h) {
                chr.base_transparency = 0.0;
                chr.base_transparency_modifier = 0.0;
                self.hidden_players.insert(pid);
            }
        }

        // 4. 为尚未生成镜像的队友发起安全刷怪（不与主刷怪队列、自身变身或唤影冲突）
        if self.pending.is_none()
            && !crate::spawn_guard::busy_for_puppet(world)
        {
            if let Some((&peer_id, &pose)) = wanted
                .iter()
                .find(|(pid, _)| !self.peers.contains_key(pid) && peer_positions.contains_key(pid))
            {
                let form = &forms[pose.form_idx as usize];
                let param_ok = unsafe { SoloParamRepository::instance() }.ok().is_some_and(|repo| {
                    repo.get::<NpcParam>(form.npc as u32).is_some()
                        && repo.get::<NpcThinkParam>(form.think as u32).is_some()
                });
                if param_ok && (!form.dlc || erdtree_tower::dlc::enemies_allowed()) {
                    let pos = peer_positions[&peer_id];
                    let yaw = pose.yaw_mrad as f32 / 1000.0;
                    unsafe {
                        let bytes = &mut world.debug_chr_creator.init_data as *mut _ as *mut u8;
                        bytes
                            .add(0x10)
                            .cast::<F32Vector4>()
                            .write(F32Vector4(0.0, yaw, 0.0, 0.0));
                        bytes.add(0xc8).write(0);
                    }
                    world.debug_chr_creator.last_created_chr = None;
                    crate::spawn_guard::spawn(
                        world,
                        &ChrDebugSpawnRequest {
                            chr_id: form.model,
                            npc_param_id: form.npc,
                            npc_think_param_id: form.think,
                            chara_init_param_id: 0,
                            event_entity_id: PUPPET_ENTITY_TAG,
                            talk_id: -1,
                            pos_x: pos.0,
                            pos_y: pos.1,
                            pos_z: pos.2,
                        },
                    );
                    self.pending = Some(PendingPuppet {
                        peer_id,
                        form_idx: pose.form_idx,
                        block: pose.block,
                        requested_at: now,
                    });
                    crate::spawn_guard::set_puppet_spawning(true);
                }
            }
        }

        // 5. 每帧 60 FPS 同步位置、朝向与出招/移动动画
        let mut dead_puppets = Vec::new();
        for (&peer_id, puppet) in &mut self.peers {
            let Some(&pose) = wanted.get(&peer_id) else {
                continue;
            };
            let Some(chr) = world
                .chr_ins_by_handle_mut(&puppet.handle)
                .filter(|c| std::ptr::from_ref(&**c) as usize == puppet.address)
            else {
                dead_puppets.push(peer_id);
                continue;
            };
            configure_visual_puppet(chr);
            if let Some(&pos) = peer_positions.get(&peer_id) {
                let ph = &mut chr.modules.physics;
                ph.position = pos;
                ph.last_update_position = pos;
                ph.chr_proxy_pos_update_requested = true;
            }
            let target_yaw = pose.yaw_mrad as f32 / 1000.0;
            puppet.yaw = step_yaw(puppet.yaw, target_yaw, 0.35);
            let q = yaw_to_quat(puppet.yaw);
            chr.modules.physics.orientation = q;
            chr.modules.physics.interpolated_orientation = q;

            let form = &forms[puppet.form_idx as usize];
            if pose.anim_seq != puppet.last_anim_seq && pose.anim_id > 0 {
                crate::possess::play_puppet_anim(chr, pose.anim_id);
                puppet.last_anim_seq = pose.anim_seq;
                puppet.anim_until = now + ANIM_HOLD;
                puppet.last_moving = 255;
            } else if now >= puppet.anim_until && pose.moving != puppet.last_moving {
                let loco = match pose.moving {
                    2 => form.anim_run,
                    1 => form.anim_walk,
                    _ => form.anim_idle,
                };
                chr.modules.event.idle_anim_id = form.anim_idle;
                chr.modules.event.request_animation_id = loco;
                puppet.last_moving = pose.moving;
            }
        }
        if !dead_puppets.is_empty() {
            for peer_id in dead_puppets {
                self.peers.remove(&peer_id);
            }
            sync_active_handles(&self.peers);
        }
        if self.sweep.due(world,now,self.pending.is_some()) {
            sweep_orphan_puppets(&self.peers, self.pending.as_ref(), world);
        }
    }
}
