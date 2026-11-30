//! 魇化精英与夺取魇火（改编自 xp271/darkforge `nightmare.rs`，已获作者授权）：
//! - 普通房与精英房中的非 Boss 敌人有概率发生「魇化」，获得更高生命与 4 组强化（攻击/迅捷/坚韧/再生）并携带 1~2 团「魇火」；
//! - 击杀魇化精英即可夺取其魇火为己所用：最多同时持有 3 团（先进先出），重复夺取同种魇火可升至 II 阶；
//! - 魇火跨关保留、营地休息不清空，仅在角色阵亡或本局结束时消散。

/// 最多同时持有的魇火数量
pub const MAX_FLAMES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// 攻击强化（狂暴光效）
    Attack,
    /// 迅捷强化（迅猛光效 + 动作加速）
    Swift,
    /// 坚韧强化（铁壁光效 + 减伤稳固）
    Tough,
    /// 再生强化（再生光效 + 持续回血）
    Regen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Flame {
    /// 狂攻：全攻击力 +10% / +15%
    Fury,
    /// 战技：战技伤害 +24% / +36%
    Arts,
    /// 破锋：蓄力重击与跳跃攻击伤害 +24% / +36%
    Breaker,
    /// 疾风：全部动作速度 +12% / +20%
    Gale,
    /// 星辉：魔法与祷告伤害 +20% / +30%，专注消耗 -10% / -15%
    Starlight,
    /// 铁壁：物理承伤 -7.5%/-12.5%、元素承伤 -10%/-15%
    Bastion,
    /// 生机：最大生命 +15%/+25%、最大专注 +18%/+24%
    Vitality,
    /// 饮血：击倒敌人回复 8%/12% 生命与 12%/18% 专注、耐力恢复 +8/+12
    BloodDrink,
}

impl Flame {
    pub const ALL: [Self; 8] = [
        Self::Fury,
        Self::Arts,
        Self::Breaker,
        Self::Gale,
        Self::Starlight,
        Self::Bastion,
        Self::Vitality,
        Self::BloodDrink,
    ];

    pub fn group(self) -> Group {
        match self {
            Self::Fury | Self::Arts | Self::Breaker => Group::Attack,
            Self::Gale | Self::Starlight => Group::Swift,
            Self::Bastion | Self::Vitality => Group::Tough,
            Self::BloodDrink => Group::Regen,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Fury => "狂攻",
            Self::Arts => "战技",
            Self::Breaker => "破锋",
            Self::Gale => "疾风",
            Self::Starlight => "星辉",
            Self::Bastion => "铁壁",
            Self::Vitality => "生机",
            Self::BloodDrink => "饮血",
        }
    }

    pub fn name_en(self) -> &'static str {
        match self {
            Self::Fury => "Fury",
            Self::Arts => "Skill",
            Self::Breaker => "Breaker",
            Self::Gale => "Gale",
            Self::Starlight => "Starlight",
            Self::Bastion => "Bastion",
            Self::Vitality => "Vitality",
            Self::BloodDrink => "Blood Drink",
        }
    }

    /// 简短效果说明（用于夺取横幅与 HUD 列表）；rank 为 1 或 2
    pub fn summary(self, rank: u8) -> &'static str {
        let hi = rank >= 2;
        match self {
            Self::Fury => if hi { "全伤害 +15%" } else { "全伤害 +10%" },
            Self::Arts => if hi { "战技伤害 +36%" } else { "战技伤害 +24%" },
            Self::Breaker => if hi { "重击/跳劈 +36%" } else { "重击/跳劈 +24%" },
            Self::Gale => if hi { "全部动作 +20%" } else { "全部动作 +12%" },
            Self::Starlight => if hi { "法术/祷告 +30%" } else { "法术/祷告 +20%" },
            Self::Bastion => if hi { "物理/元素减伤强化" } else { "物理/元素减伤" },
            Self::Vitality => if hi { "生命 +25% 专注 +24%" } else { "生命 +15% 专注 +18%" },
            Self::BloodDrink => if hi { "杀敌回 12%血/18%蓝" } else { "杀敌回 8%血/12%蓝" },
        }
    }

    /// 接入 `affix_stack` 的被动词条效果编号（复用 regulation.bin 已验证的传说词条行，自动叠加不冲突）
    pub fn passive_effects(self, rank: u8) -> &'static [i32] {
        let hi = rank >= 2;
        match self {
            Self::Fury => if hi { &[9850043, 9850043, 9850043] } else { &[9850043, 9850043] },
            Self::Arts => if hi { &[9850073, 9850073, 9850073] } else { &[9850073, 9850073] },
            Self::Breaker => if hi {
                &[9850123, 9850123, 9850123, 9850133, 9850133, 9850133]
            } else {
                &[9850123, 9850123, 9850133, 9850133]
            },
            Self::Gale => &[],
            Self::Starlight => if hi {
                &[9850163, 9850163, 9850163, 9850173, 9850173, 9850173, 9850053, 9850053, 9850053]
            } else {
                &[9850163, 9850163, 9850173, 9850173, 9850053, 9850053]
            },
            Self::Bastion => if hi {
                &[9850063, 9850063, 9850063, 9850063, 9850063, 9850113, 9850113, 9850113]
            } else {
                &[9850063, 9850063, 9850063, 9850113, 9850113]
            },
            Self::Vitality => if hi {
                &[9850003, 9850003, 9850003, 9850003, 9850003, 9850013, 9850013, 9850013, 9850013]
            } else {
                &[9850003, 9850003, 9850003, 9850013, 9850013, 9850013]
            },
            Self::BloodDrink => if hi { &[9850033, 9850033, 9850033] } else { &[9850033, 9850033] },
        }
    }

    pub fn gale_speed_mult(rank: u8) -> f32 {
        if rank >= 2 { 1.20 } else { 1.12 }
    }

    /// 饮血：杀敌回复 (最大生命%, 最大专注%)
    pub fn blood_drink_percents(rank: u8) -> (u32, u32) {
        if rank >= 2 { (12, 18) } else { (8, 12) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldFlame {
    pub flame: Flame,
    pub rank: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Holder {
    pub flames: Vec<HeldFlame>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeizeOutcome {
    Added(HeldFlame),
    Upgraded(HeldFlame),
    Refreshed(HeldFlame),
}

impl Holder {
    /// 夺取一团魇火：已有则升至 II 阶并刷新到最新；未满 3 团直接追加；已满 3 团先进先出顶掉最早那团
    pub fn seize(&mut self, flame: Flame) -> SeizeOutcome {
        if let Some(pos) = self.flames.iter().position(|f| f.flame == flame) {
            let mut entry = self.flames.remove(pos);
            let upgraded = entry.rank < 2;
            entry.rank = (entry.rank + 1).min(2);
            self.flames.push(entry);
            return if upgraded {
                SeizeOutcome::Upgraded(entry)
            } else {
                SeizeOutcome::Refreshed(entry)
            };
        }
        if self.flames.len() >= MAX_FLAMES {
            self.flames.remove(0);
        }
        let entry = HeldFlame { flame, rank: 1 };
        self.flames.push(entry);
        SeizeOutcome::Added(entry)
    }

    pub fn clear(&mut self) {
        self.flames.clear();
    }

    pub fn passive_effects(&self) -> Vec<i32> {
        let mut out = Vec::new();
        for h in &self.flames {
            out.extend_from_slice(h.flame.passive_effects(h.rank));
        }
        out
    }

    pub fn haste_mult(&self) -> f32 {
        self.flames
            .iter()
            .find(|h| h.flame == Flame::Gale)
            .map_or(1.0, |h| Flame::gale_speed_mult(h.rank))
    }

    pub fn blood_drink_rank(&self) -> Option<u8> {
        self.flames.iter().find(|h| h.flame == Flame::BloodDrink).map(|h| h.rank)
    }
}

/// 按本局种子、幕数、节点与敌人名单确定性掷出本场战斗中哪些非 Boss 敌人发生「魇化」及其携带的 1~2 团魇火
pub fn roll_elites(
    reward_seed: u64,
    act: u8,
    node: usize,
    elite_room: bool,
    is_boss: &[bool],
) -> Vec<(usize, Vec<Flame>)> {
    let chance: u64 = match act {
        0 | 1 => 22,
        2 => 30,
        _ => 38,
    };
    let double_chance: u64 = 30;
    let mut picked = Vec::new();
    let mut candidates = Vec::new();

    for (idx, &boss) in is_boss.iter().enumerate() {
        if boss {
            continue;
        }
        candidates.push(idx);
        let s = crate::mix(reward_seed ^ ((act as u64) << 40) ^ ((node as u64) << 16) ^ (idx as u64) ^ 0xA16B_7A1E);
        if s % 100 < chance {
            picked.push((idx, draw_flames(s, double_chance)));
        }
    }

    // 精英房若存在非 Boss 敌人，保底至少 1 只魇化精英
    if elite_room && picked.is_empty() && !candidates.is_empty() {
        let s = crate::mix(reward_seed ^ ((act as u64) << 32) ^ (node as u64) ^ 0xE117_E001);
        let idx = candidates[(s as usize) % candidates.len()];
        picked.push((idx, draw_flames(s, double_chance)));
    }
    picked
}

fn draw_flames(mut seed: u64, double_chance: u64) -> Vec<Flame> {
    seed = crate::mix(seed ^ 0xF1A3_0001);
    let count = if seed % 100 < double_chance { 2 } else { 1 };
    let mut pool = Flame::ALL.to_vec();
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        seed = crate::mix(seed);
        let i = (seed as usize) % pool.len();
        out.push(pool.swap_remove(i));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holder_upgrades_duplicates_and_evicts_oldest_past_max() {
        let mut h = Holder::default();
        assert_eq!(h.seize(Flame::Fury), SeizeOutcome::Added(HeldFlame { flame: Flame::Fury, rank: 1 }));
        assert_eq!(h.seize(Flame::Gale), SeizeOutcome::Added(HeldFlame { flame: Flame::Gale, rank: 1 }));
        assert_eq!(h.seize(Flame::Bastion), SeizeOutcome::Added(HeldFlame { flame: Flame::Bastion, rank: 1 }));
        assert_eq!(h.flames.len(), MAX_FLAMES);
        // 再次夺取 Fury：升 II 阶且刷新到队列末尾，不顶掉其他魇火
        assert_eq!(h.seize(Flame::Fury), SeizeOutcome::Upgraded(HeldFlame { flame: Flame::Fury, rank: 2 }));
        assert_eq!(h.flames.iter().map(|f| f.flame).collect::<Vec<_>>(), vec![Flame::Gale, Flame::Bastion, Flame::Fury]);
        // 第 4 种魇火顶掉最早的 Gale
        assert_eq!(h.seize(Flame::BloodDrink), SeizeOutcome::Added(HeldFlame { flame: Flame::BloodDrink, rank: 1 }));
        assert_eq!(h.flames.iter().map(|f| f.flame).collect::<Vec<_>>(), vec![Flame::Bastion, Flame::Fury, Flame::BloodDrink]);
        assert_eq!(h.haste_mult(), 1.0);
        assert_eq!(h.blood_drink_rank(), Some(1));
        h.clear();
        assert!(h.flames.is_empty());
    }

    #[test]
    fn elite_room_guarantees_at_least_one_non_boss_nightmare_and_never_marks_bosses() {
        for seed in 1..=60u64 {
            let rolled = roll_elites(seed, 1, 5, true, &[true, false, false]);
            assert!(!rolled.is_empty());
            assert!(rolled.iter().all(|(i, fl)| *i != 0 && !fl.is_empty() && fl.len() <= 2));
            for (_, fl) in &rolled {
                if fl.len() == 2 {
                    assert_ne!(fl[0], fl[1]);
                }
            }
        }
        assert!(roll_elites(42, 3, 9, true, &[true, true]).is_empty());
    }
}
