use eldenring::cs::{EquipParamWeapon, PlayerGameData, SoloParamRepository};
use erdtree_tower::{affixes, weapon_rolls::{self, WeaponPrefix}};
use fromsoftware_shared::FromStatic;
use hudhook::imgui::Ui;
use std::sync::LazyLock;

#[derive(Default, Clone)]
pub struct Request {
    id: u32,
    prefix: Option<WeaponPrefix>,
    effects: Vec<u32>,
    level: i32,
}

fn level_max(id: u32) -> Result<i32, String> {
    let params = unsafe { SoloParamRepository::instance() }.map_err(|_| "武器参数未就绪")?;
    let row = params.get::<EquipParamWeapon>(id).ok_or("未找到武器参数")?;
    Ok(if row.origin_equip_wep1() < 0 { 0 } else { crate::smith::level_max(params,row.reinforce_type_id()) })
}

impl Request {
    pub fn grant(self, data: &mut PlayerGameData) -> Result<String,String> {
        let item = affixes::lookup(self.id).ok_or("未知品质武器")?;
        if !(0..=level_max(self.id)?).contains(&self.level) {return Err("强化等级超出上限".into());}
        let entropy = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
        let key = weapon_rolls::debug_identity(self.id,self.prefix,&self.effects,entropy)
            .ok_or("未匹配到指定词条，请重试或更换组合")?;
        let roll = weapon_rolls::instance(key.0,key.1,self.id).ok_or("武器词条不可用")?;
        crate::card_affixes::grant(data,self.id,Some(key),|data|
            crate::items::give_at_level(data,self.id,-1,Some(self.level as u8)))?;
        let name = roll.prefix.and_then(|p|weapon_rolls::replace_name_prefix(item.name,p.name(0)))
            .unwrap_or_else(||item.name.to_owned());
        Ok(format!("已获得 {name} +{}",self.level))
    }
}

fn label(effect:u32) -> Option<&'static str> {
    if effect>=9875100 {
        crate::instance_description::SPECIAL.get((effect-9875100) as usize)?.first().copied()
    } else {
        crate::reward_ui::TALISMAN_EFFECT_TEXT.get(&(effect as i32)).copied()
    }
}

struct Weapon {
    base: u32,
    name: String,
    tiers: [Vec<u32>;4],
}

static WEAPONS: LazyLock<Vec<Weapon>> = LazyLock::new(|| {
    let mut weapons=std::collections::BTreeMap::new();
    for item in affixes::CATALOG.iter() {
        let Some(spec)=weapon_rolls::weapon_spec(item.id) else {continue;};
        let weapon=weapons.entry(spec.base_id).or_insert_with(||Weapon {
            base:spec.base_id,
            name:format!("{}  ·  {}",item.name.rsplit('·').next().unwrap_or(item.name).trim(),spec.base_id),
            tiers:Default::default(),
        });
        weapon.tiers[spec.tier as usize].push(item.id);
    }
    weapons.into_values().collect()
});

#[derive(Default)]
pub(super) struct Editor {
    enabled: bool,
    query: String,
    base: u32,
    tier: usize,
    profile: usize,
    request: Request,
}

impl Editor {
    pub(super) fn draw(&mut self, ui:&Ui) -> bool {
        ui.checkbox("自定义武器",&mut self.enabled);
        if !self.enabled {return false;}
        ui.set_next_item_width(-1.0);
        ui.input_text("##weapon-search",&mut self.query).hint("搜索武器名称或编号").build();
        super::ime_here(ui);
        let matches:Vec<_>=WEAPONS.iter().filter(|w|w.name.contains(self.query.trim())).collect();
        if matches.is_empty() {ui.text_disabled("没有匹配的品质武器");return true;}
        let mut index=matches.iter().position(|w|w.base==self.base).unwrap_or(0);
        let names:Vec<_>=matches.iter().map(|w|w.name.as_str()).collect();
        ui.combo_simple_string("武器",&mut index,&names);
        self.base=matches[index].base;
        ui.combo_simple_string("品质",&mut self.tier,&["普通","稀有","史诗","传说"]);
        let variants=&matches[index].tiers[self.tier];
        if variants.is_empty() {ui.text_disabled("该品质不可用");return true;}
        self.profile=self.profile.min(variants.len()-1);
        if variants.len()>1 {
            let labels:Vec<_>=variants.iter().map(|&id|format!("{}  {}",id,weapon_rolls::body_lines(id,0).join(" "))).collect();
            ui.combo_simple_string("版本",&mut self.profile,&labels);
        }
        let id=variants[self.profile];
        let spec=weapon_rolls::weapon_spec(id).unwrap();
        let prefixes=WeaponPrefix::pool_for(spec.family,spec.tier);
        let pool=weapon_rolls::instance_pool(id).unwrap();
        let req=&mut self.request;
        if req.id!=id {
            req.id=id;
            req.prefix=req.prefix.filter(|p|prefixes.contains(p));
            req.effects.clear();
        }
        let mut selected=req.prefix.and_then(|p|prefixes.iter().position(|v|*v==p)).map_or(0,|i|i+1);
        let options:Vec<_>=std::iter::once("随机").chain(prefixes.iter().map(|p|p.name(0))).collect();
        ui.combo_simple_string("主词条",&mut selected,&options);
        req.prefix=selected.checked_sub(1).map(|i|prefixes[i]);
        if let Some(text)=req.prefix.and_then(|p|crate::instance_description::weapon_prefix_text(p,spec.tier,0)) {
            ui.text_wrapped(text);
        }
        let Ok(max)=level_max(id) else {ui.text_disabled("武器参数未就绪");return true;};
        ui.input_int(format!("强化等级  0–{max}"),&mut req.level).build();
        req.level=req.level.clamp(0,max);
        ui.text(format!("副词条  {}/{}   ·   空位随机补齐",req.effects.len(),spec.slots));
        if ui.button("获得武器") {super::send(super::Command::Weapon(req.clone()));}
        ui.same_line();
        if ui.button("重置词条") {req.effects.clear();req.prefix=None;}
        ui.separator();
        for e in pool {
            let Some(text)=label(e) else {continue;};
            let mut checked=req.effects.contains(&e);
            let _guard=ui.begin_disabled(!checked && req.effects.len()>=spec.slots);
            if ui.checkbox(format!("{text}##effect-{e}"),&mut checked) {
                if checked {req.effects.push(e);} else {req.effects.retain(|v|*v!=e);}
            }
        }
        true
    }
}

#[test]
fn debug_catalog_has_named_choices_for_every_weapon() {
    assert!(!WEAPONS.is_empty());
    for item in affixes::CATALOG.iter() {
        let Some(spec)=weapon_rolls::weapon_spec(item.id) else {continue;};
        assert!(WEAPONS.iter().any(|w|w.base==spec.base_id && w.tiers[spec.tier as usize].contains(&item.id)));
        for e in weapon_rolls::instance_pool(item.id).unwrap() {
            assert!(label(e).is_some(),"{e}");
        }
    }
}
