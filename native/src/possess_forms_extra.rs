//! 第二批愚者附身形态（8 只经典 Boss / 精英，均取自实测 `.anibnd.dcx` TAE 动作帧表）：
//! 8.  癫火之王·米德拉（c5051 · DLC）
//! 9.  初始之王·葛孚雷（c4720）
//! 10. 战士·荷莱·露（c4721）
//! 11. 接肢·葛瑞克（c4750）
//! 12. 碎星·拉塔恩（c4730）
//! 13. 神皮贵族（c3570）
//! 14. 尊腐骑士（c3800）
//! 15. 满月女王·蕾娜菈（c2031）

use super::{MoveSpec, SkillSlot};

#[allow(clippy::too_many_arguments)]
const fn mv(
    id: i32,
    name: &'static str,
    hit_start: f32,
    hit_end: f32,
    cancel_at: f32,
    move_cancel_at: f32,
    end_at: f32,
    startup_speed: f32,
    active_speed: f32,
    recovery_speed: f32,
    super_armor: bool,
    track_until: f32,
    magnet: bool,
    combo_tag: u8,
) -> MoveSpec {
    MoveSpec {
        id,
        name,
        hit_start,
        hit_end,
        cancel_at,
        move_cancel_at,
        end_at,
        startup_speed,
        active_speed,
        recovery_speed,
        super_armor,
        track_until,
        magnet,
        combo_tag,
    }
}

// ── 8. “癫火之王”米德拉（c5051 · DLC） ───────────────────────────────────────
pub const MIDRA_LIGHT: &[MoveSpec] = &[
    mv(3026, "癫火快刺 I", 0.73, 0.82, 0.90, 1.02, 1.48, 1.38, 1.06, 1.48, false, 0.52, true, 1),
    mv(3017, "癫剑斜斩 II", 0.80, 0.92, 1.00, 1.12, 1.62, 1.38, 1.05, 1.48, false, 0.58, true, 2),
    mv(3007, "癫火交错二连 III", 0.97, 1.64, 1.74, 1.88, 2.45, 1.34, 1.05, 1.46, true, 0.72, true, 3),
];
pub const MIDRA_RIGHT: &[MoveSpec] = &[
    mv(3003, "旋身横扫 I", 0.93, 1.04, 1.12, 1.25, 1.76, 1.38, 1.05, 1.48, false, 0.66, true, 6),
    mv(3001, "烈焰双连斩 II", 1.00, 1.84, 1.94, 2.08, 2.68, 1.34, 1.05, 1.46, true, 0.78, true, 7),
];
pub const MIDRA_HEAVY: &[MoveSpec] = &[
    mv(3011, "癫剑裂地重劈 I", 1.33, 1.45, 1.56, 1.70, 2.28, 1.32, 1.04, 1.46, true, 0.92, true, 11),
    mv(3023, "癫火三连重斩 II", 1.73, 2.68, 2.80, 2.98, 3.65, 1.36, 1.06, 1.45, true, 1.25, true, 12),
];
pub const MIDRA_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "难耐癫火",
        stamina_cost: 22,
        fp_cost: 16,
        moves: &[mv(3004, "难耐癫火", 0.60, 0.92, 1.02, 1.16, 1.75, 1.32, 1.05, 1.46, true, 0.55, false, 21)],
    },
    SkillSlot {
        short_name: "癫火喷涌",
        stamina_cost: 26,
        fp_cost: 20,
        moves: &[mv(3008, "癫火喷涌", 0.53, 1.15, 1.25, 1.40, 2.00, 1.32, 1.05, 1.46, true, 0.65, true, 31)],
    },
    SkillSlot {
        short_name: "癫火射线",
        stamina_cost: 30,
        fp_cost: 26,
        moves: &[mv(3016, "癫火射线扫射", 1.07, 2.85, 2.98, 3.16, 3.90, 1.35, 1.05, 1.45, true, 1.80, false, 41)],
    },
    SkillSlot {
        short_name: "癫火乱舞",
        stamina_cost: 38,
        fp_cost: 34,
        moves: &[mv(3010, "癫火之王乱舞", 1.97, 5.25, 5.40, 5.62, 6.50, 1.40, 1.08, 1.45, true, 2.60, true, 51)],
    },
];

// ── 9. “初始之王”葛孚雷（c4720） ────────────────────────────────────────────
pub const GODFREY_LIGHT: &[MoveSpec] = &[
    mv(3017, "王斧疾劈 I", 0.77, 0.92, 1.00, 1.14, 1.68, 1.36, 1.05, 1.48, false, 0.56, true, 1),
    mv(3005, "横扫战斧 II", 0.87, 0.99, 1.08, 1.22, 1.78, 1.36, 1.05, 1.48, false, 0.62, true, 2),
    mv(3018, "双连重斧斩 III", 0.90, 1.84, 1.95, 2.10, 2.75, 1.34, 1.05, 1.46, true, 0.75, true, 3),
];
pub const GODFREY_RIGHT: &[MoveSpec] = &[
    mv(3012, "斧柄突刺 I", 0.80, 0.92, 1.00, 1.14, 1.65, 1.38, 1.05, 1.48, false, 0.58, true, 6),
    mv(3000, "旋斧二连击 II", 1.03, 2.34, 2.46, 2.62, 3.25, 1.34, 1.06, 1.46, true, 0.82, true, 7),
];
pub const GODFREY_HEAVY: &[MoveSpec] = &[
    mv(3031, "震地重劈 I", 1.10, 1.28, 1.38, 1.54, 2.15, 1.32, 1.04, 1.46, true, 0.82, true, 11),
    mv(3001, "王斧崩地二连 II", 1.23, 2.35, 2.48, 2.65, 3.30, 1.32, 1.06, 1.45, true, 0.95, true, 12),
];
pub const GODFREY_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "王者践踏",
        stamina_cost: 24,
        fp_cost: 16,
        moves: &[mv(3034, "葛孚雷震地践踏", 0.97, 1.12, 1.22, 1.36, 1.95, 1.35, 1.05, 1.48, true, 0.65, false, 21)],
    },
    SkillSlot {
        short_name: "狂斧旋风",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3010, "狂斧旋风连斩", 0.97, 1.85, 1.98, 2.14, 2.75, 1.34, 1.06, 1.46, true, 0.85, true, 31)],
    },
    SkillSlot {
        short_name: "飞跃劈山",
        stamina_cost: 32,
        fp_cost: 24,
        moves: &[mv(3016, "飞跃劈山斩", 1.37, 1.80, 1.92, 2.08, 2.85, 1.36, 1.05, 1.46, true, 1.10, true, 41)],
    },
    SkillSlot {
        short_name: "撼地裂空",
        stamina_cost: 40,
        fp_cost: 34,
        moves: &[mv(3019, "撼地裂空斩", 3.75, 4.10, 4.25, 4.45, 5.20, 1.48, 1.06, 1.46, true, 2.60, false, 51)],
    },
];

// ── 10. “战士”荷莱·露（c4721） ─────────────────────────────────────────────
pub const HOARAH_LIGHT: &[MoveSpec] = &[
    mv(3000, "猛爪快挥 I", 0.73, 0.91, 0.99, 1.12, 1.62, 1.38, 1.06, 1.48, false, 0.52, true, 1),
    mv(3008, "狂狮横撕 II", 0.93, 1.08, 1.16, 1.30, 1.85, 1.38, 1.06, 1.48, false, 0.66, true, 2),
    mv(3002, "双爪裂空二连 III", 1.13, 1.61, 1.72, 1.86, 2.48, 1.36, 1.06, 1.46, true, 0.82, true, 3),
];
pub const HOARAH_RIGHT: &[MoveSpec] = &[
    mv(3018, "震地踏步 I", 0.70, 0.85, 0.94, 1.08, 1.62, 1.38, 1.05, 1.48, true, 0.52, false, 6),
    mv(3024, "霸王双掌连击 II", 1.17, 1.72, 1.82, 1.96, 2.58, 1.36, 1.06, 1.46, true, 0.85, true, 7),
];
pub const HOARAH_HEAVY: &[MoveSpec] = &[
    mv(3034, "裂地重拳 I", 0.97, 1.10, 1.20, 1.34, 1.95, 1.34, 1.05, 1.48, true, 0.72, true, 11),
    mv(3032, "狂岚三连砸地 II", 1.03, 3.45, 3.58, 3.76, 4.45, 1.36, 1.08, 1.46, true, 1.40, true, 12),
];
pub const HOARAH_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "震地咆哮",
        stamina_cost: 24,
        fp_cost: 16,
        moves: &[mv(3030, "荷莱·露震地咆哮", 1.15, 1.45, 1.56, 1.72, 2.38, 1.36, 1.05, 1.48, true, 0.85, false, 21)],
    },
    SkillSlot {
        short_name: "霸王飞扑",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3035, "霸王飞扑砸地", 1.57, 2.68, 2.80, 2.98, 3.68, 1.38, 1.06, 1.46, true, 1.20, true, 31)],
    },
    SkillSlot {
        short_name: "狂战七连爪",
        stamina_cost: 34,
        fp_cost: 28,
        moves: &[mv(3010, "狂战士七连乱爪", 2.20, 3.75, 3.90, 4.10, 4.95, 1.42, 1.08, 1.45, true, 1.90, true, 41)],
    },
    SkillSlot {
        short_name: "撼地三连震",
        stamina_cost: 40,
        fp_cost: 34,
        moves: &[mv(3038, "撼地碎星三连震", 1.63, 5.42, 5.58, 5.80, 6.60, 1.38, 1.08, 1.46, true, 2.40, false, 51)],
    },
];

// ── 11. “接肢”葛瑞克（c4750） ───────────────────────────────────────────────
pub const GODRICK_LIGHT: &[MoveSpec] = &[
    mv(3023, "黄金斧快斩 I", 0.27, 0.72, 0.82, 0.96, 1.50, 1.30, 1.05, 1.48, false, 0.25, true, 1),
    mv(3024, "顺势斜劈 II", 0.60, 0.88, 0.98, 1.12, 1.68, 1.35, 1.05, 1.48, false, 0.45, true, 2),
    mv(3005, "接肢重横斩 III", 0.97, 1.28, 1.38, 1.52, 2.15, 1.34, 1.04, 1.46, true, 0.70, true, 3),
];
pub const GODRICK_RIGHT: &[MoveSpec] = &[
    mv(3010, "旋风突进斧 I", 0.97, 1.42, 1.52, 1.66, 2.28, 1.36, 1.05, 1.48, false, 0.72, true, 6),
    mv(3011, "接肢双连劈 II", 0.97, 2.54, 2.66, 2.82, 3.45, 1.34, 1.06, 1.46, true, 0.85, true, 7),
];
pub const GODRICK_HEAVY: &[MoveSpec] = &[
    mv(3037, "震地重砸 I", 1.17, 1.35, 1.46, 1.62, 2.22, 1.34, 1.04, 1.46, true, 0.86, true, 11),
    mv(3018, "黄金双震劈 II", 1.50, 1.75, 1.86, 2.02, 2.70, 1.36, 1.05, 1.46, true, 1.10, true, 12),
];
pub const GODRICK_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "接肢震地波",
        stamina_cost: 24,
        fp_cost: 16,
        moves: &[mv(3035, "接肢震地波", 1.33, 1.52, 1.64, 1.80, 2.48, 1.36, 1.05, 1.46, true, 0.95, false, 21)],
    },
    SkillSlot {
        short_name: "黄金风暴跃",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3025, "黄金风暴跃斩", 1.73, 2.00, 2.12, 2.28, 2.98, 1.38, 1.06, 1.46, true, 1.30, true, 31)],
    },
    SkillSlot {
        short_name: "狂风五连斧",
        stamina_cost: 32,
        fp_cost: 26,
        moves: &[mv(3039, "狂风五连旋斧", 0.63, 2.70, 2.84, 3.02, 3.85, 1.34, 1.06, 1.46, true, 1.35, true, 41)],
    },
    SkillSlot {
        short_name: "命令你跪下",
        stamina_cost: 38,
        fp_cost: 32,
        moves: &[mv(3013, "我命令你跪下！", 1.47, 3.62, 3.76, 3.96, 4.85, 1.38, 1.06, 1.46, true, 1.65, false, 51)],
    },
];

// ── 12. “碎星”拉塔恩（c4730） ───────────────────────────────────────────────
pub const STARSCOURGE_LIGHT: &[MoveSpec] = &[
    mv(3020, "碎星快挥 I", 0.77, 0.89, 0.98, 1.12, 1.68, 1.36, 1.05, 1.48, false, 0.56, true, 1),
    mv(3016, "双大剑斜扫 II", 0.93, 1.14, 1.24, 1.38, 1.98, 1.36, 1.05, 1.48, false, 0.68, true, 2),
    mv(3009, "碎星双连斩 III", 1.07, 1.91, 2.02, 2.18, 2.85, 1.34, 1.06, 1.46, true, 0.82, true, 3),
];
pub const STARSCOURGE_RIGHT: &[MoveSpec] = &[
    mv(3002, "逆手横斩 I", 1.03, 1.28, 1.38, 1.52, 2.10, 1.38, 1.05, 1.48, false, 0.74, true, 6),
    mv(3022, "交叉突刺连斩 II", 1.23, 1.94, 2.05, 2.20, 2.88, 1.36, 1.05, 1.46, true, 0.88, true, 7),
];
pub const STARSCOURGE_HEAVY: &[MoveSpec] = &[
    mv(3005, "碎星双剑合劈 I", 1.33, 1.55, 1.66, 1.82, 2.48, 1.34, 1.04, 1.46, true, 0.96, true, 11),
    mv(3012, "碎星三连震地 II", 1.83, 2.58, 2.70, 2.88, 3.60, 1.38, 1.06, 1.45, true, 1.35, true, 12),
];
pub const STARSCOURGE_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "唤星重力波",
        stamina_cost: 24,
        fp_cost: 18,
        moves: &[mv(3027, "唤星重力波", 0.53, 1.38, 1.48, 1.62, 2.20, 1.32, 1.05, 1.48, true, 0.50, false, 21)],
    },
    SkillSlot {
        short_name: "重力坍缩震",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3025, "重力坍缩震击", 1.37, 1.52, 1.64, 1.80, 2.42, 1.38, 1.05, 1.46, true, 0.98, false, 31)],
    },
    SkillSlot {
        short_name: "崩星坠落斩",
        stamina_cost: 34,
        fp_cost: 28,
        moves: &[mv(3029, "崩星坠落斩", 2.00, 3.70, 3.84, 4.04, 4.88, 1.42, 1.06, 1.46, true, 1.65, true, 41)],
    },
    SkillSlot {
        short_name: "碎星重力风暴",
        stamina_cost: 40,
        fp_cost: 36,
        moves: &[mv(3031, "碎星重力风暴", 2.43, 4.70, 4.85, 5.08, 5.95, 1.45, 1.08, 1.45, true, 2.10, true, 51)],
    },
];

// ── 13. 神皮贵族（c3570） ───────────────────────────────────────────────────
pub const GODSKIN_NOBLE_LIGHT: &[MoveSpec] = &[
    mv(3003, "重刺剑快刺 I", 0.40, 0.52, 0.60, 0.72, 1.18, 1.32, 1.06, 1.48, false, 0.30, true, 1),
    mv(3006, "迅影挑刺 II", 0.63, 0.72, 0.80, 0.92, 1.40, 1.36, 1.06, 1.48, false, 0.48, true, 2),
    mv(3011, "刺剑三连突刺 III", 0.40, 1.48, 1.58, 1.72, 2.22, 1.32, 1.06, 1.48, true, 0.65, true, 3),
];
pub const GODSKIN_NOBLE_RIGHT: &[MoveSpec] = &[
    mv(3007, "贵族长突刺 I", 0.83, 1.18, 1.26, 1.40, 1.92, 1.38, 1.05, 1.48, false, 0.62, true, 6),
    mv(3036, "尾扫刺击二连 II", 0.53, 1.71, 1.80, 1.94, 2.52, 1.34, 1.05, 1.46, true, 0.70, true, 7),
];
pub const GODSKIN_NOBLE_HEAVY: &[MoveSpec] = &[
    mv(3009, "贯心重突刺 I", 1.67, 1.79, 1.90, 2.04, 2.65, 1.40, 1.05, 1.46, true, 1.20, true, 11),
    mv(3012, "蓄力穿刺二连 II", 0.93, 2.32, 2.44, 2.60, 3.25, 1.36, 1.06, 1.46, true, 0.95, true, 12),
];
pub const GODSKIN_NOBLE_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "贵族气场",
        stamina_cost: 20,
        fp_cost: 14,
        moves: &[mv(3028, "贵族气场震退", 0.40, 0.65, 0.75, 0.88, 1.38, 1.30, 1.05, 1.48, true, 0.35, false, 21)],
    },
    SkillSlot {
        short_name: "黑焰火球",
        stamina_cost: 22,
        fp_cost: 16,
        moves: &[mv(3026, "黑焰火球", 1.02, 1.26, 1.36, 1.50, 2.15, 1.36, 1.05, 1.48, true, 0.85, false, 31)],
    },
    SkillSlot {
        short_name: "七连穿刺",
        stamina_cost: 30,
        fp_cost: 24,
        moves: &[mv(3015, "狂风七连穿刺", 0.90, 2.35, 2.48, 2.65, 3.35, 1.36, 1.08, 1.46, true, 1.30, true, 41)],
    },
    SkillSlot {
        short_name: "神皮滚压",
        stamina_cost: 36,
        fp_cost: 30,
        moves: &[mv(3020, "神皮车轮滚压", 2.90, 4.65, 4.78, 4.95, 5.45, 1.45, 1.08, 1.45, true, 2.40, true, 51)],
    },
];

// ── 14. 尊腐骑士（c3800） ───────────────────────────────────────────────────
pub const CLEANROT_LIGHT: &[MoveSpec] = &[
    mv(3001, "尊腐快剑 I", 0.50, 0.62, 0.70, 0.82, 1.30, 1.35, 1.06, 1.48, false, 0.38, true, 1),
    mv(3000, "矛剑斜斩 II", 0.60, 0.78, 0.86, 0.98, 1.48, 1.35, 1.06, 1.48, false, 0.45, true, 2),
    mv(3002, "尊腐三连疾斩 III", 0.40, 1.41, 1.50, 1.64, 2.20, 1.32, 1.06, 1.48, true, 0.65, true, 3),
];
pub const CLEANROT_RIGHT: &[MoveSpec] = &[
    mv(3026, "迅步反斩 I", 0.57, 0.84, 0.92, 1.05, 1.52, 1.35, 1.05, 1.48, false, 0.45, true, 6),
    mv(3004, "长矛贯刺 II", 0.93, 1.08, 1.18, 1.32, 1.88, 1.38, 1.05, 1.48, true, 0.68, true, 7),
];
pub const CLEANROT_HEAVY: &[MoveSpec] = &[
    mv(3014, "尊腐重劈 I", 1.00, 1.18, 1.28, 1.42, 2.02, 1.34, 1.05, 1.46, true, 0.72, true, 11),
    mv(3015, "腥红旋风三连 II", 1.17, 2.22, 2.34, 2.50, 3.15, 1.36, 1.06, 1.46, true, 1.05, true, 12),
];
pub const CLEANROT_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "光环斩击",
        stamina_cost: 20,
        fp_cost: 14,
        moves: &[mv(3025, "光环斩击", 0.92, 1.14, 1.24, 1.38, 1.88, 1.36, 1.05, 1.48, true, 0.75, false, 21)],
    },
    SkillSlot {
        short_name: "圣光飞轮",
        stamina_cost: 22,
        fp_cost: 16,
        moves: &[mv(3027, "圣光飞轮", 1.02, 1.24, 1.34, 1.48, 1.95, 1.36, 1.05, 1.48, true, 0.82, false, 31)],
    },
    SkillSlot {
        short_name: "腐败突刺",
        stamina_cost: 26,
        fp_cost: 20,
        moves: &[mv(3017, "腥红腐败突刺", 0.87, 1.25, 1.35, 1.48, 1.86, 1.36, 1.05, 1.48, true, 0.72, true, 41)],
    },
    SkillSlot {
        short_name: "腐败贯杀",
        stamina_cost: 32,
        fp_cost: 26,
        moves: &[mv(3016, "腐败开花贯杀", 1.43, 1.66, 1.78, 1.94, 2.58, 1.38, 1.05, 1.46, true, 1.05, true, 51)],
    },
];

// ── 15. “满月女王”蕾娜菈（c2031） ───────────────────────────────────────────
pub const RENNALA_LIGHT: &[MoveSpec] = &[
    mv(3008, "辉石迅魔砾 I", 0.60, 0.88, 0.98, 1.12, 1.72, 1.34, 1.05, 1.48, false, 0.55, false, 1),
    mv(3015, "卡利亚辉石连弹 II", 0.60, 1.08, 1.18, 1.32, 1.95, 1.34, 1.05, 1.48, false, 0.72, false, 2),
    mv(3009, "辉石流星阵 III", 0.73, 1.55, 1.66, 1.82, 2.52, 1.34, 1.05, 1.46, true, 1.05, false, 3),
];
pub const RENNALA_RIGHT: &[MoveSpec] = &[
    mv(3033, "旋杖魔波 I", 0.94, 1.18, 1.28, 1.42, 2.02, 1.36, 1.05, 1.48, false, 0.78, false, 6),
    mv(3018, "女王旋杖三连 II", 0.77, 2.42, 2.54, 2.70, 3.38, 1.34, 1.06, 1.46, true, 1.10, true, 7),
];
pub const RENNALA_HEAVY: &[MoveSpec] = &[
    mv(3001, "辉石彗星三连 I", 1.17, 1.78, 1.90, 2.06, 2.78, 1.36, 1.05, 1.46, true, 1.25, false, 11),
    mv(3002, "满月辉剑齐射 II", 1.10, 1.88, 2.00, 2.16, 2.88, 1.36, 1.05, 1.46, true, 1.25, false, 12),
];
pub const RENNALA_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "爆碎魔力弹",
        stamina_cost: 20,
        fp_cost: 16,
        moves: &[mv(3000, "爆碎魔力弹", 1.42, 1.70, 1.82, 1.98, 2.68, 1.38, 1.05, 1.46, true, 1.20, false, 21)],
    },
    SkillSlot {
        short_name: "旋杖护舞",
        stamina_cost: 24,
        fp_cost: 20,
        moves: &[mv(3014, "旋转辉石杖舞", 1.03, 2.92, 3.06, 3.24, 4.00, 1.36, 1.06, 1.46, true, 1.30, true, 31)],
    },
    SkillSlot {
        short_name: "蕾娜菈满月",
        stamina_cost: 32,
        fp_cost: 30,
        moves: &[mv(3006, "蕾娜菈的满月", 3.08, 3.32, 3.46, 3.66, 4.50, 1.44, 1.05, 1.46, true, 2.40, false, 41)],
    },
    SkillSlot {
        short_name: "彗星亚兹勒",
        stamina_cost: 38,
        fp_cost: 38,
        moves: &[mv(3030, "彗星亚兹勒", 0.97, 4.65, 4.80, 5.02, 5.85, 1.36, 1.05, 1.45, true, 2.80, false, 51)],
    },
];

// ── 16. 拉达冈的红狼（c3181 · 精英） ─────────────────────────────────────────
pub const RED_WOLF_LIGHT: &[MoveSpec] = &[
    mv(3004, "疾扑撕咬 I", 0.77, 1.00, 1.08, 1.20, 1.68, 1.38, 1.06, 1.48, false, 0.56, true, 1),
    mv(3005, "迅影回咬 II", 0.73, 1.04, 1.12, 1.25, 1.78, 1.38, 1.06, 1.48, false, 0.56, true, 2),
    mv(3000, "红狼三连跃斩 III", 0.70, 2.74, 2.86, 3.02, 3.70, 1.36, 1.08, 1.46, true, 1.20, true, 3),
];
pub const RED_WOLF_RIGHT: &[MoveSpec] = &[
    mv(3009, "侧跃扑咬 I", 1.13, 1.38, 1.48, 1.62, 2.18, 1.38, 1.06, 1.48, false, 0.80, true, 6),
    mv(3008, "魔剑回旋斩 II", 1.20, 1.42, 1.52, 1.66, 2.25, 1.36, 1.06, 1.46, true, 0.86, true, 7),
];
pub const RED_WOLF_HEAVY: &[MoveSpec] = &[
    mv(3007, "飞跃辉石剑劈 I", 1.70, 1.88, 1.98, 2.14, 2.78, 1.42, 1.06, 1.46, true, 1.25, true, 11),
    mv(3003, "魔剑二连重斩 II", 1.30, 2.75, 2.88, 3.05, 3.72, 1.38, 1.06, 1.46, true, 1.25, true, 12),
];
pub const RED_WOLF_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "魔力辉剑",
        stamina_cost: 18,
        fp_cost: 14,
        moves: &[mv(3011, "魔力辉剑阵", 0.30, 0.60, 0.70, 0.84, 1.38, 1.30, 1.05, 1.48, true, 0.35, false, 21)],
    },
    SkillSlot {
        short_name: "辉石流星",
        stamina_cost: 24,
        fp_cost: 18,
        moves: &[mv(3015, "辉石流星雨", 1.35, 1.72, 1.84, 2.00, 2.68, 1.38, 1.05, 1.46, true, 1.15, false, 31)],
    },
    SkillSlot {
        short_name: "辉石彗星",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3017, "辉石彗星", 2.15, 2.42, 2.54, 2.70, 3.45, 1.44, 1.05, 1.46, true, 1.75, false, 41)],
    },
    SkillSlot {
        short_name: "飞剑重劈",
        stamina_cost: 34,
        fp_cost: 28,
        moves: &[mv(3022, "红狼飞剑重劈", 2.43, 2.70, 2.84, 3.02, 3.75, 1.44, 1.06, 1.46, true, 1.90, true, 51)],
    },
];

// ── 17. 剑狮（c4270 · 精英） ────────────────────────────────────────────────
pub const LION_GUARD_LIGHT: &[MoveSpec] = &[
    mv(3002, "腕刃快挥 I", 0.30, 0.42, 0.50, 0.62, 1.08, 1.32, 1.06, 1.48, false, 0.25, true, 1),
    mv(3015, "迅步横爪 II", 0.40, 0.52, 0.60, 0.72, 1.20, 1.34, 1.06, 1.48, false, 0.34, true, 2),
    mv(3004, "猛狮二连斩 III", 0.73, 1.38, 1.48, 1.62, 2.20, 1.34, 1.06, 1.46, true, 0.65, true, 3),
];
pub const LION_GUARD_RIGHT: &[MoveSpec] = &[
    mv(3019, "跃步斜劈 I", 0.53, 0.72, 0.80, 0.94, 1.45, 1.36, 1.06, 1.48, false, 0.44, true, 6),
    mv(3005, "狂狮回旋斩 II", 0.83, 1.08, 1.18, 1.32, 1.88, 1.36, 1.05, 1.48, true, 0.64, true, 7),
];
pub const LION_GUARD_HEAVY: &[MoveSpec] = &[
    mv(3006, "腕刃重砸 I", 1.33, 1.49, 1.60, 1.75, 2.35, 1.36, 1.05, 1.46, true, 0.96, true, 11),
    mv(3017, "裂空跃劈 II", 1.63, 1.82, 1.94, 2.10, 2.75, 1.40, 1.06, 1.46, true, 1.20, true, 12),
];
pub const LION_GUARD_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "疾风旋斩",
        stamina_cost: 22,
        fp_cost: 14,
        moves: &[mv(3008, "疾风旋斩", 0.63, 1.28, 1.38, 1.52, 2.12, 1.36, 1.06, 1.48, true, 0.58, true, 21)],
    },
    SkillSlot {
        short_name: "猛狮突袭",
        stamina_cost: 24,
        fp_cost: 16,
        moves: &[mv(3018, "猛狮突袭", 0.87, 1.15, 1.25, 1.40, 2.00, 1.36, 1.06, 1.48, true, 0.68, true, 31)],
    },
    SkillSlot {
        short_name: "腾空重扑",
        stamina_cost: 28,
        fp_cost: 20,
        moves: &[mv(3014, "腾空重扑", 1.57, 1.72, 1.84, 2.00, 2.65, 1.40, 1.06, 1.46, true, 1.15, true, 41)],
    },
    SkillSlot {
        short_name: "寒霜吐息",
        stamina_cost: 32,
        fp_cost: 26,
        moves: &[mv(3025, "寒霜咆哮吐息", 1.95, 2.35, 2.48, 2.65, 3.45, 1.42, 1.05, 1.46, true, 1.60, false, 51)],
    },
];

// ── 18. 战士壶（c4490 · 精英） ──────────────────────────────────────────────
pub const WARRIOR_JAR_LIGHT: &[MoveSpec] = &[
    mv(3005, "铁拳快挥 I", 0.87, 0.99, 1.08, 1.22, 1.78, 1.40, 1.06, 1.48, false, 0.62, true, 1),
    mv(3000, "壶臂横扫 II", 1.23, 1.35, 1.45, 1.60, 2.20, 1.40, 1.05, 1.48, false, 0.88, true, 2),
    mv(3006, "双拳连拍 III", 1.23, 1.40, 1.50, 1.65, 2.28, 1.40, 1.05, 1.46, true, 0.90, true, 3),
];
pub const WARRIOR_JAR_RIGHT: &[MoveSpec] = &[
    mv(3001, "重拳上勾 I", 1.63, 1.76, 1.86, 2.02, 2.68, 1.42, 1.05, 1.46, true, 1.15, true, 6),
    mv(3002, "震地拍击 II", 1.63, 1.78, 1.88, 2.04, 2.70, 1.42, 1.05, 1.46, true, 1.15, true, 7),
];
pub const WARRIOR_JAR_HEAVY: &[MoveSpec] = &[
    mv(3004, "泰山压顶 I", 2.00, 3.68, 3.82, 4.00, 4.80, 1.44, 1.08, 1.46, true, 1.60, true, 11),
    mv(3016, "亚历山大升龙拳 II", 3.45, 3.68, 3.82, 4.02, 4.88, 1.50, 1.06, 1.46, true, 2.50, true, 12),
];
pub const WARRIOR_JAR_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "双拳震击",
        stamina_cost: 22,
        fp_cost: 14,
        moves: &[mv(3006, "双拳震地连拍", 1.23, 1.40, 1.50, 1.65, 2.28, 1.40, 1.05, 1.46, true, 0.90, true, 21)],
    },
    SkillSlot {
        short_name: "泰山压顶",
        stamina_cost: 28,
        fp_cost: 20,
        moves: &[mv(3004, "巨壶泰山压顶", 2.00, 3.68, 3.82, 4.00, 4.80, 1.44, 1.08, 1.46, true, 1.60, true, 31)],
    },
    SkillSlot {
        short_name: "壶之大陀螺",
        stamina_cost: 34,
        fp_cost: 26,
        moves: &[mv(3003, "战士壶大陀螺", 1.73, 3.30, 3.45, 3.65, 4.55, 1.42, 1.08, 1.46, true, 1.40, true, 41)],
    },
    SkillSlot {
        short_name: "炎拳爆裂震",
        stamina_cost: 38,
        fp_cost: 32,
        moves: &[mv(3017, "炎拳爆裂震地", 3.33, 3.62, 3.76, 3.96, 4.85, 1.50, 1.06, 1.46, true, 2.40, false, 51)],
    },
];

// ── 19. 圣树骑士（c4356 · 精英，共用 c4350 TAE） ─────────────────────────────
pub const HALIGTREE_KNIGHT_LIGHT: &[MoveSpec] = &[
    mv(3000, "骑士横斩 I", 0.63, 0.78, 0.86, 0.98, 1.52, 1.36, 1.06, 1.48, false, 0.46, true, 1),
    mv(3001, "反手斜劈 II", 0.77, 0.92, 1.00, 1.14, 1.68, 1.36, 1.06, 1.48, false, 0.56, true, 2),
    mv(3002, "骑士三连斩 III", 0.90, 1.04, 1.14, 1.28, 1.86, 1.36, 1.05, 1.48, true, 0.66, true, 3),
];
pub const HALIGTREE_KNIGHT_RIGHT: &[MoveSpec] = &[
    mv(3003, "大盾猛击 I", 0.83, 0.95, 1.04, 1.18, 1.72, 1.38, 1.05, 1.48, true, 0.60, true, 6),
    mv(3004, "迅捷直刺 II", 0.97, 1.12, 1.20, 1.34, 1.88, 1.38, 1.05, 1.48, false, 0.70, true, 7),
];
pub const HALIGTREE_KNIGHT_HEAVY: &[MoveSpec] = &[
    mv(3007, "圣树重劈 I", 1.40, 1.54, 1.64, 1.80, 2.45, 1.38, 1.05, 1.46, true, 0.98, true, 11),
    mv(3006, "蓄力强袭斩 II", 1.53, 1.68, 1.78, 1.94, 2.62, 1.38, 1.05, 1.46, true, 1.08, true, 12),
];
pub const HALIGTREE_KNIGHT_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "圣光飞环",
        stamina_cost: 20,
        fp_cost: 14,
        moves: &[mv(3032, "圣光飞环", 0.56, 0.80, 0.90, 1.04, 1.60, 1.34, 1.05, 1.48, true, 0.48, false, 21)],
    },
    SkillSlot {
        short_name: "圣辉重斩",
        stamina_cost: 24,
        fp_cost: 18,
        moves: &[mv(3024, "圣辉重斩", 1.23, 1.38, 1.48, 1.64, 2.25, 1.38, 1.05, 1.46, true, 0.88, true, 31)],
    },
    SkillSlot {
        short_name: "黄金剑气波",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3038, "黄金剑气连波", 0.53, 1.45, 1.56, 1.72, 2.35, 1.34, 1.06, 1.46, true, 0.85, true, 41)],
    },
    SkillSlot {
        short_name: "圣树辉剑阵",
        stamina_cost: 32,
        fp_cost: 26,
        moves: &[mv(3021, "圣树辉剑齐射", 1.82, 2.10, 2.22, 2.38, 3.15, 1.42, 1.05, 1.46, true, 1.40, false, 51)],
    },
];

// ── 20. 蛇人战士·熔岩鞭（c3950 · 精英） ─────────────────────────────────────
pub const MAN_SERPENT_LIGHT: &[MoveSpec] = &[
    mv(3011, "蛇刃快刺 I", 0.47, 0.59, 0.68, 0.80, 1.32, 1.35, 1.06, 1.48, false, 0.36, true, 1),
    mv(3018, "鞭剑横扫 II", 0.87, 1.05, 1.14, 1.28, 1.88, 1.38, 1.05, 1.48, false, 0.64, true, 2),
    mv(3023, "蛇身二连斩 III", 0.67, 1.38, 1.48, 1.62, 2.25, 1.36, 1.06, 1.46, true, 0.70, true, 3),
];
pub const MAN_SERPENT_RIGHT: &[MoveSpec] = &[
    mv(3010, "伸颈噬咬 I", 0.93, 1.05, 1.14, 1.28, 1.85, 1.38, 1.05, 1.48, false, 0.68, true, 6),
    mv(3024, "旋尾双连击 II", 0.73, 1.45, 1.55, 1.70, 2.35, 1.36, 1.06, 1.46, true, 0.74, true, 7),
];
pub const MAN_SERPENT_HEAVY: &[MoveSpec] = &[
    mv(3002, "长鞭重抽 I", 1.30, 1.62, 1.72, 1.88, 2.50, 1.38, 1.05, 1.46, true, 0.95, true, 11),
    mv(3022, "蛇人双连重劈 II", 1.37, 2.25, 2.36, 2.52, 3.22, 1.38, 1.06, 1.46, true, 1.05, true, 12),
];
pub const MAN_SERPENT_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "熔岩喷溅",
        stamina_cost: 20,
        fp_cost: 14,
        moves: &[mv(3008, "熔岩喷溅", 0.93, 1.12, 1.22, 1.36, 1.98, 1.36, 1.05, 1.48, true, 0.72, false, 21)],
    },
    SkillSlot {
        short_name: "炎鞭重砸",
        stamina_cost: 26,
        fp_cost: 20,
        moves: &[mv(3003, "蓄力炎鞭重砸", 2.40, 2.62, 2.75, 2.94, 3.72, 1.46, 1.05, 1.46, true, 1.80, true, 31)],
    },
    SkillSlot {
        short_name: "蛇鞭四连",
        stamina_cost: 30,
        fp_cost: 24,
        moves: &[mv(3005, "蛇鞭狂乱四连", 1.77, 3.55, 3.68, 3.88, 4.75, 1.42, 1.08, 1.46, true, 1.60, true, 41)],
    },
    SkillSlot {
        short_name: "熔岩狂岚舞",
        stamina_cost: 36,
        fp_cost: 30,
        moves: &[mv(3007, "熔岩狂岚舞", 0.93, 4.58, 4.72, 4.95, 5.85, 1.36, 1.08, 1.45, true, 2.10, true, 51)],
    },
];

// ── 21. 堕落调香师（c3700 · 精英） ──────────────────────────────────────────
pub const PERFUMER_LIGHT: &[MoveSpec] = &[
    mv(3011, "匕首快切 I", 0.57, 0.69, 0.78, 0.90, 1.42, 1.36, 1.06, 1.48, false, 0.44, true, 1),
    mv(3010, "反手短斩 II", 0.63, 0.75, 0.84, 0.96, 1.50, 1.36, 1.06, 1.48, false, 0.48, true, 2),
    mv(3016, "双连疾刺 III", 0.73, 1.15, 1.24, 1.38, 1.92, 1.36, 1.06, 1.48, true, 0.60, true, 3),
];
pub const PERFUMER_RIGHT: &[MoveSpec] = &[
    mv(3015, "迅步穿刺 I", 0.60, 0.75, 0.84, 0.96, 1.50, 1.36, 1.06, 1.48, false, 0.46, true, 6),
    mv(3022, "回身斜劈 II", 0.87, 0.99, 1.08, 1.22, 1.78, 1.38, 1.05, 1.48, true, 0.64, true, 7),
];
pub const PERFUMER_HEAVY: &[MoveSpec] = &[
    mv(3012, "调香重刺 I", 1.13, 1.25, 1.35, 1.48, 2.08, 1.38, 1.05, 1.46, true, 0.82, true, 11),
    mv(3007, "火花香三连撒粉 II", 1.24, 1.45, 1.55, 1.70, 2.32, 1.38, 1.05, 1.46, true, 0.96, false, 12),
];
pub const PERFUMER_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "瞬发火花香",
        stamina_cost: 18,
        fp_cost: 14,
        moves: &[mv(3030, "瞬发火花香", 0.48, 0.72, 0.82, 0.96, 1.52, 1.32, 1.05, 1.48, true, 0.42, false, 21)],
    },
    SkillSlot {
        short_name: "爆炎香粉波",
        stamina_cost: 22,
        fp_cost: 18,
        moves: &[mv(3038, "爆炎香粉波", 0.90, 1.15, 1.25, 1.40, 2.02, 1.36, 1.05, 1.48, true, 0.76, false, 31)],
    },
    SkillSlot {
        short_name: "炽焰齐爆",
        stamina_cost: 26,
        fp_cost: 22,
        moves: &[mv(3033, "炽焰火花齐爆", 1.18, 1.45, 1.56, 1.72, 2.35, 1.38, 1.05, 1.46, true, 0.95, false, 41)],
    },
    SkillSlot {
        short_name: "堕落火海",
        stamina_cost: 30,
        fp_cost: 28,
        moves: &[mv(3017, "堕落火海喷涌", 1.00, 1.55, 1.66, 1.82, 2.52, 1.36, 1.05, 1.46, true, 0.92, false, 51)],
    },
];

// ── 22. 祖灵之王（c4670 · 精英 / 灵兽 Boss） ─────────────────────────────────
pub const ANCESTOR_LIGHT: &[MoveSpec] = &[
    mv(3003, "灵角快顶 I", 0.40, 0.55, 0.64, 0.78, 1.32, 1.34, 1.06, 1.48, false, 0.34, true, 1),
    mv(3001, "鹿角横挑 II", 0.73, 0.99, 1.08, 1.22, 1.85, 1.36, 1.05, 1.48, false, 0.56, true, 2),
    mv(3002, "灵角踏地二连 III", 0.87, 2.45, 2.58, 2.75, 3.45, 1.36, 1.06, 1.46, true, 1.10, true, 3),
];
pub const ANCESTOR_RIGHT: &[MoveSpec] = &[
    mv(3000, "疾驰角撞 I", 0.90, 1.15, 1.25, 1.40, 2.02, 1.38, 1.05, 1.48, false, 0.68, true, 6),
    mv(3005, "前蹄践踏 II", 1.37, 1.60, 1.70, 1.86, 2.52, 1.38, 1.05, 1.46, true, 1.00, true, 7),
];
pub const ANCESTOR_HEAVY: &[MoveSpec] = &[
    mv(3004, "巨角重冲撞 I", 1.63, 1.80, 1.92, 2.08, 2.78, 1.40, 1.05, 1.46, true, 1.20, true, 11),
    mv(3008, "祖灵震地冲击 II", 1.83, 2.02, 2.14, 2.30, 3.05, 1.40, 1.05, 1.46, true, 1.35, true, 12),
];
pub const ANCESTOR_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "幽蓝灵火",
        stamina_cost: 22,
        fp_cost: 16,
        moves: &[mv(3027, "幽蓝灵火喷吐", 0.98, 1.22, 1.32, 1.48, 2.15, 1.36, 1.05, 1.48, true, 0.78, false, 21)],
    },
    SkillSlot {
        short_name: "灵息震波",
        stamina_cost: 24,
        fp_cost: 18,
        moves: &[mv(3020, "灵息震波", 1.10, 1.32, 1.42, 1.58, 2.25, 1.36, 1.05, 1.48, true, 0.85, false, 31)],
    },
    SkillSlot {
        short_name: "空步狂岚",
        stamina_cost: 32,
        fp_cost: 26,
        moves: &[mv(3009, "空中踏步狂岚", 1.87, 3.05, 3.18, 3.38, 4.25, 1.40, 1.08, 1.46, true, 1.55, true, 41)],
    },
    SkillSlot {
        short_name: "祖灵汲取",
        stamina_cost: 36,
        fp_cost: 32,
        moves: &[mv(3011, "祖灵生命汲取", 4.50, 4.95, 5.10, 5.32, 6.20, 1.50, 1.05, 1.46, true, 3.00, false, 51)],
    },
];

// ── 23. “黄金律法”拉达冈（c2190） ────────────────────────────────────────────
pub const RADAGON_LIGHT: &[MoveSpec] = &[
    mv(3009, "律法快锤 I", 0.53, 0.65, 0.74, 0.88, 1.42, 1.34, 1.06, 1.48, false, 0.42, true, 1),
    mv(3006, "横扫神锤 II", 0.63, 0.75, 0.84, 0.98, 1.52, 1.36, 1.06, 1.48, false, 0.48, true, 2),
    mv(3001, "黄金反手锤 III", 0.80, 0.98, 1.08, 1.22, 1.80, 1.36, 1.05, 1.46, true, 0.62, true, 3),
];
pub const RADAGON_RIGHT: &[MoveSpec] = &[
    mv(3005, "疾步锤击 I", 0.87, 0.98, 1.08, 1.22, 1.78, 1.36, 1.05, 1.48, false, 0.66, true, 6),
    mv(3011, "律法双连锤 II", 0.80, 2.28, 2.40, 2.56, 3.20, 1.34, 1.06, 1.46, true, 0.95, true, 7),
];
pub const RADAGON_HEAVY: &[MoveSpec] = &[
    mv(3004, "黄金震地锤 I", 1.87, 2.00, 2.12, 2.28, 2.95, 1.40, 1.05, 1.46, true, 1.35, true, 11),
    mv(3012, "律法三连重锤 II", 1.57, 3.72, 3.86, 4.06, 4.80, 1.38, 1.06, 1.45, true, 1.80, true, 12),
];
pub const RADAGON_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "黄金光波",
        stamina_cost: 22,
        fp_cost: 16,
        moves: &[mv(3010, "黄金光波斩", 1.30, 1.48, 1.58, 1.74, 2.38, 1.36, 1.05, 1.48, true, 0.95, true, 21)],
    },
    SkillSlot {
        short_name: "黄金圣枪",
        stamina_cost: 26,
        fp_cost: 22,
        moves: &[mv(3015, "黄金圣枪齐射", 0.72, 1.15, 1.26, 1.42, 2.08, 1.32, 1.05, 1.48, true, 0.72, false, 31)],
    },
    SkillSlot {
        short_name: "律法震波",
        stamina_cost: 32,
        fp_cost: 28,
        moves: &[mv(3024, "律法三连震波", 3.15, 3.45, 3.58, 3.78, 4.55, 1.44, 1.05, 1.46, true, 2.10, false, 41)],
    },
    SkillSlot {
        short_name: "黄金碎地",
        stamina_cost: 38,
        fp_cost: 34,
        moves: &[mv(3029, "腾空黄金碎地", 2.87, 4.35, 4.50, 4.72, 5.55, 1.42, 1.06, 1.45, true, 2.40, true, 51)],
    },
];

// ── 24. “黑刀之首”亚勒托（c2100） ────────────────────────────────────────────
pub const BLACK_KNIFE_LIGHT: &[MoveSpec] = &[
    mv(3002, "黑刀快切 I", 0.60, 0.72, 0.80, 0.94, 1.45, 1.36, 1.06, 1.48, false, 0.45, true, 1),
    mv(3016, "逆刃疾斩 II", 0.63, 0.76, 0.85, 0.98, 1.50, 1.36, 1.06, 1.48, false, 0.48, true, 2),
    mv(3014, "影步双连斩 III", 1.33, 1.55, 1.65, 1.80, 2.40, 1.40, 1.06, 1.46, true, 0.95, true, 3),
];
pub const BLACK_KNIFE_RIGHT: &[MoveSpec] = &[
    mv(3000, "贴地斜掠 I", 1.13, 1.26, 1.36, 1.50, 2.08, 1.38, 1.06, 1.48, false, 0.82, true, 6),
    mv(3012, "疾影二连刺 II", 1.53, 1.90, 2.02, 2.18, 2.80, 1.40, 1.06, 1.46, true, 1.10, true, 7),
];
pub const BLACK_KNIFE_HEAVY: &[MoveSpec] = &[
    mv(3007, "命定双斩 I", 1.97, 2.25, 2.38, 2.55, 3.20, 1.42, 1.05, 1.46, true, 1.40, true, 11),
    mv(3001, "暗影五连舞 II", 1.53, 3.88, 4.02, 4.22, 4.95, 1.40, 1.08, 1.46, true, 1.95, true, 12),
];
pub const BLACK_KNIFE_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "死之刃",
        stamina_cost: 20,
        fp_cost: 16,
        moves: &[mv(3003, "死之刃剑气", 1.02, 1.25, 1.35, 1.50, 2.15, 1.36, 1.05, 1.48, true, 0.78, false, 21)],
    },
    SkillSlot {
        short_name: "黑刀跃斩",
        stamina_cost: 24,
        fp_cost: 20,
        moves: &[mv(3017, "黑刀跃斩波", 1.13, 1.32, 1.42, 1.58, 2.22, 1.38, 1.06, 1.48, true, 0.85, true, 31)],
    },
    SkillSlot {
        short_name: "命定穿刺",
        stamina_cost: 28,
        fp_cost: 24,
        moves: &[mv(3006, "命定之死穿刺", 1.47, 1.68, 1.80, 1.96, 2.62, 1.40, 1.06, 1.46, true, 1.08, true, 41)],
    },
    SkillSlot {
        short_name: "死刃风暴",
        stamina_cost: 34,
        fp_cost: 30,
        moves: &[mv(3004, "死之刃连发风暴", 1.38, 2.20, 2.34, 2.52, 3.25, 1.38, 1.06, 1.46, true, 1.25, false, 51)],
    },
];

// ── 25. “接肢”贵族后裔（c4690） ──────────────────────────────────────────────
pub const GRAFTED_SCION_LIGHT: &[MoveSpec] = &[
    mv(3015, "迅刺快剑 I", 0.27, 0.45, 0.54, 0.68, 1.22, 1.30, 1.06, 1.48, false, 0.25, true, 1),
    mv(3004, "双剑齐刺 II", 0.67, 0.80, 0.88, 1.02, 1.55, 1.36, 1.06, 1.48, false, 0.50, true, 2),
    mv(3002, "交叉双连斩 III", 0.60, 0.92, 1.02, 1.16, 1.75, 1.36, 1.06, 1.46, true, 0.55, true, 3),
];
pub const GRAFTED_SCION_RIGHT: &[MoveSpec] = &[
    mv(3016, "侧步双挑 I", 0.67, 0.82, 0.92, 1.06, 1.60, 1.36, 1.06, 1.48, false, 0.52, true, 6),
    mv(3014, "旋身双劈 II", 0.90, 1.06, 1.16, 1.30, 1.90, 1.38, 1.06, 1.46, true, 0.70, true, 7),
];
pub const GRAFTED_SCION_HEAVY: &[MoveSpec] = &[
    mv(3013, "接肢四连刺 I", 1.13, 1.72, 1.84, 2.00, 2.65, 1.38, 1.06, 1.46, true, 0.92, true, 11),
    mv(3007, "重盾压地斩 II", 0.70, 1.35, 1.46, 1.62, 2.25, 1.36, 1.05, 1.46, true, 0.75, true, 12),
];
pub const GRAFTED_SCION_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "黄金圣啸",
        stamina_cost: 22,
        fp_cost: 16,
        moves: &[mv(3005, "黄金圣啸震波", 1.42, 1.65, 1.76, 1.92, 2.60, 1.38, 1.05, 1.48, true, 1.05, false, 21)],
    },
    SkillSlot {
        short_name: "贵族剑舞",
        stamina_cost: 26,
        fp_cost: 20,
        moves: &[mv(3017, "贵族五连剑舞", 1.37, 1.76, 1.88, 2.05, 2.72, 1.38, 1.06, 1.46, true, 1.05, true, 31)],
    },
    SkillSlot {
        short_name: "接肢八连",
        stamina_cost: 30,
        fp_cost: 24,
        moves: &[mv(3018, "接肢狂斩八连", 1.03, 2.20, 2.34, 2.52, 3.25, 1.38, 1.08, 1.46, true, 1.15, true, 41)],
    },
    SkillSlot {
        short_name: "仪典狂潮",
        stamina_cost: 36,
        fp_cost: 30,
        moves: &[mv(3021, "仪典剑刃狂潮", 1.70, 2.78, 2.92, 3.12, 3.95, 1.40, 1.08, 1.45, true, 1.55, true, 51)],
    },
];

// ── 26. 老将·盖乌斯（c5000 · DLC） ───────────────────────────────────────────
pub const GAIUS_LIGHT: &[MoveSpec] = &[
    mv(3002, "剑枪快扫 I", 0.60, 0.82, 0.92, 1.06, 1.62, 1.36, 1.06, 1.48, false, 0.48, true, 1),
    mv(3029, "双连横挑 II", 0.77, 0.98, 1.08, 1.22, 1.80, 1.36, 1.06, 1.48, false, 0.60, true, 2),
    mv(3021, "铁骑回旋刺 III", 0.93, 1.08, 1.18, 1.32, 1.92, 1.38, 1.05, 1.46, true, 0.72, true, 3),
];
pub const GAIUS_RIGHT: &[MoveSpec] = &[
    mv(3015, "重力斜刺 I", 1.17, 1.28, 1.38, 1.52, 2.15, 1.38, 1.05, 1.48, false, 0.85, true, 6),
    mv(3004, "剑枪二连斩 II", 1.00, 2.42, 2.55, 2.72, 3.40, 1.36, 1.06, 1.46, true, 1.05, true, 7),
];
pub const GAIUS_HEAVY: &[MoveSpec] = &[
    mv(3000, "重力穿刺枪 I", 1.10, 1.22, 1.32, 1.48, 2.12, 1.36, 1.05, 1.46, true, 0.82, true, 11),
    mv(3001, "裂地重力重挑 II", 1.60, 1.74, 1.86, 2.02, 2.72, 1.40, 1.05, 1.46, true, 1.18, true, 12),
];
pub const GAIUS_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "重力枪波",
        stamina_cost: 24,
        fp_cost: 16,
        moves: &[mv(3008, "重力枪震波", 1.73, 1.88, 2.00, 2.16, 2.82, 1.40, 1.05, 1.48, true, 1.25, true, 21)],
    },
    SkillSlot {
        short_name: "战猪突进",
        stamina_cost: 26,
        fp_cost: 20,
        moves: &[mv(3010, "战猪狂突进", 0.12, 0.90, 1.02, 1.18, 1.85, 1.32, 1.08, 1.46, true, 0.45, true, 31)],
    },
    SkillSlot {
        short_name: "重力陨石",
        stamina_cost: 30,
        fp_cost: 26,
        moves: &[mv(3014, "重力陨石齐射", 2.65, 3.78, 3.92, 4.12, 4.88, 1.44, 1.05, 1.46, true, 2.00, false, 41)],
    },
    SkillSlot {
        short_name: "螺旋冲锋",
        stamina_cost: 38,
        fp_cost: 34,
        moves: &[mv(3013, "重力螺旋冲锋爆", 4.25, 4.65, 4.80, 5.02, 5.85, 1.46, 1.08, 1.45, true, 2.80, true, 51)],
    },
];

// ── 27. “指头之母”梅蒂尔（c5200 · DLC） ──────────────────────────────────────
pub const METYR_LIGHT: &[MoveSpec] = &[
    mv(3014, "巨指快拍 I", 0.63, 0.78, 0.88, 1.02, 1.60, 1.36, 1.05, 1.48, false, 0.50, true, 1),
    mv(3003, "六指连压 II", 0.87, 1.05, 1.15, 1.30, 1.92, 1.38, 1.06, 1.48, false, 0.68, true, 2),
    mv(3023, "指掌震扫 III", 0.90, 1.20, 1.32, 1.48, 2.15, 1.38, 1.05, 1.46, true, 0.75, true, 3),
];
pub const METYR_RIGHT: &[MoveSpec] = &[
    mv(3005, "尾鞭双扫 I", 1.03, 1.95, 2.08, 2.24, 2.90, 1.38, 1.05, 1.48, false, 0.90, true, 6),
    mv(3029, "辉光重拍 II", 0.90, 1.32, 1.44, 1.60, 2.28, 1.38, 1.05, 1.46, true, 0.80, true, 7),
];
pub const METYR_HEAVY: &[MoveSpec] = &[
    mv(3001, "星光震地砸 I", 1.87, 2.02, 2.14, 2.30, 3.00, 1.42, 1.05, 1.46, true, 1.35, true, 11),
    mv(3025, "指母三连重压 II", 1.20, 3.10, 3.24, 3.44, 4.20, 1.38, 1.06, 1.45, true, 1.60, true, 12),
];
pub const METYR_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "微缩星光",
        stamina_cost: 22,
        fp_cost: 16,
        moves: &[mv(3010, "微缩星光弹", 1.05, 1.28, 1.40, 1.56, 2.22, 1.36, 1.05, 1.48, true, 0.82, false, 21)],
    },
    SkillSlot {
        short_name: "星辉连珠",
        stamina_cost: 28,
        fp_cost: 24,
        moves: &[mv(3015, "星辉连珠齐射", 1.98, 4.30, 4.45, 4.66, 5.45, 1.42, 1.05, 1.46, true, 2.20, false, 31)],
    },
    SkillSlot {
        short_name: "三重激光",
        stamina_cost: 32,
        fp_cost: 28,
        moves: &[mv(3017, "三重激光横扫", 2.15, 3.32, 3.46, 3.66, 4.45, 1.42, 1.05, 1.46, true, 2.05, false, 41)],
    },
    SkillSlot {
        short_name: "宇宙脉冲",
        stamina_cost: 38,
        fp_cost: 34,
        moves: &[mv(3031, "宇宙脉冲大爆发", 3.60, 5.55, 5.70, 5.95, 6.80, 1.46, 1.06, 1.45, true, 3.10, false, 51)],
    },
];

// ── 28. 失乡骑士（c3010 · 精英） ─────────────────────────────────────────────
pub const BANISHED_KNIGHT_LIGHT: &[MoveSpec] = &[
    mv(3000, "疾风横斩 I", 0.63, 0.76, 0.85, 0.98, 1.50, 1.36, 1.06, 1.48, false, 0.48, true, 1),
    mv(3001, "反手斜劈 II", 0.63, 0.78, 0.88, 1.02, 1.55, 1.36, 1.06, 1.48, false, 0.48, true, 2),
    mv(3002, "双剑回旋斩 III", 0.63, 0.80, 0.90, 1.04, 1.60, 1.36, 1.06, 1.46, true, 0.50, true, 3),
];
pub const BANISHED_KNIGHT_RIGHT: &[MoveSpec] = &[
    mv(3007, "踏步快刺 I", 0.73, 0.92, 1.02, 1.16, 1.70, 1.36, 1.06, 1.48, false, 0.56, true, 6),
    mv(3010, "旋身重扫 II", 0.83, 0.99, 1.08, 1.22, 1.78, 1.36, 1.06, 1.46, true, 0.64, true, 7),
];
pub const BANISHED_KNIGHT_HEAVY: &[MoveSpec] = &[
    mv(3005, "失乡重劈 I", 0.93, 1.12, 1.22, 1.36, 1.95, 1.36, 1.05, 1.46, true, 0.72, true, 11),
    mv(3006, "破盾蓄力斩 II", 1.37, 1.50, 1.60, 1.76, 2.38, 1.38, 1.05, 1.46, true, 0.98, true, 12),
];
pub const BANISHED_KNIGHT_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "风暴突刺",
        stamina_cost: 20,
        fp_cost: 14,
        moves: &[mv(3011, "风暴踏步突刺", 0.08, 0.55, 0.65, 0.80, 1.38, 1.30, 1.08, 1.48, true, 0.25, true, 21)],
    },
    SkillSlot {
        short_name: "飓风震地",
        stamina_cost: 24,
        fp_cost: 18,
        moves: &[mv(3015, "飓风震地击", 0.97, 1.15, 1.25, 1.40, 2.02, 1.36, 1.06, 1.48, true, 0.76, true, 31)],
    },
    SkillSlot {
        short_name: "风暴足",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3008, "风暴足爆裂", 1.37, 1.55, 1.66, 1.82, 2.45, 1.38, 1.06, 1.46, true, 1.02, false, 41)],
    },
    SkillSlot {
        short_name: "风暴袭连斩",
        stamina_cost: 32,
        fp_cost: 26,
        moves: &[mv(3003, "风暴袭四连斩", 0.97, 2.30, 2.42, 2.60, 3.28, 1.36, 1.08, 1.46, true, 1.15, true, 51)],
    },
];

// ── 29. 萨米尔古英雄（c7100 · 精英） ─────────────────────────────────────────
pub const ZAMOR_HERO_LIGHT: &[MoveSpec] = &[
    mv(3003, "冰刃闪斩 I", 0.33, 0.50, 0.58, 0.72, 1.25, 1.32, 1.06, 1.48, false, 0.28, true, 1),
    mv(3021, "旋步斜切 II", 0.57, 0.72, 0.82, 0.96, 1.48, 1.36, 1.06, 1.48, false, 0.44, true, 2),
    mv(3001, "弯刀疾掠 III", 0.73, 0.90, 1.00, 1.14, 1.68, 1.36, 1.06, 1.46, true, 0.56, true, 3),
];
pub const ZAMOR_HERO_RIGHT: &[MoveSpec] = &[
    mv(3006, "冰舞突刺 I", 0.67, 0.85, 0.95, 1.08, 1.62, 1.36, 1.06, 1.48, false, 0.52, true, 6),
    mv(3007, "旋风双斩 II", 0.80, 1.30, 1.40, 1.55, 2.15, 1.36, 1.06, 1.46, true, 0.72, true, 7),
];
pub const ZAMOR_HERO_HEAVY: &[MoveSpec] = &[
    mv(3004, "古英雄连劈 I", 1.33, 1.92, 2.04, 2.20, 2.85, 1.38, 1.06, 1.46, true, 1.05, true, 11),
    mv(3020, "霜刃二连斩 II", 0.53, 1.16, 1.26, 1.42, 2.05, 1.34, 1.06, 1.46, true, 0.60, true, 12),
];
pub const ZAMOR_HERO_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "寒霜突袭",
        stamina_cost: 18,
        fp_cost: 14,
        moves: &[mv(3013, "寒霜突袭波", 0.58, 0.82, 0.92, 1.06, 1.62, 1.34, 1.05, 1.48, true, 0.48, false, 21)],
    },
    SkillSlot {
        short_name: "萨米尔冰暴",
        stamina_cost: 24,
        fp_cost: 20,
        moves: &[mv(3008, "萨米尔冰风暴", 0.83, 1.02, 1.12, 1.28, 1.92, 1.36, 1.05, 1.48, true, 0.66, false, 31)],
    },
    SkillSlot {
        short_name: "极寒吐息",
        stamina_cost: 26,
        fp_cost: 22,
        moves: &[mv(3009, "极寒冰雾吐息", 1.78, 2.05, 2.18, 2.34, 3.00, 1.40, 1.05, 1.46, true, 1.25, false, 41)],
    },
    SkillSlot {
        short_name: "霜华终结舞",
        stamina_cost: 32,
        fp_cost: 28,
        moves: &[mv(3023, "霜华三连终结舞", 0.90, 2.15, 2.28, 2.45, 3.15, 1.36, 1.08, 1.46, true, 1.10, true, 51)],
    },
];

// ── 30. 守墓斗士（c3400 · 精英） ─────────────────────────────────────────────
pub const GRAVE_DUELIST_LIGHT: &[MoveSpec] = &[
    mv(3000, "战斧快挥 I", 0.53, 0.66, 0.76, 0.90, 1.45, 1.34, 1.06, 1.48, false, 0.42, true, 1),
    mv(3003, "斗士横扫 II", 0.80, 1.15, 1.25, 1.40, 1.98, 1.36, 1.05, 1.48, false, 0.64, true, 2),
    mv(3008, "重柄回击 III", 0.83, 0.96, 1.06, 1.20, 1.78, 1.36, 1.05, 1.46, true, 0.64, true, 3),
];
pub const GRAVE_DUELIST_RIGHT: &[MoveSpec] = &[
    mv(3001, "大斧斜劈 I", 0.93, 1.06, 1.16, 1.30, 1.88, 1.36, 1.05, 1.48, false, 0.72, true, 6),
    mv(3004, "链斧二连砸 II", 1.07, 2.92, 3.05, 3.22, 3.92, 1.36, 1.06, 1.46, true, 1.20, true, 7),
];
pub const GRAVE_DUELIST_HEAVY: &[MoveSpec] = &[
    mv(3007, "裂地重锤 I", 1.60, 1.74, 1.86, 2.02, 2.68, 1.40, 1.05, 1.46, true, 1.18, true, 11),
    mv(3005, "角斗五连抡 II", 2.27, 3.52, 3.66, 3.85, 4.60, 1.40, 1.06, 1.45, true, 1.80, true, 12),
];
pub const GRAVE_DUELIST_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "震地怒吼",
        stamina_cost: 22,
        fp_cost: 16,
        moves: &[mv(3025, "角斗士怒吼震波", 0.98, 1.45, 1.56, 1.72, 2.38, 1.36, 1.05, 1.48, true, 0.85, false, 21)],
    },
    SkillSlot {
        short_name: "铁链旋风",
        stamina_cost: 26,
        fp_cost: 20,
        moves: &[mv(3010, "链斧六连乱舞", 1.03, 2.65, 2.78, 2.96, 3.68, 1.36, 1.08, 1.46, true, 1.25, true, 31)],
    },
    SkillSlot {
        short_name: "大锤震波",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3019, "大锤裂地冲击波", 1.85, 2.15, 2.28, 2.45, 3.15, 1.40, 1.05, 1.46, true, 1.35, false, 41)],
    },
    SkillSlot {
        short_name: "狂风链锤",
        stamina_cost: 34,
        fp_cost: 28,
        moves: &[mv(3006, "狂风铁链十四连", 0.47, 3.78, 3.92, 4.12, 4.90, 1.34, 1.08, 1.45, true, 1.40, true, 51)],
    },
];

// ── 31. 卢恩熊（c4630 · 精英） ───────────────────────────────────────────────
pub const RUNEBEAR_LIGHT: &[MoveSpec] = &[
    mv(3026, "疾爪快拍 I", 0.53, 0.80, 0.90, 1.04, 1.60, 1.34, 1.06, 1.48, false, 0.45, true, 1),
    mv(3027, "左爪斜掠 II", 0.53, 0.76, 0.86, 1.00, 1.56, 1.34, 1.06, 1.48, false, 0.45, true, 2),
    mv(3003, "熊掌横扫 III", 0.77, 0.90, 1.00, 1.14, 1.72, 1.36, 1.05, 1.46, true, 0.60, true, 3),
];
pub const RUNEBEAR_RIGHT: &[MoveSpec] = &[
    mv(3004, "狂熊突扑 I", 0.83, 1.10, 1.20, 1.35, 1.98, 1.36, 1.06, 1.48, false, 0.66, true, 6),
    mv(3022, "疾驰冲撞 II", 0.73, 1.10, 1.20, 1.36, 1.98, 1.36, 1.06, 1.46, true, 0.62, true, 7),
];
pub const RUNEBEAR_HEAVY: &[MoveSpec] = &[
    mv(3021, "双掌震地砸 I", 1.33, 1.70, 1.82, 1.98, 2.65, 1.38, 1.05, 1.46, true, 1.02, true, 11),
    mv(3024, "巨熊二连重拍 II", 1.70, 2.74, 2.88, 3.06, 3.80, 1.40, 1.06, 1.45, true, 1.45, true, 12),
];
pub const RUNEBEAR_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "狂熊突进",
        stamina_cost: 22,
        fp_cost: 14,
        moves: &[mv(3009, "狂熊猛冲扑击", 0.77, 1.45, 1.56, 1.72, 2.38, 1.36, 1.08, 1.48, true, 0.72, true, 21)],
    },
    SkillSlot {
        short_name: "裂地熊掌",
        stamina_cost: 26,
        fp_cost: 18,
        moves: &[mv(3010, "裂地巨掌震击", 1.03, 1.52, 1.64, 1.80, 2.48, 1.38, 1.06, 1.46, true, 0.85, true, 31)],
    },
    SkillSlot {
        short_name: "地裂连砸",
        stamina_cost: 30,
        fp_cost: 24,
        moves: &[mv(3034, "地裂双连重砸", 1.23, 2.28, 2.40, 2.58, 3.28, 1.38, 1.06, 1.46, true, 1.15, true, 41)],
    },
    SkillSlot {
        short_name: "卢恩咆哮",
        stamina_cost: 34,
        fp_cost: 28,
        moves: &[mv(3016, "卢恩熊音波咆哮", 1.30, 2.65, 2.78, 2.96, 3.72, 1.38, 1.05, 1.46, true, 1.25, false, 51)],
    },
];

// ── 32. 巨型指虫（c4240 · 精英） ─────────────────────────────────────────────
pub const FINGER_CREEPER_LIGHT: &[MoveSpec] = &[
    mv(3012, "指节瞬拍 I", 0.17, 0.34, 0.44, 0.58, 1.15, 1.28, 1.06, 1.48, false, 0.18, true, 1),
    mv(3000, "五指快扫 II", 0.43, 0.70, 0.80, 0.94, 1.52, 1.34, 1.06, 1.48, false, 0.38, true, 2),
    mv(3004, "巨掌反拍 III", 0.73, 0.99, 1.08, 1.22, 1.82, 1.36, 1.05, 1.46, true, 0.58, true, 3),
];
pub const FINGER_CREEPER_RIGHT: &[MoveSpec] = &[
    mv(3000, "迅捷掌击 I", 0.43, 0.70, 0.80, 0.94, 1.52, 1.34, 1.06, 1.48, false, 0.38, true, 6),
    mv(3002, "巨指重砸 II", 1.27, 1.42, 1.52, 1.68, 2.32, 1.38, 1.05, 1.46, true, 0.92, true, 7),
];
pub const FINGER_CREEPER_HEAVY: &[MoveSpec] = &[
    mv(3002, "五指压碎 I", 1.27, 1.42, 1.52, 1.68, 2.32, 1.38, 1.05, 1.46, true, 0.92, true, 11),
    mv(3011, "腾跃巨掌压顶 II", 2.27, 2.45, 2.58, 2.76, 3.50, 1.42, 1.05, 1.45, true, 1.55, true, 12),
];
pub const FINGER_CREEPER_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "指尖突袭",
        stamina_cost: 18,
        fp_cost: 12,
        moves: &[mv(3012, "指尖迅捷突袭", 0.17, 0.35, 0.45, 0.60, 1.18, 1.28, 1.08, 1.48, true, 0.20, true, 21)],
    },
    SkillSlot {
        short_name: "疾爬六连",
        stamina_cost: 24,
        fp_cost: 18,
        moves: &[mv(3001, "六指疾爬连击", 0.57, 1.60, 1.72, 1.88, 2.55, 1.34, 1.08, 1.46, true, 0.65, true, 31)],
    },
    SkillSlot {
        short_name: "巨掌压顶",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3011, "腾空巨掌压顶", 2.27, 2.45, 2.58, 2.76, 3.50, 1.42, 1.06, 1.46, true, 1.55, true, 41)],
    },
    SkillSlot {
        short_name: "卡利亚束缚环",
        stamina_cost: 30,
        fp_cost: 26,
        moves: &[mv(3013, "卡利亚魔环弹", 2.45, 2.70, 2.82, 3.00, 3.72, 1.44, 1.05, 1.46, true, 1.75, false, 51)],
    },
];

// ── 33. 黑夜王·赫奥斯托（c7580 · 首领） ───────────────────────────────────────
pub const HEOLSTOR_LIGHT: &[MoveSpec] = &[
    mv(3005, "黑夜瞬斩 I", 0.50, 0.72, 0.82, 0.96, 1.55, 1.38, 1.08, 1.50, false, 0.42, true, 1),
    mv(3001, "暗夜斜切 II", 0.73, 0.90, 1.00, 1.15, 1.75, 1.38, 1.08, 1.48, false, 0.58, true, 2),
    mv(3000, "裂夜重斩 III", 1.17, 1.34, 1.45, 1.60, 2.25, 1.36, 1.06, 1.46, true, 0.88, true, 3),
];
pub const HEOLSTOR_RIGHT: &[MoveSpec] = &[
    mv(3006, "永夜旋斩 I", 0.97, 1.24, 1.35, 1.50, 2.18, 1.38, 1.06, 1.48, false, 0.76, true, 6),
    mv(3003, "星夜二连裂空 II", 1.17, 3.92, 4.02, 4.18, 4.85, 1.38, 1.08, 1.46, true, 1.35, true, 7),
];
pub const HEOLSTOR_HEAVY: &[MoveSpec] = &[
    mv(3018, "夜王重劈 I", 2.40, 2.55, 2.68, 2.85, 3.55, 1.44, 1.06, 1.46, true, 1.65, true, 11),
    mv(3020, "双夜交叉斩 II", 2.27, 3.56, 3.68, 3.86, 4.60, 1.42, 1.08, 1.45, true, 1.95, true, 12),
];
pub const HEOLSTOR_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "黑夜剑波",
        stamina_cost: 24,
        fp_cost: 16,
        moves: &[mv(3007, "黑夜剑波裂斩", 1.43, 1.92, 2.05, 2.24, 3.05, 1.40, 1.06, 1.48, true, 1.15, true, 21)],
    },
    SkillSlot {
        short_name: "夜幕强袭",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3019, "夜幕重斩强袭", 2.73, 3.16, 3.28, 3.48, 4.25, 1.45, 1.06, 1.46, true, 1.85, true, 31)],
    },
    SkillSlot {
        short_name: "黑夜六连舞",
        stamina_cost: 34,
        fp_cost: 28,
        moves: &[mv(3021, "黑夜王六连剑舞", 1.43, 4.08, 4.22, 4.42, 5.20, 1.40, 1.10, 1.46, true, 2.10, true, 41)],
    },
    SkillSlot {
        short_name: "永夜天幕",
        stamina_cost: 42,
        fp_cost: 36,
        moves: &[mv(3016, "永夜裂界大招", 3.37, 6.75, 6.90, 7.15, 8.10, 1.50, 1.10, 1.45, true, 3.20, false, 51)],
    },
];

// ── 34. 暗漂骑士·弗尔戈（c7600 · 首领） ───────────────────────────────────────
pub const FULGHOR_LIGHT: &[MoveSpec] = &[
    mv(3005, "暗漂疾刺 I", 1.13, 1.36, 1.46, 1.62, 2.25, 1.42, 1.06, 1.48, false, 0.86, true, 1),
    mv(3003, "辉光横扫 II", 1.30, 1.42, 1.54, 1.70, 2.35, 1.42, 1.06, 1.48, false, 0.96, true, 2),
    mv(3008, "暗潮重挑 III", 1.83, 2.20, 2.32, 2.48, 3.15, 1.44, 1.06, 1.46, true, 1.35, true, 3),
];
pub const FULGHOR_RIGHT: &[MoveSpec] = &[
    mv(3004, "双连骑枪斩 I", 1.77, 2.16, 2.28, 2.45, 3.12, 1.44, 1.06, 1.46, false, 1.30, true, 6),
    mv(3001, "暗漂突袭连击 II", 1.60, 2.60, 2.72, 2.90, 3.60, 1.42, 1.08, 1.46, true, 1.45, true, 7),
];
pub const FULGHOR_HEAVY: &[MoveSpec] = &[
    mv(3006, "辉光裂地刺 I", 1.93, 2.30, 2.42, 2.60, 3.28, 1.44, 1.06, 1.46, true, 1.45, true, 11),
    mv(3007, "夜光贯地重击 II", 2.23, 2.45, 2.58, 2.76, 3.45, 1.45, 1.06, 1.46, true, 1.62, true, 12),
];
pub const FULGHOR_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "夜光长枪",
        stamina_cost: 24,
        fp_cost: 16,
        moves: &[mv(3013, "夜光长枪突刺", 2.13, 2.50, 2.62, 2.80, 3.48, 1.46, 1.06, 1.48, true, 1.55, true, 21)],
    },
    SkillSlot {
        short_name: "暗漂二连破",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3009, "暗漂骑士二连破", 2.17, 2.55, 2.68, 2.86, 3.60, 1.45, 1.06, 1.46, true, 1.65, true, 31)],
    },
    SkillSlot {
        short_name: "圣夜雷枪",
        stamina_cost: 34,
        fp_cost: 28,
        moves: &[mv(3010, "圣夜雷枪轰击", 4.33, 4.50, 4.65, 4.88, 5.75, 1.55, 1.08, 1.46, true, 2.85, true, 41)],
    },
    SkillSlot {
        short_name: "夜光箭雨",
        stamina_cost: 38,
        fp_cost: 34,
        moves: &[mv(3012, "夜光箭雨齐射", 2.43, 4.85, 5.00, 5.25, 6.20, 1.46, 1.08, 1.46, true, 2.50, false, 51)],
    },
];

// ── 35. 火焰主教（c3910 · 首领） ─────────────────────────────────────────────
pub const FIRE_PRELATE_LIGHT: &[MoveSpec] = &[
    mv(3023, "赤焰快锤 I", 0.60, 0.74, 0.84, 0.98, 1.55, 1.36, 1.05, 1.48, false, 0.48, true, 1),
    mv(3026, "主教横扫 II", 0.77, 0.90, 1.00, 1.14, 1.72, 1.36, 1.05, 1.48, false, 0.60, true, 2),
    mv(3012, "烈焰震锤 III", 0.80, 1.02, 1.12, 1.28, 1.95, 1.36, 1.05, 1.46, true, 0.68, true, 3),
];
pub const FIRE_PRELATE_RIGHT: &[MoveSpec] = &[
    mv(3011, "赤铁斜劈 I", 1.13, 1.30, 1.42, 1.58, 2.25, 1.36, 1.05, 1.46, false, 0.85, true, 6),
    mv(3013, "主教双连砸 II", 1.37, 2.62, 2.74, 2.92, 3.62, 1.36, 1.06, 1.46, true, 1.18, true, 7),
];
pub const FIRE_PRELATE_HEAVY: &[MoveSpec] = &[
    mv(3010, "重锤裂地 I", 1.33, 1.50, 1.62, 1.78, 2.45, 1.36, 1.04, 1.46, true, 0.98, true, 11),
    mv(3014, "焰锤爆地 II", 1.87, 2.04, 2.16, 2.34, 3.05, 1.38, 1.05, 1.45, true, 1.35, true, 12),
];
pub const FIRE_PRELATE_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "主教吐火",
        stamina_cost: 22,
        fp_cost: 16,
        moves: &[mv(3025, "火焰主教吐息", 1.30, 1.60, 1.72, 1.88, 2.48, 1.36, 1.05, 1.48, true, 0.95, false, 21)],
    },
    SkillSlot {
        short_name: "主教冲锋",
        stamina_cost: 26,
        fp_cost: 20,
        moves: &[mv(3018, "主教重锤冲锋", 1.53, 2.85, 2.98, 3.16, 3.92, 1.38, 1.08, 1.46, true, 1.65, true, 31)],
    },
    SkillSlot {
        short_name: "赤焰爆发",
        stamina_cost: 32,
        fp_cost: 26,
        moves: &[mv(3000, "赤焰大爆锤", 2.50, 2.68, 2.80, 2.98, 3.72, 1.44, 1.06, 1.46, true, 1.75, true, 41)],
    },
    SkillSlot {
        short_name: "烈火三连震",
        stamina_cost: 38,
        fp_cost: 32,
        moves: &[mv(3015, "主教烈火三连震", 1.60, 3.30, 3.44, 3.64, 4.35, 1.40, 1.08, 1.45, true, 1.95, true, 51)],
    },
];

// ── 36. 火焰骑士（c5160 · 精英 · DLC） ───────────────────────────────────────
pub const FIRE_KNIGHT_LIGHT: &[MoveSpec] = &[
    mv(3001, "火剑疾刺 I", 0.57, 0.68, 0.78, 0.92, 1.48, 1.36, 1.06, 1.50, false, 0.44, true, 1),
    mv(3005, "斜挑火刃 II", 0.70, 0.90, 1.00, 1.14, 1.72, 1.36, 1.06, 1.48, false, 0.56, true, 2),
    mv(3002, "烈焰横斩 III", 0.77, 0.94, 1.04, 1.18, 1.80, 1.36, 1.06, 1.46, true, 0.62, true, 3),
];
pub const FIRE_KNIGHT_RIGHT: &[MoveSpec] = &[
    mv(3000, "骑士直刺 I", 0.73, 0.84, 0.94, 1.08, 1.68, 1.36, 1.06, 1.48, false, 0.56, true, 6),
    mv(3003, "旋身火劈 II", 0.93, 1.12, 1.22, 1.38, 2.02, 1.36, 1.05, 1.46, true, 0.74, true, 7),
];
pub const FIRE_KNIGHT_HEAVY: &[MoveSpec] = &[
    mv(3006, "重焰斜斩 I", 1.27, 1.46, 1.58, 1.74, 2.38, 1.36, 1.05, 1.46, true, 0.96, true, 11),
    mv(3007, "破甲大劈 II", 1.53, 1.72, 1.84, 2.00, 2.68, 1.38, 1.05, 1.46, true, 1.15, true, 12),
];
pub const FIRE_KNIGHT_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "梅瑟莫火球",
        stamina_cost: 20,
        fp_cost: 14,
        moves: &[mv(3004, "追踪火焰弹", 1.00, 1.25, 1.36, 1.52, 2.15, 1.36, 1.05, 1.48, true, 0.80, false, 21)],
    },
    SkillSlot {
        short_name: "疾炎突刺",
        stamina_cost: 24,
        fp_cost: 18,
        moves: &[mv(3014, "疾炎火刃突刺", 0.63, 0.82, 0.94, 1.10, 1.78, 1.36, 1.06, 1.48, true, 0.54, true, 31)],
    },
    SkillSlot {
        short_name: "焰蛇斩",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3013, "火焰骑士焰蛇斩", 1.07, 1.24, 1.36, 1.52, 2.22, 1.38, 1.06, 1.46, true, 0.86, true, 41)],
    },
    SkillSlot {
        short_name: "烈焰横扫波",
        stamina_cost: 32,
        fp_cost: 26,
        moves: &[mv(3008, "火焰波纹大斩", 1.27, 1.45, 1.58, 1.74, 2.48, 1.38, 1.06, 1.46, true, 0.98, true, 51)],
    },
];

// ── 37. 角战士（c5250 · 精英 · DLC） ─────────────────────────────────────────
pub const HORNED_WARRIOR_LIGHT: &[MoveSpec] = &[
    mv(3001, "角刃快斩 I", 0.83, 1.00, 1.10, 1.25, 1.88, 1.38, 1.06, 1.48, false, 0.66, true, 1),
    mv(3000, "曲剑斜扫 II", 0.87, 1.04, 1.14, 1.28, 1.92, 1.38, 1.06, 1.48, false, 0.68, true, 2),
    mv(3003, "双刃强斩 III", 0.90, 1.16, 1.28, 1.44, 2.10, 1.38, 1.06, 1.46, true, 0.76, true, 3),
];
pub const HORNED_WARRIOR_RIGHT: &[MoveSpec] = &[
    mv(3002, "旋身曲斩 I", 1.23, 1.46, 1.58, 1.74, 2.40, 1.38, 1.05, 1.46, false, 0.94, true, 6),
    mv(3007, "角刃二连斩 II", 0.93, 2.82, 2.94, 3.12, 3.80, 1.38, 1.08, 1.46, true, 1.35, true, 7),
];
pub const HORNED_WARRIOR_HEAVY: &[MoveSpec] = &[
    mv(3004, "霸体裂劈 I", 1.47, 1.64, 1.76, 1.92, 2.60, 1.38, 1.05, 1.46, true, 1.10, true, 11),
    mv(3005, "角战重斩 II", 1.50, 1.66, 1.78, 1.95, 2.65, 1.38, 1.05, 1.46, true, 1.14, true, 12),
];
pub const HORNED_WARRIOR_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "角灵突斩",
        stamina_cost: 22,
        fp_cost: 16,
        moves: &[mv(3013, "角灵唤角突斩", 0.83, 1.18, 1.30, 1.46, 2.15, 1.38, 1.06, 1.48, true, 0.75, true, 21)],
    },
    SkillSlot {
        short_name: "地角喷涌",
        stamina_cost: 26,
        fp_cost: 20,
        moves: &[mv(3014, "幽影地角喷涌", 1.17, 1.48, 1.60, 1.76, 2.45, 1.38, 1.05, 1.48, true, 0.92, false, 31)],
    },
    SkillSlot {
        short_name: "圣角震斩",
        stamina_cost: 30,
        fp_cost: 24,
        moves: &[mv(3008, "圣角破地斩", 2.00, 2.15, 2.28, 2.46, 3.18, 1.42, 1.06, 1.46, true, 1.45, true, 41)],
    },
    SkillSlot {
        short_name: "角战五连舞",
        stamina_cost: 36,
        fp_cost: 30,
        moves: &[mv(3009, "角战士五连乱斩", 1.43, 3.18, 3.32, 3.52, 4.30, 1.40, 1.08, 1.46, true, 1.85, true, 51)],
    },
];

// ── 38. 黑骑士（c5840 · 精英 · DLC） ─────────────────────────────────────────
pub const BLACK_KNIGHT_LIGHT: &[MoveSpec] = &[
    mv(3005, "黑铁快锤 I", 0.90, 1.06, 1.16, 1.30, 1.92, 1.38, 1.06, 1.48, false, 0.70, true, 1),
    mv(3000, "重锤横挥 II", 1.00, 1.16, 1.26, 1.40, 2.04, 1.38, 1.06, 1.48, false, 0.78, true, 2),
    mv(3001, "黑骑反手砸 III", 1.00, 1.16, 1.28, 1.42, 2.08, 1.38, 1.05, 1.46, true, 0.80, true, 3),
];
pub const BLACK_KNIGHT_RIGHT: &[MoveSpec] = &[
    mv(3002, "盾压横扫 I", 1.23, 1.46, 1.58, 1.74, 2.38, 1.38, 1.05, 1.46, true, 0.95, true, 6),
    mv(3010, "黑骑双连破 II", 1.00, 1.64, 1.76, 1.92, 2.58, 1.38, 1.06, 1.46, true, 0.98, true, 7),
];
pub const BLACK_KNIGHT_HEAVY: &[MoveSpec] = &[
    mv(3006, "圣锤裂地 I", 1.40, 1.56, 1.68, 1.84, 2.52, 1.38, 1.05, 1.46, true, 1.05, true, 11),
    mv(3007, "黑铁粉碎击 II", 1.40, 1.66, 1.78, 1.95, 2.62, 1.38, 1.05, 1.46, true, 1.08, true, 12),
];
pub const BLACK_KNIGHT_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "坩埚圣舌",
        stamina_cost: 22,
        fp_cost: 16,
        moves: &[mv(3008, "黑骑士圣击波", 1.10, 1.28, 1.40, 1.56, 2.25, 1.38, 1.06, 1.48, true, 0.86, true, 21)],
    },
    SkillSlot {
        short_name: "圣焰震锤",
        stamina_cost: 26,
        fp_cost: 20,
        moves: &[mv(3003, "黑骑士圣焰震锤", 1.50, 1.66, 1.78, 1.96, 2.68, 1.38, 1.06, 1.46, true, 1.12, true, 31)],
    },
    SkillSlot {
        short_name: "黄金重砸",
        stamina_cost: 30,
        fp_cost: 24,
        moves: &[mv(3004, "黄金圣锤重砸", 2.20, 2.34, 2.48, 2.66, 3.40, 1.42, 1.06, 1.46, true, 1.55, true, 41)],
    },
    SkillSlot {
        short_name: "坩埚百相尾",
        stamina_cost: 34,
        fp_cost: 28,
        moves: &[mv(3015, "黑骑士坩埚神通", 2.33, 2.68, 2.82, 3.00, 3.72, 1.44, 1.05, 1.46, true, 1.68, false, 51)],
    },
];

// ── 39. 诺克斯剑士（c3300 · 精英） ───────────────────────────────────────────
pub const NOX_SWORDSTRESS_LIGHT: &[MoveSpec] = &[
    mv(3013, "流银快斩 I", 0.57, 0.70, 0.80, 0.94, 1.50, 1.38, 1.08, 1.50, false, 0.44, true, 1),
    mv(3021, "流银二连挑 II", 0.63, 0.90, 1.00, 1.14, 1.72, 1.38, 1.08, 1.48, false, 0.54, true, 2),
    mv(3001, "银剑顺斩 III", 0.77, 0.94, 1.04, 1.18, 1.80, 1.38, 1.06, 1.48, false, 0.62, true, 3),
];
pub const NOX_SWORDSTRESS_RIGHT: &[MoveSpec] = &[
    mv(3022, "流银长鞭 I", 0.93, 1.06, 1.16, 1.32, 1.95, 1.38, 1.06, 1.48, false, 0.72, true, 6),
    mv(3012, "旋身流银连鞭 II", 0.87, 1.76, 1.88, 2.04, 2.70, 1.38, 1.08, 1.46, true, 0.95, true, 7),
];
pub const NOX_SWORDSTRESS_HEAVY: &[MoveSpec] = &[
    mv(3000, "流体剑重抽 I", 1.03, 1.18, 1.28, 1.44, 2.08, 1.38, 1.06, 1.46, true, 0.80, true, 11),
    mv(3002, "银刃双连裂扫 II", 1.20, 1.36, 1.48, 1.64, 2.30, 1.38, 1.06, 1.46, true, 0.92, true, 12),
];
pub const NOX_SWORDSTRESS_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "黑夜烟雾",
        stamina_cost: 20,
        fp_cost: 14,
        moves: &[mv(3030, "黑夜女巫侵蚀雾", 1.33, 1.62, 1.74, 1.90, 2.52, 1.38, 1.05, 1.48, true, 0.95, false, 21)],
    },
    SkillSlot {
        short_name: "流银疾鞭",
        stamina_cost: 24,
        fp_cost: 18,
        moves: &[mv(3020, "流银剑三连鞭扫", 0.53, 1.66, 1.78, 1.94, 2.62, 1.38, 1.08, 1.48, true, 0.88, true, 31)],
    },
    SkillSlot {
        short_name: "银瀑四连",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3004, "诺克斯流银四连", 1.20, 2.16, 2.28, 2.45, 3.15, 1.38, 1.08, 1.46, true, 1.25, true, 41)],
    },
    SkillSlot {
        short_name: "流银狂舞",
        stamina_cost: 34,
        fp_cost: 28,
        moves: &[mv(3011, "流银剑六连狂舞", 0.67, 2.74, 2.88, 3.06, 3.78, 1.38, 1.10, 1.46, true, 1.55, true, 51)],
    },
];

// ── 40. 火焰习武修士（c3900 · 精英） ─────────────────────────────────────────
pub const FIRE_MONK_LIGHT: &[MoveSpec] = &[
    mv(3000, "炎锤快挥 I", 0.90, 1.04, 1.14, 1.28, 1.88, 1.38, 1.06, 1.48, false, 0.70, true, 1),
    mv(3001, "烈火反扫 II", 0.90, 1.04, 1.14, 1.28, 1.90, 1.38, 1.06, 1.48, false, 0.70, true, 2),
    mv(3004, "修士二连击 III", 0.73, 1.82, 1.94, 2.10, 2.72, 1.36, 1.06, 1.46, true, 0.92, true, 3),
];
pub const FIRE_MONK_RIGHT: &[MoveSpec] = &[
    mv(3009, "焰锤斜敲 I", 1.00, 1.14, 1.24, 1.40, 2.00, 1.38, 1.05, 1.48, false, 0.76, true, 6),
    mv(3008, "烈焰二连重扫 II", 1.23, 2.36, 2.48, 2.65, 3.30, 1.36, 1.06, 1.46, true, 1.15, true, 7),
];
pub const FIRE_MONK_HEAVY: &[MoveSpec] = &[
    mv(3006, "旋炎重击 I", 1.23, 1.44, 1.56, 1.72, 2.35, 1.36, 1.05, 1.46, true, 0.95, true, 11),
    mv(3002, "炎锤震地 II", 1.60, 1.74, 1.86, 2.02, 2.68, 1.38, 1.05, 1.46, true, 1.20, true, 12),
];
pub const FIRE_MONK_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "投掷火焰",
        stamina_cost: 20,
        fp_cost: 14,
        moves: &[mv(3014, "巨人火焰弹", 1.33, 1.62, 1.74, 1.90, 2.55, 1.36, 1.05, 1.48, true, 0.95, false, 21)],
    },
    SkillSlot {
        short_name: "焰流劈斩",
        stamina_cost: 24,
        fp_cost: 18,
        moves: &[mv(3012, "烈火波浪斩", 1.50, 1.64, 1.76, 1.92, 2.58, 1.38, 1.06, 1.46, true, 1.12, true, 31)],
    },
    SkillSlot {
        short_name: "火焰爆锤",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3003, "火焰震地爆锤", 1.93, 2.08, 2.20, 2.38, 3.08, 1.40, 1.06, 1.46, true, 1.40, true, 41)],
    },
    SkillSlot {
        short_name: "烈焰奔腾",
        stamina_cost: 32,
        fp_cost: 26,
        moves: &[mv(3013, "火焰修士火柱冲击", 1.97, 2.12, 2.24, 2.42, 3.12, 1.40, 1.06, 1.46, true, 1.45, true, 51)],
    },
];

// ── 41. 法姆·亚兹拉兽人（c3970 · 精英） ──────────────────────────────────────
pub const BEASTMAN_AZULA_LIGHT: &[MoveSpec] = &[
    mv(3011, "兽刃快劈 I", 0.53, 0.72, 0.82, 0.96, 1.55, 1.38, 1.08, 1.50, false, 0.44, true, 1),
    mv(3002, "曲刀横撕 II", 0.63, 0.80, 0.90, 1.04, 1.65, 1.38, 1.08, 1.48, false, 0.50, true, 2),
    mv(3005, "狂兽旋斩 III", 0.77, 0.92, 1.02, 1.16, 1.80, 1.38, 1.06, 1.48, true, 0.62, true, 3),
];
pub const BEASTMAN_AZULA_RIGHT: &[MoveSpec] = &[
    mv(3000, "大曲刀斜劈 I", 1.07, 1.20, 1.30, 1.46, 2.08, 1.38, 1.06, 1.48, false, 0.80, true, 6),
    mv(3012, "狂兽双连斩 II", 0.73, 1.64, 1.76, 1.92, 2.55, 1.38, 1.08, 1.46, true, 0.88, true, 7),
];
pub const BEASTMAN_AZULA_HEAVY: &[MoveSpec] = &[
    mv(3003, "亚兹拉重斩 I", 1.30, 1.44, 1.56, 1.72, 2.38, 1.38, 1.05, 1.46, true, 0.96, true, 11),
    mv(3006, "裂地狂劈 II", 1.97, 2.12, 2.24, 2.42, 3.12, 1.42, 1.06, 1.46, true, 1.42, true, 12),
];
pub const BEASTMAN_AZULA_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "雷电投刃",
        stamina_cost: 20,
        fp_cost: 14,
        moves: &[mv(3017, "亚兹拉迅捷投刃", 0.60, 0.88, 0.98, 1.12, 1.72, 1.36, 1.06, 1.48, true, 0.52, false, 21)],
    },
    SkillSlot {
        short_name: "赤雷飞刀",
        stamina_cost: 24,
        fp_cost: 18,
        moves: &[mv(3015, "古龙雷电飞刃", 1.67, 1.92, 2.04, 2.20, 2.80, 1.40, 1.05, 1.48, true, 1.20, false, 31)],
    },
    SkillSlot {
        short_name: "暴雷双掷",
        stamina_cost: 28,
        fp_cost: 22,
        moves: &[mv(3021, "赤雷狂兽双掷", 1.17, 1.50, 1.62, 1.78, 2.48, 1.38, 1.06, 1.48, true, 0.92, false, 41)],
    },
    SkillSlot {
        short_name: "狂兽十连斩",
        stamina_cost: 34,
        fp_cost: 28,
        moves: &[mv(3004, "法姆狂兽十连乱斩", 1.40, 2.65, 2.78, 2.96, 3.72, 1.40, 1.10, 1.46, true, 1.65, true, 51)],
    },
];

// ── 42. 黑夜骑兵（c3150 · 精英） ─────────────────────────────────────────────
pub const NIGHTS_CAVALRY_LIGHT: &[MoveSpec] = &[
    mv(3003, "黑铁快扫 I", 1.00, 1.16, 1.26, 1.40, 2.02, 1.40, 1.06, 1.48, false, 0.78, true, 1),
    mv(3001, "夜刃横劈 II", 1.13, 1.26, 1.38, 1.52, 2.15, 1.40, 1.06, 1.48, false, 0.86, true, 2),
    mv(3008, "黑骑反挑 III", 1.13, 1.28, 1.40, 1.55, 2.18, 1.40, 1.06, 1.46, true, 0.88, true, 3),
];
pub const NIGHTS_CAVALRY_RIGHT: &[MoveSpec] = &[
    mv(3010, "暗夜冲斩 I", 0.93, 1.10, 1.22, 1.38, 2.02, 1.40, 1.06, 1.48, false, 0.74, true, 6),
    mv(3007, "黑夜双连劈 II", 1.60, 1.80, 1.92, 2.10, 2.80, 1.42, 1.06, 1.46, true, 1.22, true, 7),
];
pub const NIGHTS_CAVALRY_HEAVY: &[MoveSpec] = &[
    mv(3004, "黑铁重砸 I", 1.50, 1.68, 1.80, 1.96, 2.68, 1.40, 1.05, 1.46, true, 1.14, true, 11),
    mv(3005, "破阵大劈 II", 1.97, 2.16, 2.28, 2.46, 3.18, 1.42, 1.05, 1.46, true, 1.45, true, 12),
];
pub const NIGHTS_CAVALRY_SKILLS: [SkillSlot; 4] = [
    SkillSlot {
        short_name: "暗影疾刺",
        stamina_cost: 22,
        fp_cost: 16,
        moves: &[mv(3011, "黑夜骑兵疾刺", 1.17, 1.50, 1.62, 1.78, 2.48, 1.40, 1.06, 1.48, true, 0.95, true, 21)],
    },
    SkillSlot {
        short_name: "黑夜冲击",
        stamina_cost: 26,
        fp_cost: 20,
        moves: &[mv(3000, "黑夜双连冲斩", 1.33, 2.58, 2.70, 2.88, 3.60, 1.40, 1.08, 1.46, true, 1.45, true, 31)],
    },
    SkillSlot {
        short_name: "夜刃连斩",
        stamina_cost: 30,
        fp_cost: 24,
        moves: &[mv(3009, "黑夜骑兵三连斩", 0.80, 2.70, 2.82, 3.00, 3.72, 1.38, 1.08, 1.46, true, 1.55, true, 41)],
    },
    SkillSlot {
        short_name: "暗潮践踏",
        stamina_cost: 34,
        fp_cost: 28,
        moves: &[mv(3006, "黑夜骑兵暗潮重斩", 1.97, 2.24, 2.38, 2.56, 3.30, 1.42, 1.06, 1.46, true, 1.48, true, 51)],
    },
];
