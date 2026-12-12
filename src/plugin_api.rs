//! 爬塔插件扩展模型（v1）：定义玩法扩展 Mod、自定义余烬、自定义职业、Boss 词条、
//! 自定义事件房、商店货位以及存档侧扩展状态（`RunExtensions`）。
//! 保持纯数据结构与校验逻辑，便于单元测试与跨平台编译；实际 C ABI 导出见 `native/src/plugin_host.rs`。
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use crate::{Class, RuleResult};

pub const API_VERSION: u32 = 1;
pub const MAX_CUSTOM_EMBERS: usize = 128;
pub const MAX_CUSTOM_STATE_ENTRIES: usize = 128;
pub const MAX_CUSTOM_STATE_VALUE_BYTES: usize = 512;

/// 插件作用域：决定联机握手时是否要求全队一致
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum ModScope {
    /// 纯客户端插件（如画面/HUD/帧率）：联机时只提示队友，不拦截组队
    ClientOnly = 0,
    /// 玩法扩展插件（新职业、新余烬、新词条、战斗机制等）：联机时要求全队版本一致
    Gameplay = 1,
}

impl ModScope {
    pub fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::ClientOnly),
            1 => Some(Self::Gameplay),
            _ => None,
        }
    }
}

/// 校验插件 ID / 命名空间标识符（如 `author.my_mod` 或 `author.my_mod:ember_name`）
pub fn valid_id(id: &str) -> bool {
    (2..=64).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-' | b':'))
        && !id.starts_with(['.', '_', '-', ':'])
        && !id.ends_with(['.', '_', '-', ':'])
}

pub fn valid_version(version: &str) -> bool {
    (1..=24).contains(&version.len())
        && version.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+' | b'_'))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModDescriptor {
    pub id: String,
    pub version: String,
    pub name: String,
    pub author: String,
    pub scope: ModScope,
}

impl ModDescriptor {
    pub fn validate(&self) -> RuleResult<()> {
        if !valid_id(&self.id) || self.id.contains(':') {
            return Err(format!("无效的插件 ID：{}", self.id));
        }
        if !valid_version(&self.version) {
            return Err(format!("无效的插件版本号：{}", self.version));
        }
        if self.name.trim().is_empty() || self.name.chars().count() > 64 {
            return Err("插件名称为空或过长".into());
        }
        if self.author.chars().count() > 64 {
            return Err("插件作者名过长".into());
        }
        Ok(())
    }

    /// 联机握手用的稳定标识：`id@version`
    pub fn compat_key(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomEmberDef {
    pub id: String,
    pub name: String,
    pub effect: String,
    /// 2 = 史诗，3 = 传说
    pub quality: u8,
    /// 奖励池权重（0 表示不进随机池，只能由插件主动发放）
    pub weight: u16,
    /// 允许抽取的职业位掩码（按 `Class::PLAYABLE` 顺序，0xFF 表示全职业）
    pub class_mask: u8,
}

impl CustomEmberDef {
    pub fn validate(&self) -> RuleResult<()> {
        if !valid_id(&self.id) || !self.id.contains(':') {
            return Err(format!("自定义余烬 ID 必须为 mod_id:name 格式：{}", self.id));
        }
        if self.name.trim().is_empty() || self.name.chars().count() > 48 {
            return Err("自定义余烬名称无效".into());
        }
        if self.effect.trim().is_empty() || self.effect.chars().count() > 300 {
            return Err("自定义余烬说明无效".into());
        }
        if !matches!(self.quality, 2 | 3) {
            return Err("自定义余烬品质只支持 2（史诗）或 3（传说）".into());
        }
        Ok(())
    }

    pub fn allowed_for(&self, class: Class) -> bool {
        if self.class_mask == 0xFF {
            return true;
        }
        Class::PLAYABLE
            .iter()
            .position(|c| *c == class)
            .is_some_and(|i| (self.class_mask & (1u8 << i)) != 0)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassRules {
    pub flags: u32,
    pub weapons: [u32; 6],
    pub ammo: [u32; 4],
    pub ammo_count: [u32; 4],
    pub armor: [u32; 4],
    pub spells: [u32; 2],
}

impl ClassRules {
    pub const REPLACE_KIT: u32 = 1;
    pub const DISABLE_BASE_PASSIVE: u32 = 2;
    pub const NO_TALISMAN: u32 = 4;
    pub fn replaces_kit(&self) -> bool { self.flags & Self::REPLACE_KIT != 0 }
    pub fn valid(&self) -> bool {
        if self.flags & !(Self::REPLACE_KIT|Self::DISABLE_BASE_PASSIVE|Self::NO_TALISMAN) != 0 { return false; }
        let ids = self.weapons.iter().chain(&self.ammo).chain(&self.armor).chain(&self.spells);
        if ids.clone().any(|&id| id > 0x0fff_ffff || (!self.replaces_kit() && id != 0)) { return false; }
        if self.spells[0] == 0 && self.spells[1] != 0 { return false; }
        for slots in [&self.weapons[..], &self.ammo[..], &self.spells[..]] {
            if slots.iter().enumerate().any(|(i,id)| *id!=0 && slots[..i].contains(id)) { return false; }
        }
        self.ammo.iter().zip(self.ammo_count).all(|(&id,n)| if id == 0 { n == 0 } else { (1..=99).contains(&n) })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomClassDef {
    pub id: String,
    pub name: String,
    pub role: String,
    pub passive_name: String,
    pub passive_desc: String,
    /// 复用的基础原版出身职业（决定基础属性与武器池偏好）
    pub base_class: Class,
    /// 开局额外发放的物品：(tagged_item_id, quantity, ash_of_war_or_neg1)
    pub starting_items: Vec<(i32, i32, i32)>,
    /// 开局护符编号（0 表示沿用 base_class 默认护符）
    pub starting_talisman: u32,
    #[serde(default)]
    pub rules: ClassRules,
}

impl CustomClassDef {
    pub fn validate(&self) -> RuleResult<()> {
        if !valid_id(&self.id) || !self.id.contains(':') {
            return Err(format!("自定义职业 ID 必须为 mod_id:name 格式：{}", self.id));
        }
        if self.name.trim().is_empty() || self.name.chars().count() > 32 {
            return Err("自定义职业名称无效".into());
        }
        if self.starting_items.len() > 16 {
            return Err("自定义职业开局物品不能超过 16 项".into());
        }
        if !self.rules.valid() {return Err("自定义职业起手配置无效".into());}
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomBossAffixDef {
    pub id: String,
    pub title: String,
    pub desc: String,
    pub weight: u16,
    pub hp_rate: f32,
    pub atk_rate: f32,
    pub damage_cut_rate: f32,
}

impl CustomBossAffixDef {
    pub fn validate(&self) -> RuleResult<()> {
        if !valid_id(&self.id) || !self.id.contains(':') {
            return Err(format!("自定义 Boss 词条 ID 必须为 mod_id:name 格式：{}", self.id));
        }
        if self.title.trim().is_empty() || self.title.chars().count() > 32 {
            return Err("自定义 Boss 词条标题无效".into());
        }
        if !self.hp_rate.is_finite() || !(0.1..=10.0).contains(&self.hp_rate) {
            return Err("自定义 Boss 词条血量倍率超出安全范围 (0.1..=10.0)".into());
        }
        if !self.atk_rate.is_finite() || !(0.1..=5.0).contains(&self.atk_rate) {
            return Err("自定义 Boss 词条攻击倍率超出安全范围 (0.1..=5.0)".into());
        }
        if !self.damage_cut_rate.is_finite() || !(0.05..=2.0).contains(&self.damage_cut_rate) {
            return Err("自定义 Boss 词条承伤倍率超出安全范围 (0.05..=2.0)".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomEventDef {
    pub id: String,
    pub title: String,
    pub desc: String,
    pub weight: u16,
    pub min_act: u8,
}

impl CustomEventDef {
    pub fn validate(&self) -> RuleResult<()> {
        if !valid_id(&self.id) || !self.id.contains(':') {
            return Err(format!("自定义事件 ID 必须为 mod_id:name 格式：{}", self.id));
        }
        if self.title.trim().is_empty() || self.title.chars().count() > 48 {
            return Err("自定义事件标题无效".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomShopItemDef {
    pub id: String,
    /// 0=Weapon, 1=Armor, 2=Talisman, 3=Goods, 4=AshOfWar
    pub item_kind: u8,
    pub item_id: i32,
    pub price: i32,
    pub quantity: i16,
    pub weight: u16,
}

impl CustomShopItemDef {
    pub fn validate(&self) -> RuleResult<()> {
        if !valid_id(&self.id) || !self.id.contains(':') {
            return Err(format!("自定义商店货位 ID 必须为 mod_id:name 格式：{}", self.id));
        }
        if self.item_kind > 4 || self.item_id <= 0 || self.price < 0 || self.quantity <= 0 {
            return Err("自定义商店货位参数无效".into());
        }
        Ok(())
    }
}

/// 挂在 `Run` 上的扩展存档槽：无扩展时完全省略序列化，100% 兼容旧档与原版局
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunExtensions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_class: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disable_base_passive: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_embers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_boss_affixes: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub custom_state: BTreeMap<String, String>,
}

impl RunExtensions {
    pub fn is_empty(&self) -> bool {
        self.custom_class.is_none()
            && !self.disable_base_passive
            && self.custom_embers.is_empty()
            && self.custom_boss_affixes.is_empty()
            && self.custom_state.is_empty()
    }

    pub fn grant_ember(&mut self, id: impl Into<String>) -> RuleResult<bool> {
        let id = id.into();
        if !valid_id(&id) || !id.contains(':') {
            return Err(format!("无效的扩展余烬 ID：{id}"));
        }
        if self.custom_embers.contains(&id) {
            return Ok(false);
        }
        if self.custom_embers.len() >= MAX_CUSTOM_EMBERS {
            return Err("扩展余烬数量已达上限".into());
        }
        self.custom_embers.push(id);
        Ok(true)
    }

    pub fn has_ember(&self, id: &str) -> bool {
        self.custom_embers.iter().any(|e| e == id)
    }

    pub fn set_state(&mut self, key: impl Into<String>, value: impl Into<String>) -> RuleResult<()> {
        let key = key.into();
        let value = value.into();
        if !valid_id(&key) || !key.contains(':') {
            return Err(format!("无效的扩展状态键：{key}"));
        }
        if value.len() > MAX_CUSTOM_STATE_VALUE_BYTES {
            return Err("扩展状态值超出长度上限".into());
        }
        if !self.custom_state.contains_key(&key) && self.custom_state.len() >= MAX_CUSTOM_STATE_ENTRIES {
            return Err("扩展状态条目已达上限".into());
        }
        self.custom_state.insert(key, value);
        Ok(())
    }

    pub fn validate(&self) -> RuleResult<()> {
        if self.disable_base_passive && self.custom_class.is_none() {
            return Err("缺少自定义职业 ID".into());
        }
        if let Some(c) = &self.custom_class
            && (!valid_id(c) || !c.contains(':'))
        {
            return Err(format!("存档中的自定义职业 ID 无效：{c}"));
        }
        if self.custom_embers.len() > MAX_CUSTOM_EMBERS
            || self.custom_embers.iter().any(|e| !valid_id(e) || !e.contains(':'))
        {
            return Err("存档中的扩展余烬列表无效".into());
        }
        if self.custom_boss_affixes.len() > 32
            || self.custom_boss_affixes.iter().any(|a| !valid_id(a) || !a.contains(':'))
        {
            return Err("存档中的扩展 Boss 词条无效".into());
        }
        if self.custom_state.len() > MAX_CUSTOM_STATE_ENTRIES
            || self.custom_state.iter().any(|(k, v)| !valid_id(k) || !k.contains(':') || v.len() > MAX_CUSTOM_STATE_VALUE_BYTES)
        {
            return Err("存档中的扩展状态无效".into());
        }
        Ok(())
    }
}

/// 插件图片（`register_image`）：RGBA8、行优先、无行间填充。只用于爬塔自己画的界面（奖励卡、构筑面板、职业卡）。
pub const IMAGE_MAX_SIDE: u32 = 2048;
/// 所有插件合计最多注册的图片张数
pub const IMAGE_MAX_COUNT: usize = 256;
/// 所有插件合计的像素数据上限（64 MiB，足够几十张 1024² 的立绘）
pub const IMAGE_BUDGET_BYTES: usize = 64 * 1024 * 1024;

/// `id` 是否属于插件 `owner`（`owner:xxx`）：插件只能注册、引用自己命名空间下的图片，只能给自己的余烬、职业设美术
pub fn owned_by(owner: &str, id: &str) -> bool {
    id.split_once(':').is_some_and(|(prefix, rest)| prefix == owner && !rest.is_empty())
}

/// 校验一张插件图片；`used_count` / `used_bytes` 是已注册图片的合计
pub fn validate_image(owner: &str, name: &str, width: u32, height: u32, used_count: usize, used_bytes: usize) -> RuleResult<usize> {
    if !valid_id(name) || !owned_by(owner, name) {
        return Err(format!("插件图片名必须为 {owner}:name 格式：{name}"));
    }
    if width == 0 || height == 0 || width > IMAGE_MAX_SIDE || height > IMAGE_MAX_SIDE {
        return Err(format!("插件图片尺寸必须在 1～{IMAGE_MAX_SIDE} 之间：{width}×{height}"));
    }
    let bytes = width as usize * height as usize * 4;
    if used_count >= IMAGE_MAX_COUNT {
        return Err(format!("插件图片已达上限 {IMAGE_MAX_COUNT} 张"));
    }
    if used_bytes + bytes > IMAGE_BUDGET_BYTES {
        return Err("插件图片总大小超过 64 MiB".into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_class_rules_round_trip_without_changing_legacy_runs() {
        let mut run=crate::Run::new(123,Class::Confessor);
        assert!(run.has_class_passive(Class::Confessor));
        assert!(!run.encode().unwrap().contains("disable_base_passive"));
        run.extensions.custom_class=Some("demo.mod:spirit".into());
        run.extensions.disable_base_passive=true;
        run.extensions.set_state("demo.mod:charges","3").unwrap();
        run.align_party_start(456).unwrap();
        let restored=crate::Run::decode(&run.encode().unwrap()).unwrap();
        assert!(!restored.has_class_passive(Class::Confessor));
        assert!(restored.summoner());
        assert_eq!(restored.extensions,run.extensions);
    }

    #[test]
    fn class_rules_reject_invalid_slot_data() {
        let mut rules=ClassRules::default();
        assert!(rules.valid());
        rules.weapons[1]=1030000;
        assert!(!rules.valid());
        rules.flags=ClassRules::REPLACE_KIT;
        assert!(rules.valid());
        rules.ammo[0]=50000000;
        assert!(!rules.valid());
        rules.ammo_count[0]=20;
        assert!(rules.valid());
        rules.spells=[0,4000];
        assert!(!rules.valid());
        rules.spells=[4000,0];
        rules.armor[1]=0x10000001;
        assert!(!rules.valid());
    }
    #[test]
    fn plugin_images_stay_in_their_namespace_and_budget() {
        assert!(owned_by("demo.mod", "demo.mod:icon"));
        assert!(!owned_by("demo.mod", "demo.mod:"));
        assert!(!owned_by("demo.mod", "other.mod:icon"));
        assert!(!owned_by("demo.mod", "demo.mod2:icon"));
        assert_eq!(validate_image("demo.mod", "demo.mod:icon", 160, 160, 0, 0), Ok(160 * 160 * 4));
        assert!(validate_image("demo.mod", "other.mod:icon", 160, 160, 0, 0).is_err());
        assert!(validate_image("demo.mod", "demo.mod:Icon", 160, 160, 0, 0).is_err());
        assert!(validate_image("demo.mod", "demo.mod:icon", 0, 160, 0, 0).is_err());
        assert!(validate_image("demo.mod", "demo.mod:icon", IMAGE_MAX_SIDE + 1, 1, 0, 0).is_err());
        assert!(validate_image("demo.mod", "demo.mod:icon", 1, 1, IMAGE_MAX_COUNT, 0).is_err());
        assert!(validate_image("demo.mod", "demo.mod:art", 2048, 2048, 1, IMAGE_BUDGET_BYTES - 2048 * 2048 * 4 + 1).is_err());
        assert!(validate_image("demo.mod", "demo.mod:art", 2048, 2048, 1, IMAGE_BUDGET_BYTES - 2048 * 2048 * 4).is_ok());
    }

    #[test]
    fn descriptors_and_definitions_validate_strictly() {
        let m = ModDescriptor {
            id: "demo.hello_ember".into(),
            version: "1.0.0".into(),
            name: "Hello Ember".into(),
            author: "tamikip".into(),
            scope: ModScope::Gameplay,
        };
        m.validate().unwrap();
        assert_eq!(m.compat_key(), "demo.hello_ember@1.0.0");
        assert!(ModDescriptor { id: "Bad:Id".into(), ..m.clone() }.validate().is_err());

        let ember = CustomEmberDef {
            id: "demo.hello_ember:storm_step".into(),
            name: "风暴步".into(),
            effect: "翻滚后短暂加速".into(),
            quality: 3,
            weight: 100,
            class_mask: 0xFF,
        };
        ember.validate().unwrap();
        assert!(ember.allowed_for(Class::Samurai));
        assert!(CustomEmberDef { quality: 1, ..ember.clone() }.validate().is_err());

        let affix = CustomBossAffixDef {
            id: "demo.hello_ember:arcane".into(),
            title: "奥术的".into(),
            desc: "血量 +20%".into(),
            weight: 50,
            hp_rate: 1.2,
            atk_rate: 1.1,
            damage_cut_rate: 1.0,
        };
        affix.validate().unwrap();
        assert!(CustomBossAffixDef { hp_rate: 99.0, ..affix }.validate().is_err());
    }

    #[test]
    fn run_extensions_omit_when_empty_and_round_trip_when_populated() {
        let empty = RunExtensions::default();
        assert!(empty.is_empty());
        let mut ext = RunExtensions::default();
        assert!(ext.grant_ember("demo.mod:spark").unwrap());
        assert!(!ext.grant_ember("demo.mod:spark").unwrap());
        ext.set_state("demo.mod:stacks", "7").unwrap();
        ext.custom_class = Some("demo.mod:spellblade".into());
        ext.validate().unwrap();
        let json = serde_json::to_string(&ext).unwrap();
        let decoded: RunExtensions = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, ext);
        assert!(decoded.has_ember("demo.mod:spark"));
    }
}
