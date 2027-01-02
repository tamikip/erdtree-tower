use std::{collections::HashMap,path::{Path,PathBuf},sync::LazyLock,time::{Duration,Instant}};
use erdtree_tower::{Reward,Run,Phase};
use hudhook::{RenderContext,imgui::{Ui,Io,Key,Condition,StyleColor,StyleVar,ImColor32,TextureId}};
use crate::runtime::{self,Action,View};

#[derive(Clone)]
struct Detail {icon:u32,name:String,info:String,caption:String,stats:String,skill:String}
static RARITIES:LazyLock<HashMap<u32,u8>>=LazyLock::new(||erdtree_tower::rewards::IMPORTED.iter().map(|&id|(id,0)).chain(erdtree_tower::spell_affixes::VARIANTS.iter().map(|v|(v.base,0))).chain(erdtree_tower::assets::scene_text("reward-rarities.tsv",include_str!("../../scene-assets/reward-rarities.tsv")).lines().chain(erdtree_tower::assets::scene_text("affix-rarities.tsv",include_str!("../../scene-assets/affix-rarities.tsv")).lines()).chain(erdtree_tower::assets::scene_text("affix-v2-rarities.tsv",include_str!("../../scene-assets/affix-v2-rarities.tsv")).lines()).chain(erdtree_tower::assets::scene_text("talisman-rarities.tsv",include_str!("../../scene-assets/talisman-rarities.tsv")).lines()).filter(|l|!l.trim().is_empty()).map(|line| {
    let (id,rarity)=line.split_once('\t').unwrap();(id.parse().unwrap(),rarity.parse().unwrap())
})).chain(erdtree_tower::assets::scene_text("spell-affix-rarities.tsv",include_str!("../../scene-assets/spell-affix-rarities.tsv")).lines().chain(erdtree_tower::assets::scene_text("talisman-passive-rarities.tsv",include_str!("../../scene-assets/talisman-passive-rarities.tsv")).lines()).filter(|l|!l.trim().is_empty()).map(|line|{let(id,tier)=line.split_once('\t').unwrap();(id.parse().unwrap(),tier.parse().unwrap())})).chain(std::iter::once((0x40000000|super::smith::VOUCHER,0))).collect());
pub fn item_quality(id:u32)->u8 {
    if super::terra_legendary::legendary(id)||erdtree_tower::talisman_passives::is_jewel(id){return 3;}
    if let Some((tier,_))=super::spell_affixes::imported_affix(id){return tier.min(3);}
    erdtree_tower::spell_affixes::variant(id).map(|v|v.tier).unwrap_or_else(||RARITIES.get(&erdtree_tower::rewards::spirit_base(id)).copied().unwrap_or(0)).min(3)
}
#[test]
fn equipment_style_ignores_reward_rarity_without_affixes() {
    assert_eq!(item_quality(31230000),1);
    assert_eq!(known_weapon_quality(31230000),None);
    assert_eq!(known_armor_quality(40000),None);
    assert_eq!(known_talisman_quality(1001),None);
    assert_eq!(known_weapon_quality(182810000),Some(1));
    assert_eq!(known_armor_quality(10000000),Some(0));
    assert_eq!(known_talisman_quality(960100),Some(0));
    assert_eq!(known_talisman_quality(1100001),Some(1));
}

pub fn known_weapon_quality(id:u32)->Option<u8> {
    if id>>28==0&&super::terra_legendary::legendary(id){return Some(3);}
    if id>>28!=0 {return None;}
    erdtree_tower::affixes::tier(id)
}
pub fn known_armor_quality(id:u32)->Option<u8> {
    let tagged=0x10000000|(id&0x0fffffff);
    erdtree_tower::affixes::tier(tagged)
}
pub fn known_talisman_quality(id:u32)->Option<u8> {
    let tagged=0x20000000|(id&0x0fffffff);
    if super::terra_legendary::legendary(tagged){return Some(3);}
    erdtree_tower::talismans::tier(tagged)
}
pub(crate) fn rarity_color(tier:usize)->[f32;4] {
    static COLORS:LazyLock<[[f32;4];4]>=LazyLock::new(|| {
        let rows:Vec<_>=include_str!("../../scene-assets/equipment-colors.txt").lines().enumerate().map(|(index,line)| {
            let (id,hex)=line.split_once('|').unwrap();assert_eq!(id.parse::<usize>().unwrap(),index);
            let rgb=u32::from_str_radix(hex,16).unwrap();[(rgb>>16) as f32/255.0,((rgb>>8)&255) as f32/255.0,(rgb&255) as f32/255.0,1.0]
        }).collect();rows.try_into().unwrap()
    });
    COLORS[tier.min(3)]
}
#[test]
fn spell_affix_cards_keep_quality_name_and_original_description_and_icon() {
    let run=Run::new(31,erdtree_tower::Class::Astrologer);
    for v in erdtree_tower::spell_affixes::VARIANTS.iter() {
        assert_eq!(item_quality(v.item.id),v.tier);
        let detail=offer_detail(&run,0,0,&Reward::Item(v.item.id)).unwrap();
        assert_eq!(detail.icon,DETAILS[&v.base].icon);
        assert_eq!(card_summary(&detail),card_summary(&DETAILS[&v.base]));
        assert_eq!(detail.name,v.item.name);
        let translated=erdtree_tower::localization::translate_en(&DETAILS[&v.item.id].info);
        assert!(!translated.chars().any(|c|('\u{4e00}'..='\u{9fff}').contains(&c)),"{translated}");
    }
}
#[test]
fn affixed_equipment_details_and_icons_cover_every_variant() {
    for item in erdtree_tower::affixes::CATALOG.iter() {
        let detail=&DETAILS[&item.id];
        let expected=if item.id>>28==1 {
            erdtree_tower::armor_prefix::for_item(item.id)
                .and_then(|(prefix,_)|erdtree_tower::armor_prefix::replace_name(&item.name,prefix,0))
        }else{None};
        assert_eq!(detail.name,expected.as_deref().unwrap_or(&item.name));assert!(!detail.info.is_empty(),"missing info {} {}",item.id,item.name);
        assert_eq!(item_quality(item.id),erdtree_tower::affixes::tier(item.id).unwrap());
        let base=erdtree_tower::affixes::base(item.id);
        assert_eq!(detail.icon,DETAILS[&base].icon);
    }
}
#[test]
fn custom_spirit_cards_have_details_icons_and_quality_through_39() {
    for item in erdtree_tower::rewards::CATALOG.iter().filter(|i|erdtree_tower::rewards::custom_spirit(i.id)) {
        for level in 0..=39 {
            let id=item.id+level;
            assert_eq!(DETAILS[&id].name,erdtree_tower::rewards::lookup(id).unwrap().name);
            assert_eq!(DETAILS[&id].icon,DETAILS[&item.id].icon);
            assert_eq!(item_quality(id),item_quality(item.id));
        }
    }
}
fn quality(run:&Run,reward:&Reward)->usize {
    if matches!(reward,Reward::MemorySlot){return 1;}
    if let Reward::Ember(ember)=reward {return usize::from(ember.quality());}
    if let Reward::CustomEmber(id)=reward {return usize::from(crate::plugin_host::custom_ember(id).map_or(2,|e|e.quality));}
    if let Reward::PossessForm(id)=reward {return usize::from(erdtree_tower::possess_rewards::lookup(id).map_or(2,|f|f.quality));}
    if matches!(reward,Reward::StarStream|Reward::UpgradeStone){return 2;}
    if let Some(id)=item_id(run,reward) && let Some(roll)=erdtree_tower::spirit_affixes::roll_item(run.spirit_affix_seed(),id) {
        return usize::from(roll.tier);
    }
    item_id(run,reward).map_or(0,item_quality) as usize
}
/// 三选一离场动画的长度（秒），播完才提交领取 / 放弃
const REWARD_OUT:f64=0.45;
/// 0→1 的缓出（三次方）
fn ease(elapsed:f64,start:f64,len:f64)->f32 {let t=((elapsed-start)/len).clamp(0.0,1.0) as f32;1.0-(1.0-t).powi(3)}
/// 带回弹的 0→1（越过一点再回来）
fn back_out(elapsed:f64,start:f64,len:f64)->f32 {
    let t=((elapsed-start)/len).clamp(0.0,1.0) as f32;let c=1.70158;let u=t-1.0;
    if t<=0.0 {0.0}else{1.0+(c+1.0)*u*u*u+c*u*u}
}
/// 传说卡的光效（克制的写法，不用一圈圈亮框和跑马灯）：
/// legendary_bloom 画在卡面之前——卡片背后一层柔和的暖金辉光，从边缘向外渐隐，缓慢呼吸；
/// legendary_frame 画在卡面之后——一段柔光沿金边缓慢滑过（约 6 秒一圈）、内沿一层很淡的暖光、
/// 稀疏的细金尘在卡面上缓缓上浮、每 6 秒一道很淡的竖向扫光。time 为秒（每张卡有相位差），alpha 为卡片透明度
fn legendary_bloom(draw:&hudhook::imgui::DrawListMut<'_>,min:[f32;2],max:[f32;2],scale:f32,time:f32,alpha:f32) {
    if alpha<=0.0 {return;}
    let breath=0.8+0.2*(time*std::f32::consts::TAU*0.25).sin();
    // 一层层叠起来的半透明圆角矩形，越往外越大越淡，叠出平滑的渐隐
    for layer in (1..=14).rev() {
        let d=layer as f32*3.0*scale;
        let a=0.085*breath*alpha*(1.0-layer as f32/15.0);
        draw.add_rect([min[0]-d,min[1]-d],[max[0]+d,max[1]+d],ImColor32::from_rgba(255,196,104,(a*255.0) as u8)).filled(true).rounding(6.0*scale+d).build();
    }
}
fn legendary_frame(draw:&hudhook::imgui::DrawListMut<'_>,min:[f32;2],max:[f32;2],scale:f32,time:f32,alpha:f32) {
    if alpha<=0.0 {return;}
    let warm=|a:f32|ImColor32::from_rgba(255,214,140,(a.clamp(0.0,1.0)*alpha*255.0) as u8);
    let pale=|a:f32|ImColor32::from_rgba(255,240,206,(a.clamp(0.0,1.0)*alpha*255.0) as u8);
    let clear=ImColor32::from_rgba(255,214,140,0);
    let (w,h)=(max[0]-min[0],max[1]-min[1]);
    let breath=0.8+0.2*(time*std::f32::consts::TAU*0.25).sin();
    // 内沿暖光：四条从边缘向内渐隐的光带
    let depth=30.0*scale;let edge=warm(0.16*breath);
    // 物品图标背后的一团暖金圣光（同心圆叠出柔和的径向渐隐），缓慢呼吸
    let halo=[min[0]+w*0.5,min[1]+178.0*scale];
    for ring in (1..=12).rev() {
        let r=ring as f32*10.0*scale;
        draw.add_circle(halo,r,warm(0.028*breath*(1.0-ring as f32/13.0))).filled(true).num_segments(48).build();
    }
    draw.add_rect_filled_multicolor(min,[max[0],min[1]+depth],edge,edge,clear,clear);
    draw.add_rect_filled_multicolor([min[0],max[1]-depth],max,clear,clear,edge,edge);
    draw.add_rect_filled_multicolor(min,[min[0]+depth,max[1]],edge,clear,clear,edge);
    draw.add_rect_filled_multicolor([max[0]-depth,min[1]],max,clear,edge,edge,clear);
    // 金边：一条细的常亮描边
    draw.add_rect(min,max,warm(0.6+0.2*breath)).rounding(2.0*scale).thickness(1.4*scale).build();
    // 沿金边滑过的一段柔光：按到光心的距离做平滑衰减，细亮线 + 外面一层宽而淡的光
    let perimeter=2.0*(w+h);
    let along=|u:f32|->[f32;2] {
        let mut d=u.rem_euclid(1.0)*perimeter;
        if d<w {return [min[0]+d,min[1]];}d-=w;
        if d<h {return [max[0],min[1]+d];}d-=h;
        if d<w {return [max[0]-d,max[1]];}d-=w;
        [min[0],max[1]-d]
    };
    let head=time/6.0;let span=0.24;let steps=56;
    for k in 0..steps {
        let (t0,t1)=(k as f32/steps as f32,(k+1) as f32/steps as f32);
        let x=(t0+t1)-1.0;let falloff=(1.0-x*x).max(0.0).powi(2);
        let (a,b)=(along(head+(t0-0.5)*span),along(head+(t1-0.5)*span));
        draw.add_line(a,b,warm(0.16*falloff)).thickness(12.0*scale).build();
        draw.add_line(a,b,warm(0.35*falloff)).thickness(5.0*scale).build();
        draw.add_line(a,b,pale(falloff)).thickness(2.0*scale).build();
    }
    // 竖向扫光：很淡的渐变光带，每 6 秒从左扫到右一次
    let progress=(time%6.0)/1.6;
    if progress<1.0 {
        let c=min[0]-60.0*scale+(w+120.0*scale)*progress;let half=48.0*scale;let peak=pale(0.07);
        draw.with_clip_rect_intersect(min,max,|| {
            draw.add_rect_filled_multicolor([c-half,min[1]],[c,max[1]],clear,peak,peak,clear);
            draw.add_rect_filled_multicolor([c,min[1]],[c+half,max[1]],peak,clear,clear,peak);
        });
    }
    // 细金尘：卡面内稀疏上浮、微微闪烁
    draw.with_clip_rect_intersect(min,max,|| {
        for n in 0..10u32 {
            let r=|k:u32|{let mut v=n.wrapping_mul(0x9E37_79B1)^k.wrapping_mul(0x85EB_CA77);v^=v>>15;v=v.wrapping_mul(0x2C1B_3C6D);v^=v>>12;(v&0xffff) as f32/65535.0};
            let life=(time*(0.05+0.04*r(1))+r(2)).fract();
            let x=min[0]+w*(0.08+0.84*r(3))+(time*0.7+n as f32).sin()*4.0*scale;let y=max[1]-life*h;
            let twinkle=0.6+0.4*(time*(1.5+r(4))+n as f32).sin();
            let a=(std::f32::consts::PI*life).sin()*twinkle;
            draw.add_circle([x,y],3.4*scale,warm(a*0.10)).filled(true).build();
            draw.add_circle([x,y],(0.8+0.7*r(5))*scale,pale(a*0.75)).filled(true).build();
        }
    });
}
fn card_light(tier:usize,selected:bool,hover:bool,time:f64)->u8 {
    let base=if selected{240.0}else if hover{195.0}else{150.0};
    (base+if tier==3 {15.0*(time*std::f64::consts::TAU/3.6).sin()}else{0.0}) as u8
}
fn legacy_erte_skill(name: &str, skill: &str) -> Option<&'static str> {
    match name.rsplit('·').next()? {
        "恶魔大斧" if skill.starts_with("熔岩火浆\n战技：熔岩火浆 侍奉火山官邸") =>
            Some("熔岩火浆\n将大斧砸入地面，唤出滚烫的熔岩。拔起斧刃时，熔岩随之喷发。"),
        "幽儿希卡枪" if skill.starts_with("恶意气息\n专用战技：恶意气息 高举展翼大角") =>
            Some("恶意气息\n高举长枪，释放雾气，暂时降低周围敌人的防御力。"),
        _ => None,
    }
}

static DETAILS:LazyLock<HashMap<u32,Detail>>=LazyLock::new(|| {
    let mut result:HashMap<u32,Detail>=erdtree_tower::assets::scene_text("reward-details.tsv",include_str!("../../scene-assets/reward-details.tsv")).lines().chain(erdtree_tower::assets::scene_text("affix-details.tsv",include_str!("../../scene-assets/affix-details.tsv")).lines()).chain(erdtree_tower::assets::scene_text("affix-v2-details.tsv",include_str!("../../scene-assets/affix-v2-details.tsv")).lines()).chain(erdtree_tower::assets::scene_text("talisman-details.tsv",include_str!("../../scene-assets/talisman-details.tsv")).lines()).filter(|l|!l.trim().is_empty()).map(|line| {
        let p:Vec<_>=line.split('\t').collect();
        let id:u32=p[0].parse().unwrap();
        // 武器名去掉已废弃的补正组合段，与奖励目录一致；有实例时再插入机制主词条
        let name=if id>>28==0 {erdtree_tower::weapon_rolls::strip_name_scaling(p[2]).unwrap_or_else(||p[2].into())} else {p[2].into()};
        (id,Detail{icon:p[1].parse().unwrap(),name,info:p[3].replace("\\n","\n"),caption:p[4].replace("\\n","\n"),stats:p[5].replace("\\n","\n"),skill:p[6].replace("\\n","\n")})
    }).collect();
    for line in erdtree_tower::assets::scene_text("spell-affix-details.tsv",include_str!("../../scene-assets/spell-affix-details.tsv")).lines().chain(erdtree_tower::assets::scene_text("talisman-passive-details.tsv",include_str!("../../scene-assets/talisman-passive-details.tsv")).lines()).filter(|l|!l.trim().is_empty()) {
        let p:Vec<_>=line.split('\t').collect();
        result.insert(p[0].parse().unwrap(),Detail{icon:p[1].parse().unwrap(),name:p[2].into(),info:p[3].replace("\\n","\n"),caption:p[4].replace("\\n","\n"),stats:p[5].replace("\\n","\n"),skill:p[6].replace("\\n","\n")});
    }
    result.insert(0x40000000|super::smith::VOUCHER,Detail{icon:990104,name:"强化石".into(),info:"在营地铁匠或商店强化武器，也可调灵骨灰".into(),caption:String::new(),stats:String::new(),skill:String::new()});
    for detail in result.values_mut() {
        if let Some(text) = legacy_erte_skill(&detail.name, &detail.skill) {
            detail.skill = text.into();
        }
        // 原版没有战技的盾牌，默认战灰是“无技能”，中文名是占位的“DLC dummy”
        if detail.skill.starts_with("DLC dummy") {detail.skill="无\n这件装备原本没有战技，可在铁匠处安装战灰。".into();}
    }
    // 防具主词条取代防具类型：名字、简介、说明里的类型换成主词条；属性页的减伤、重量已经变了，改成提示看装备面板
    for (id,detail) in &mut result {
        if id>>28!=1 {continue;}
        if let Some((prefix,tier))=erdtree_tower::armor_prefix::for_item(*id) {
            let line=prefix.text(tier,0);
            if let Some(name)=erdtree_tower::armor_prefix::replace_name(&detail.name,prefix,0) {detail.name=name;}
            for field in [&mut detail.info,&mut detail.caption] {
                if let Some(text)=erdtree_tower::armor_prefix::replace_type_lines(field,&line) {*field=text;}
            }
            if detail.stats.contains("防具类型") {detail.stats=format!("{line}\n减伤与重量随品质提高，以装备面板为准。");}
        }
        if detail.info.is_empty() {detail.info.clone_from(&detail.stats);}
        if let Some(conv)=super::armor_mechanics::convergence_armor_note(*id,0) {
            if !detail.info.contains(conv) {
                detail.info.push_str(&format!("\n【法魂】{conv}"));
            }
            if !detail.caption.contains(conv) {
                detail.caption.push_str(&format!("\n\n【法魂防具效果】\n{conv}"));
            }
        }
    }
    for variant in erdtree_tower::talisman_passives::VARIANTS.iter() {
        let Some(base) = result.get(&variant.base).cloned() else { continue };
        if let Some(detail) = result.get_mut(&variant.item.id) {
            let note = format!("每枚随机 {} 条附加词条，装备后可在路线图的构筑面板查看。", variant.effects.len());
            detail.info = format!("{}\n{}", base.info, note);
            detail.caption = format!("{}\n\n{}", base.caption, note);
        }
    }
    // 拓展包导入条目：融合「秘宝」补充传说前缀与词条说明；缺失详细文案的导入装备补齐兜底说明
    for (id, detail) in &mut result {
        if *id >> 28 == 2
            && let Some(v) = erdtree_tower::talisman_passives::variant(*id)
            && v.base == *id
        {
            let note = format!("每枚随机 {} 条附加词条，装备后可在路线图的构筑面板查看。", v.effects.len());
            detail.name = v.item.name.into();
            detail.info.push_str(&format!("\n{note}"));
            detail.caption.push_str(&format!("\n\n{note}"));
        }
        if detail.caption.trim().is_empty()
            && erdtree_tower::rewards::IMPORTED.contains(id)
            && let Some(item) = erdtree_tower::rewards::lookup(*id)
        {
            let kind = if *id >> 28 == 0 {
                erdtree_tower::weapon_training::type_name(*id).unwrap_or(item.kind.label())
            } else {
                item.kind.label()
            };
            detail.caption = if !detail.info.trim().is_empty() {
                detail.info.clone()
            } else if !detail.skill.trim().is_empty() {
                format!("{kind}\n{}", detail.skill)
            } else {
                format!("{kind} · {}", detail.name)
            };
        }
    }
    for item in erdtree_tower::rewards::CATALOG.iter().filter(|i|i.kind==erdtree_tower::rewards::ItemKind::Spirit) {
        if let Some(base)=result.get(&item.id).cloned() {
            for level in 1..=u32::from(erdtree_tower::rewards::SPIRIT_MAX) {
                let mut detail=base.clone();detail.name=erdtree_tower::rewards::lookup(item.id+level).unwrap().name.into();
                result.insert(item.id+level,detail);
            }
        }
    }
    result
});
/// 路线图的构筑面板：词条装备的名称与词条行（只保留带数值的行）；id 为奖励编号（防具带 0x10000000 标记）
/// 构筑面板里的一件词条装备：图标、品质、名字与带数值的词条
#[derive(Clone,Debug,Default,PartialEq)]
pub struct Gear {pub icon:u32,pub quality:u8,pub name:String,pub lines:Vec<String>}
pub(crate) static TALISMAN_EFFECT_TEXT: LazyLock<HashMap<i32, &'static str>> = LazyLock::new(|| {
    let mut labels = HashMap::new();
    for line in erdtree_tower::assets::scene_text("talisman-passive-details.tsv",include_str!("../../scene-assets/talisman-passive-details.tsv")).lines().filter(|l|!l.trim().is_empty()) {
        let mut columns = line.split('\t');
        let id = columns.next().unwrap().parse().unwrap();
        let info = columns.nth(2).unwrap();
        let variant = erdtree_tower::talisman_passives::variant(id).unwrap();
        labels.extend(variant.effects.iter().rev().copied().zip(info.rsplit("\\n")));
    }
    labels
});

pub fn talisman_summary(v: &erdtree_tower::talisman_passives::Variant, character: u32, sort: u32) -> Option<Gear> {
    let (character,sort)=super::card_affixes::identity(character,v.item.id,sort);
    let detail = DETAILS.get(&v.item.id)?;
    let lines = erdtree_tower::talisman_passives::instance_effects(v, character, sort)
        .map(|effect| TALISMAN_EFFECT_TEXT.get(&effect).map(|s| s.to_string())).collect::<Option<_>>()?;
    Some(Gear { icon: detail.icon, quality: v.tier, name: detail.name.clone(), lines })
}

pub fn weapon_summary(roll: super::affix_stack::WeaponInstance) -> Option<Gear> {
    static SPECIAL: LazyLock<Vec<&str>> = LazyLock::new(|| include_str!("../../scene-assets/weapon-trait-text.tsv")
        .lines().map(|line| line.split('\t').next().unwrap()).collect());
    let detail = DETAILS.get(&roll.variant)?;
    let mut name = detail.name.clone();
    let mut lines = Vec::new();
    if let Some(prefix) = roll.prefix {
        if let Some(renamed) = erdtree_tower::weapon_rolls::replace_name_prefix(&name, prefix.name(0)) {
            name = renamed;
        }
        if let Some(line) = super::instance_description::weapon_prefix_text(prefix, roll.tier, 0) {
            lines.push(line);
        }
    }
    lines.extend(erdtree_tower::weapon_rolls::body_lines(roll.variant, 0));
    for id in roll.effects.into_iter().filter(|&id| id != 0) {
        let label = if id >= 9875100 { SPECIAL.get((id-9875100) as usize) } else { TALISMAN_EFFECT_TEXT.get(&(id as i32)) }?;
        lines.push((*label).to_string());
    }
    Some(Gear { icon:detail.icon, quality:erdtree_tower::affixes::tier(roll.variant)?, name, lines })
}

pub fn affix_summary(id:u32)->Option<Gear> {
    if let Some(gear)=super::terra_legendary::summary(id){return Some(gear);}
    let id=if id>>28==0 {id/10000*10000}else{id};
    let quality=erdtree_tower::affixes::tier(id)?;
    let detail=DETAILS.get(&id)?;
    // 防具主词条放第一行（有的主词条没有 +/- 数值，按下面的规则会被漏掉）
    let prefix=(id>>28==1).then(||erdtree_tower::armor_prefix::for_item(id)).flatten().map(|(p,t)|p.text(t,0));
    let lines=prefix.iter().cloned().chain(detail.info.lines().filter(|l|prefix.as_deref()!=Some(*l)&&l.chars().any(|c|c.is_ascii_digit())&&(l.contains('+')||l.contains('-'))).map(str::to_owned)).collect();
    Some(Gear{icon:detail.icon,quality,name:detail.name.clone(),lines})
}
#[test]
fn infused_weapon_keeps_build_summary_at_every_reinforcement_level() {
    for item in erdtree_tower::affixes::CATALOG.iter().filter(|i|i.id>>28==0) {
        let expected=affix_summary(item.id).unwrap();
        for affinity in 0..=19 {for level in [0,1,10,25,39,99] {
            assert_eq!(affix_summary(item.id+affinity*100+level),Some(expected.clone()),"weapon={} affinity={affinity} level={level}",item.id);
        }}
    }
    assert!(affix_summary(1_000_100).is_none());
    assert!(affix_summary(0x10000000|9_999_999).is_none());
}
/// 图鉴：所有词条装备上出现过的词条名（去掉数值，按装备编号的先后）
pub fn affix_names()->&'static [String] {
    static NAMES:LazyLock<Vec<String>>=LazyLock::new(|| {
        let mut ids:Vec<_>=DETAILS.keys().copied().filter(|id|erdtree_tower::affixes::tier(*id).is_some()).collect();ids.sort_unstable();
        let mut names:Vec<String>=Vec::new();
        for gear in ids.into_iter().filter_map(affix_summary) {
            for name in gear.lines.iter().filter_map(|line|erdtree_tower::journal::affix_name(line)) {if !names.iter().any(|n|n==name){names.push(name.to_owned());}}
        }
        names
    });
    &NAMES
}
/// 护符赐福的护符图标
pub fn talisman_icon(id:u32)->Option<u32> {if let Some(g)=super::terra_legendary::summary(0x20000000|id){return Some(g.icon);}DETAILS.get(&(0x20000000|id)).map(|detail|detail.icon)}
/// 奖励目录里一件物品的图标
pub fn item_icon(id:u32)->Option<u32> {DETAILS.get(&id).map(|detail|detail.icon)}
pub fn weapon_type_icon(kind:u8)->Option<u32> {
    use erdtree_tower::{rewards::{CATALOG,ItemKind},weapon_training::{KIND_INCANTATION,KIND_SORCERY,KIND_SPIRIT}};
    let target=match kind {
        KIND_SORCERY=>Some(ItemKind::Sorcery),
        KIND_INCANTATION=>Some(ItemKind::Incantation),
        KIND_SPIRIT=>Some(ItemKind::Spirit),
        _=>None,
    };
    if let Some(item_kind)=target {
        return CATALOG.iter().filter(|i|i.kind==item_kind).find_map(|i|DETAILS.get(&i.id).map(|d|d.icon));
    }
    CATALOG.iter().filter(|i|i.kind==ItemKind::Weapon&&i.id/1_000_000==u32::from(kind))
        .find_map(|i|DETAILS.get(&i.id).map(|d|d.icon))
}
fn search_key(text:&str)->String {text.chars().filter(|c|!c.is_whitespace()).flat_map(char::to_lowercase).collect()}
pub(crate) fn pinyin_keys(text:&str)->(String,String) {
    use pinyin::ToPinyin;
    let (mut full,mut initials)=(String::new(),String::new());
    for c in text.chars() {
        if let Some(py)=c.to_pinyin() {let syllable=py.plain();full.push_str(syllable);initials.push(syllable.as_bytes()[0] as char);}
        else if !c.is_whitespace() {for lower in c.to_lowercase(){full.push(lower);initials.push(lower);}}
    }
    (full,initials)
}
static ITEM_SEARCH:LazyLock<HashMap<u32,(String,String)>>=LazyLock::new(||DETAILS.iter()
    .filter(|(id,_)|erdtree_tower::rewards::lookup(**id).is_some())
    .map(|(id,d)|(*id,pinyin_keys(&format!("{}\n{}",d.name,d.info)))).collect());
static ENGLISH_ITEM_SEARCH:LazyLock<HashMap<u32,String>>=LazyLock::new(||DETAILS.iter()
    .filter(|(id,_)|erdtree_tower::rewards::lookup(**id).is_some()||**id==(0x40000000|super::smith::VOUCHER))
    .map(|(id,d)|(*id,search_key(&format!("{}\n{}",erdtree_tower::localization::translate_en(&d.name),erdtree_tower::localization::translate_en(&d.info))))).collect());
fn alternate_pinyin_matches(text:&str,query:&str,initials:bool)->bool {
    use pinyin::ToPinyinMulti;
    if query.is_empty()||!query.is_ascii(){return false;}
    let (mut positions,mut next)=(Vec::new(),Vec::new());
    for c in text.chars().filter(|c|!c.is_whitespace()) {
        next.clear();
        let mut advance=|token:&str| {
            for &pos in &positions {
                let rest=&query[pos..];
                if token.starts_with(rest){return true;}
                if rest.starts_with(token){next.push(pos+token.len());}
            }
            for (offset,_) in token.char_indices() {
                let suffix=&token[offset..];
                if suffix.starts_with(query){return true;}
                if query.starts_with(suffix){next.push(suffix.len());}
            }
            false
        };
        if let Some(choices)=c.to_pinyin_multi() {
            for py in choices {let token=py.plain();if advance(if initials{&token[..1]}else{token}){return true;}}
        }else {let mut buf=[0u8;4];if advance(c.to_ascii_lowercase().encode_utf8(&mut buf)){return true;}}
        next.sort_unstable();next.dedup();std::mem::swap(&mut positions,&mut next);
    }
    false
}
/// 调试菜单：中文、全拼或首字母搜索名称和说明。
pub fn search_items(query:&str,limit:usize)->Vec<(u32,String)> {
    let query=query.trim();if query.is_empty() {return vec![];}
    let key=search_key(query);
    let mut hits:Vec<_>=DETAILS.iter().filter(|(id,d)|(erdtree_tower::rewards::lookup(**id).is_some()||**id==(0x40000000|super::smith::VOUCHER))&&(d.name.contains(query)||d.info.contains(query)
        ||key.is_ascii()&&ENGLISH_ITEM_SEARCH.get(id).is_some_and(|text|text.contains(&key))
        ||ITEM_SEARCH.get(id).is_some_and(|(full,initials)|full.contains(&key)||initials.contains(&key))
        ||alternate_pinyin_matches(&d.name,&key,false)||alternate_pinyin_matches(&d.name,&key,true)
        ||alternate_pinyin_matches(&d.info,&key,false)||alternate_pinyin_matches(&d.info,&key,true)))
        .map(|(id,d)|(*id,format!("{}　{}",d.name,d.info.replace("\\n","　").replace('\n',"　")))).collect();
    // HansFix：战灰（EquipParamGem，物品编号 0x80000000|行号）不在奖励表里，单独从随机战灰说明表补进搜索结果
    for line in erdtree_tower::assets::scene_text("random-ash-details.tsv",include_str!("../../scene-assets/random-ash-details.tsv")).lines().filter(|l|!l.trim().is_empty()) {
        let mut p=line.splitn(3,'\t');
        let (Some(gem),Some(name),Some(info))=(p.next().and_then(|g|g.parse::<u32>().ok()),p.next(),p.next()) else{continue};
        let full=format!("战灰：{name}");
        if full.contains(query)||info.contains(query)||alternate_pinyin_matches(name,&key,false)||alternate_pinyin_matches(name,&key,true) {
            hits.push((0x80000000|gem,format!("{full}　{}",info.replace("\\n","　"))));
        }
    }
    hits.sort_by_key(|(id,_)|*id);hits.truncate(limit);hits
}
#[test]
fn debug_search_includes_imported_spells_and_their_affixes() {
    for (raw,query) in [(6002,"闷燃吧"),(4699,"脉冲星"),(2007303,"癫火登神"),
        (6215,"黑焰火花"),(6922,"苍穹之歌"),(2007504,"母亲的苦痛连祷"),
        (2007801,"骑士蛇巢"),(2007802,"双生蛇"),(2007806,"梅瑟莫火焰武装"),
        (7333,"悲恸摇篮"),(7522,"熔炉百相之根"),(2006760,"丰饶殿堂"),
        (2007505,"消逝虚空"),(6912,"古龙威临"),(2007811,"蛇形蜕变")] {
        let base=0x40000000|raw;
        let hits=search_items(query,80);
        assert!(hits.iter().any(|(id,_)|*id==base),"{query}");
        for tier in 0..4 {
            assert!(hits.iter().any(|(id,_)|erdtree_tower::spell_affixes::variant(*id)
                .is_some_and(|v|v.base==base&&v.tier==tier)),"{query} {tier}");
        }
    }
}
#[test]
fn debug_search_includes_upgrade_stone() {
    for query in ["强化石","qianghuashi","qhs","Upgrade Stone"] {
        let hits=search_items(query,80);
        assert!(hits.iter().any(|(id,name)|*id==(0x40000000|super::smith::VOUCHER)&&name.contains("强化石")),"{query}");
    }
}
#[test]
fn item_search_accepts_pinyin_initials_and_keeps_chinese() {
    let chinese=search_items("长剑",usize::MAX);
    assert!(!chinese.is_empty());
    for query in ["changjian","CHANG JIAN","cj"] {
        let hits=search_items(query,usize::MAX);
        assert!(chinese.iter().all(|(id,_)|hits.iter().any(|(found,_)|found==id)),"{query}");
    }
    assert!(search_items("  ",80).is_empty());
    assert!(search_items("zzzzzznotanitem",80).is_empty());
    assert!(search_items("jian",3).len()<=3);
    assert!(search_items("LONG SWORD",usize::MAX).iter().any(|(id,_)|*id==2_000_000));
}
pub fn talisman_description(id:u32)->(String,String) {
    if let Some(g)=super::terra_legendary::summary(0x20000000|id){return (g.name,g.lines.join("\n"));}
    DETAILS.get(&(0x20000000|id)).map(|d|(d.name.clone(),d.info.clone()))
        .unwrap_or_else(||(erdtree_tower::rewards::lookup(0x20000000|id).map_or("护符赐福",|i|i.name).into(),String::new()))
}
fn item_id(run:&Run,reward:&Reward)->Option<u32> {
    match reward {
        Reward::Item(id)=>Some(*id),
        Reward::TalismanBuff(id)=>Some(0x20000000|id),
        Reward::SacredTear=>Some(0x40000000|erdtree_tower::elite::TEAR),
        Reward::Blessing(kind)=>Some(0x20000000|crate::blessings::talisman(*kind,run.blessings.iter().find(|b|b.kind==*kind).map_or(1,|b|(b.level+1).min(3))).0),
        _=>None,
    }
}
/// 只对缺失或尺寸异常的徽记借用原版护符图标。
const EMBER_EMBLEMS:u32=990000;
fn available_emblems(mut size:impl FnMut(u32)->Option<u64>)->std::collections::HashSet<u32> {
    use erdtree_tower::embers::Ember;
    let mut ids=Ember::ALL.into_iter().chain([Ember::Stride])
        .map(|e|EMBER_EMBLEMS+e.emblem_index() as u32).collect::<std::collections::HashSet<_>>();
    ids.retain(|&id|size(id)==Some(160*160*4));
    ids
}
fn shared_icon_root(root:&Path)->Option<PathBuf> {
    let expansions=root.parent()?.parent()?.parent()?;
    if expansions.file_name()? != "expansions" {return None;}
    Some(expansions.parent()?.join("scene-assets/reward-icons"))
}
fn icon_data<T>(root:&Path,id:u32,mut read:impl FnMut(&Path)->Option<T>)->Option<T> {
    let file=format!("{id}.rgba");
    read(&root.join(&file)).or_else(|| {
        // Only the tower's own cards have stable IDs across profiles.
        if !(EMBER_EMBLEMS..EXTRA_ICONS+5).contains(&id) {return None;}
        read(&shared_icon_root(root)?.join(file))
    })
}
static EMBLEMS:LazyLock<std::collections::HashSet<u32>>=LazyLock::new(|| {
    let root=crate::LOG_PATH.with_file_name("scene-assets").join("reward-icons");
    available_emblems(|id| {
        let size=icon_data(&root,id,|p|std::fs::metadata(p).ok().filter(|m|m.is_file()&&m.len()==160*160*4).map(|m|m.len()));
        if size.is_none() {crate::log(format!("Ember icon fallback: {id}"));}
        size
    })
});
pub fn ember_icon(ember:erdtree_tower::embers::Ember)->Option<u32> {
    let id=EMBER_EMBLEMS+ember.emblem_index() as u32;
    if EMBLEMS.contains(&id) {return Some(id);}
    DETAILS.get(&(0x20000000|erdtree_tower::embers::icon_talisman(ember))).map(|detail|detail.icon)
}
/// 插件余烬的图标：插件用 set_ember_icon 设了就用插件的，否则借「见切·时隙」的徽记
pub fn custom_ember_icon(id:&str)->Option<u32> {
    crate::plugin_host::custom_ember_icon(id).or_else(||ember_icon(erdtree_tower::embers::Ember::Mikiri))
}
/// 特殊奖励的卡片图标（scene-builder/extra_reward_icons.py 生成的 990100 起 5 张）：武器强化、圣杯扩容、记忆扩容、卢恩、强化石；
/// 文件缺失时照旧显示两个字
const EXTRA_ICONS:u32=990100;
/// 变身形态奖励卡的图标：直接取 `possess_rewards::CATALOG` 中绑定的专属怪物/首领骨灰图标
pub fn possess_form_icon(id:&str)->Option<u32> {
    let def=erdtree_tower::possess_rewards::lookup(id)?;
    DETAILS.get(&def.icon_item).map(|detail|detail.icon)
}
/// 变身形态卡片简介（主卡面流派标签、羁绊凑齐提示与 4 技能概览）
fn possess_form_summary(run:&Run,id:&str)->String {
    let tag_line=if let Some(def)=erdtree_tower::possess_rewards::lookup(id) {
        let counts=erdtree_tower::possess_rewards::run_loadout_tag_counts(run);
        let cur=counts[def.tag.index()];
        let role=if def.is_boss(){"25s爆发"}else{"常驻回蓝"};
        if cur==1 {
            format!("★ 凑齐 2 件【{}】羁绊！· {role}",def.tag.short())
        } else if cur==3 {
            format!("★ 凑齐 4 件【{}】羁绊！· {role}",def.tag.short())
        } else {
            format!("【{}】({cur}/4) · {role}",def.tag.name())
        }
    } else {
        String::new()
    };
    let kt = crate::options::short_label(erdtree_tower::options::Hotkey::PossessToggle);
    let kp = crate::options::short_label(erdtree_tower::options::Hotkey::PossessPrev);
    let kn = crate::options::short_label(erdtree_tower::options::Hotkey::PossessNext);
    let ks = crate::options::short_label(erdtree_tower::options::Hotkey::PossessSkill);
    let full = erdtree_tower::possess_rewards::run_loadout_count(run)
        >= erdtree_tower::possess_rewards::MAX_LOADOUT_SLOTS;
    let slot_hint = if full {
        "※ 4槽已满：领取后自动替换上场（原形态存入梅琳娜备选池）".to_owned()
    } else {
        format!("按 {kt} 变身 · {kp} / {kn} 切怪（手柄 LB+L3 / LB+←→）")
    };
    if let Some(form)=crate::possess::forms().iter().find(|f|f.id==id) {
        return format!(
            "{tag_line}\n{slot_hint}\n{ks}+1~4：{} / {} / {} / {}",
            form.skills[0].short_name,
            form.skills[1].short_name,
            form.skills[2].short_name,
            form.skills[3].short_name,
        );
    }
    if !tag_line.is_empty() {
        return format!("{tag_line}\n{slot_hint}");
    }
    "解锁本局变身形态\n按 N 变身 · 梅琳娜处编排 4 槽".into()
}
/// 变身形态详情页（Tab / Y 展开完整出招表、流派羁绊与时长机制）
fn possess_form_detail(id:&str)->Option<Detail> {
    let def=erdtree_tower::possess_rewards::lookup(id)?;
    let icon=DETAILS.get(&def.icon_item).map(|d|d.icon).unwrap_or(0);
    let tier_label=if def.is_boss(){"首领形态 · 传说（单次 25s / 冷却 15s）"}else{"精英形态 · 史诗（常驻无冷却 / 命中 +4 FP）"};
    let tag=def.tag;
    if let Some(form)=crate::possess::forms().iter().find(|f|f.id==id) {
        let light=form.light_combo.iter().map(|m|m.name).collect::<Vec<_>>().join(" → ");
        let right=form.right_combo.iter().map(|m|m.name).collect::<Vec<_>>().join(" → ");
        let heavy=form.heavy_combo.iter().map(|m|m.name).collect::<Vec<_>>().join(" → ");
        let kt = crate::options::short_label(erdtree_tower::options::Hotkey::PossessToggle);
        let kp = crate::options::short_label(erdtree_tower::options::Hotkey::PossessPrev);
        let kn = crate::options::short_label(erdtree_tower::options::Hotkey::PossessNext);
        let ks = crate::options::short_label(erdtree_tower::options::Hotkey::PossessSkill);
        let stats=format!(
            "定位：{tier_label}\n流派：【{}】\n2 件羁绊：{}\n4 件羁绊：{}\n\n精力消耗：轻 {} / 右 {} / 重 {}\n战斗切怪（{kp} / {kn}）：回精 22% · 回蓝 15% · 5 秒伤害 +25%~30%\n招架支援：敌人可弹攻击时切怪直接弹刀破防（免伤 · 6 秒伤害 +45% · 精英弹刀减首领 CD 6 秒）",
            tag.name(), tag.desc_2(), tag.desc_4(),
            form.light_stamina, form.right_stamina, form.heavy_stamina,
        );
        let info=format!(
            "【{}】解锁变身形态「{}」，空余槽位自动上阵。\n变身/解除：{kt}（手柄 LB+L3 或 L3+R3） · 切怪：{kp} / {kn}（手柄 LB+←/→）\n{ks}+1~4（手柄 LT+RB/RT/LB/A）：{} / {} / {} / {}",
            tag.name(),
            form.name,
            form.skills[0].short_name, form.skills[1].short_name,
            form.skills[2].short_name, form.skills[3].short_name,
        );
        let caption=format!(
            "左键/RB 连段：{light}\n右键/LB 派生：{right}\nCtrl/RT 重击：{heavy}\n梅琳娜处可编排 4 个上场槽位，营地铁匠可用强化石升级变身"
        );
        let skill=format!(
            "{ks}+1：{}（{}精 / {}蓝）\n{ks}+2：{}（{}精 / {}蓝）\n{ks}+3：{}（{}精 / {}蓝）\n{ks}+4：{}（{}精 / {}蓝）",
            form.skills[0].short_name, form.skills[0].stamina_cost, form.skills[0].fp_cost,
            form.skills[1].short_name, form.skills[1].stamina_cost, form.skills[1].fp_cost,
            form.skills[2].short_name, form.skills[2].stamina_cost, form.skills[2].fp_cost,
            form.skills[3].short_name, form.skills[3].stamina_cost, form.skills[3].fp_cost,
        );
        return Some(Detail{icon,name:form.name.into(),info,caption,stats,skill});
    }
    Some(Detail{
        icon,
        name:def.name.into(),
        info:format!("【{}】解锁变身形态「{}」",tag.name(),def.name),
        caption:"按 N 变身，按 [ / ] 切换触发连携，在梅琳娜处编排 4 个上场槽位。".into(),
        stats:format!("定位：{tier_label}\n2 件羁绊：{}\n4 件羁绊：{}",tag.desc_2(),tag.desc_4()),
        skill:String::new(),
    })
}
fn card_icon(run:&Run,reward:&Reward)->Option<u32> {
    if let Reward::Ember(ember)=reward {return ember_icon(*ember);}
    if let Reward::CustomEmber(id)=reward {return custom_ember_icon(id);}
    if let Reward::PossessForm(id)=reward {return possess_form_icon(id);}
    if let Reward::Ammo(id)=reward {return erdtree_tower::rewards::ammo_icon(*id);}
    let extra=match reward {Reward::UpgradeWeapon=>Some(0),Reward::FlaskCapacity=>Some(1),Reward::MemorySlot=>Some(2),Reward::Gold(_)=>Some(3),Reward::UpgradeStone=>Some(4),_=>None};
    if let Some(index)=extra {return Some(EXTRA_ICONS+index);}
    let id=match reward {Reward::StarStream=>Some(0x40000000|4200),_=>item_id(run,reward)};
    id.and_then(|id|DETAILS.get(&id)).map(|detail|detail.icon)
}
fn card_summary(detail:&Detail)->String {
    let info=detail.info.lines().filter(|line|!line.trim_start().starts_with("补正组合：")).collect::<Vec<_>>().join("\n");
    if !info.trim().is_empty(){return if detail.skill.is_empty(){info}else{format!("战技：{}\n{info}",detail.skill.lines().next().unwrap_or(""))};}
    let weight=detail.stats.lines().find(|line|line.starts_with("重量：")).unwrap_or("");
    let skill=detail.skill.lines().next().unwrap_or("");
    if !skill.is_empty() {
        let purpose=match detail.stats.lines().find_map(|line|line.strip_prefix("施法能力：")) {
            Some("魔法与祷告")=>"施展魔法与祷告",Some("魔法")=>"施展魔法",Some("祷告")=>"施展祷告",_=>"",
        };
        if !purpose.is_empty() {
            let effect=detail.caption.split("\n\n").find(|part|part.contains("能强化")||part.contains("能提升")||part.contains("能缩短"));
            return format!("战技：{skill}\n{}\n{}",effect.map_or(purpose.to_owned(),|s|s.replace('\n',"")),weight);
        }
        return format!("战技：{skill}\n{weight}");
    }
    detail.caption.split("\n\n").next().unwrap_or("").replace('\n',"")
}
fn offer_detail(run:&Run,node:usize,slot:usize,reward:&Reward)->Option<Detail> {
    if let Reward::PossessForm(id)=reward {return possess_form_detail(id);}
    let id=item_id(run,reward)?;let mut detail=DETAILS.get(&id)?.clone();
    if let Some((tier,kind))=super::spell_affixes::imported_affix(id) {
        let (prefix,desc)=erdtree_tower::spell_affixes::imported_affix_text(kind,tier,0);
        detail.name=format!("{prefix}{}",detail.name);
        if detail.info.trim().is_empty() {detail.info=desc.clone();} else {detail.info=format!("{desc}\n{}",detail.info);}
        if detail.caption.trim().is_empty() {detail.caption=desc;} else {detail.caption=format!("{desc}\n\n{}",detail.caption);}
    }
    if let Some((character,sort))=erdtree_tower::weapon_rolls::card_identity(run,node,slot,id) {
        let rolled=super::instance_description::roll_lines(character,id,sort,0)?;
        let old_lines=if id>>28==0 {rolled.len()} else {1};
        for field in [&mut detail.info,&mut detail.caption] {
            let mut lines:Vec<_>=field.lines().collect();
            lines.truncate(lines.len().saturating_sub(old_lines));
            lines.extend(rolled.iter().map(String::as_str));
            *field=lines.join("\n");
        }
        if id>>28==0
            && let Some((pname,pline))=super::instance_description::weapon_prefix_info(character,id,sort,0)
        {
            if let Some(renamed)=erdtree_tower::weapon_rolls::replace_name_prefix(&detail.name,pname) {
                detail.name=renamed;
            }
            for field in [&mut detail.info,&mut detail.caption] {
                if let Some(replaced)=erdtree_tower::weapon_rolls::replace_scaling_line(field,&pline) {
                    *field=replaced;
                }
            }
            if let Some(replaced)=erdtree_tower::weapon_rolls::replace_scaling_line(&detail.stats,&format!("补正方式：原版补正\n主词条：{pline}")) {
                detail.stats=replaced;
            }
        }
    } else if let Some(roll)=erdtree_tower::spirit_affixes::roll_item(run.spirit_affix_seed(),id) {
        detail.name=roll.decorate_name(&detail.name,0);
        let block=roll.lines(0).join("\n");
        for field in [&mut detail.info,&mut detail.caption] {
            if !field.trim().is_empty() {field.push('\n');}
            field.push_str(&block);
        }
    }
    if let Some(spell)=erdtree_tower::spell_affixes::variant(id){detail.info=card_summary(&DETAILS[&spell.base]);}
    let gem=super::random_ashes::preview(run,node,slot,id);
    if let Some((name,text))=super::random_ashes::description(gem){detail.skill=format!("{name}\n{}",text.replace("\\n","\n"));}
    Some(detail)
}
#[test]
fn card_preview_matches_bound_copy_for_reward_and_contract() {
    let run=Run::new_personal(21,erdtree_tower::Class::Samurai,5);
    for node in [4,usize::MAX] {for (item,count) in [(160000000,1),(160030000,3),(537970914,2)] {
        for slot in 0..3 {
            let detail=offer_detail(&run,node,slot,&Reward::Item(item)).unwrap();
            let (a,b)=erdtree_tower::weapon_rolls::card_identity(&run,node,slot,item).unwrap();
            let lines=super::instance_description::roll_lines(a,item,b,0).unwrap();
            assert_eq!(lines.len(),count);
            assert!(card_summary(&detail).ends_with(&lines.join("\n")));
            assert!(detail.caption.ends_with(&lines.join("\n")));
        }
    }}
}
#[derive(Default)]
struct Selection {key:String,selected:usize,details:bool,skip:bool,armed_at:f64,last_submit:f64,
    /// 这组奖励出现的时间（入场动画从这里算）
    opened:f64,
    /// 离场动画：开始时间与动画播完后要提交的操作
    closing:Option<(f64,Pending)>,
    /// 操作已提交、等游戏切走这一页的时间（这期间不画；2 秒还没切走就重新显示）
    closed:Option<f64>}
/// 离场动画播完后提交的操作
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Pending {Claim(usize),Gear(usize),Skip}
impl Selection {
    fn close_details(&mut self,now:f64) {self.details=false;self.armed_at=now+0.25;}
    fn sync(&mut self,key:String,now:f64) {
        if self.key!=key {*self=Self{key,armed_at:now+0.35,last_submit:f64::NEG_INFINITY,opened:now,..Default::default()};}
    }
    fn step(&mut self,delta:isize,count:usize) {if count>0 {self.selected=(self.selected as isize+delta).rem_euclid(count as isize) as usize;}}
    fn claim(&mut self,now:f64,ready:bool)->Option<usize> {
        if !ready||self.details||self.skip||now<self.armed_at||now-self.last_submit<0.5 {return None;}
        self.last_submit=now;Some(self.selected)
    }
}
#[derive(Default)]
pub struct Panel {
    selection:Selection,textures:HashMap<u32,TextureId>,wanted:Vec<u32>,
    retry:HashMap<u32,(Instant,u8)>,
    card:Option<TextureId>,rarity_cards:Option<TextureId>,rare_blue:Option<TextureId>
}
impl Panel {
    pub fn icon(&mut self,icon:u32)->Option<TextureId> {
        // 插件图片（plugin_art::BASE 起）由 plugin_art 上传，不走 reward-icons 文件
        if icon>=crate::plugin_art::BASE {return crate::plugin_art::icon(icon);}
        if let Some(texture)=self.textures.get(&icon) {return Some(*texture);}
        if self.retry.get(&icon).is_some_and(|(at,uploads)| *uploads>=4 || Instant::now()<*at) {return None;}
        if !self.wanted.contains(&icon){self.wanted.push(icon);}
        None
    }
    pub fn load_icons(&mut self,renderer:&mut dyn RenderContext) {
        if self.wanted.is_empty(){return;}
        let root=crate::LOG_PATH.with_file_name("scene-assets").join("reward-icons");
        self.upload_icons(&root,Instant::now(),|data,side|renderer.load_texture(data,side,side));
    }
    fn upload_icons<E:std::fmt::Debug>(&mut self,root:&Path,now:Instant,mut upload:impl FnMut(&[u8],u32)->Result<TextureId,E>) {
        for icon in self.wanted.drain(..self.wanted.len().min(6)).collect::<Vec<_>>() {
            let data=icon_data(root,icon,|p|std::fs::read(p).ok().filter(|b|b.len()==160*160*4 || b.len()==256*256*4));
            let Some(data)=data else {
                if !self.retry.contains_key(&icon) {crate::log(format!("Reward icon missing: {icon}"));}
                self.retry.entry(icon).or_insert((now,0)).0=now+Duration::from_secs(30);
                continue;
            };
            match upload(&data,if data.len()==160*160*4 {160}else{256}) {
                Ok(texture)=>{self.retry.remove(&icon);self.textures.insert(icon,texture);}
                Err(e)=>{
                    // A failed DX12 upload can still allocate a descriptor. Cap retries per renderer.
                    let (at,uploads)=self.retry.entry(icon).or_insert((now,0));
                    *at=now+Duration::from_secs(2 << *uploads);
                    *uploads+=1;
                    crate::log(format!("Reward texture upload failed: {icon} attempt={uploads} {e:?}"));
                }
            }
        }
    }
    /// 誓约页：与三选一同一套做法——不铺背景图，透出游戏场景、压暗角；卡片依次升起淡入，确认时选中的卡上浮带金光、其余下沉，播完再提交
    pub fn draw_contract(&mut self,ui:&Ui,run:&Run,view:&View) {
        let Some(contract)=run.contract.as_ref().filter(|c|c.selection_pending())else{return;};
        let now=ui.time();
        self.selection.sync(format!("contract:{}:{}:{:?}",run.seed,run.act,contract.cards()),now);
        // 已提交、等游戏切走这一页：先不画；2 秒还没切走（提交没生效）就重新显示
        if let Some(at)=self.selection.closed {
            if now-at<2.0 {return;}
            self.selection.closed=None;self.selection.opened=now;self.selection.armed_at=now+0.35;
        }
        // 离场动画播完：提交
        if let Some((_,pending))=self.selection.closing.filter(|(at,_)|now-at>=REWARD_OUT) {
            runtime::submit(match pending {Pending::Claim(i)|Pending::Gear(i)=>Action::Contract(i),Pending::Skip=>Action::SkipContract});
            self.selection.closing=None;self.selection.closed=Some(now);return;
        }
        let closing=self.selection.closing.map(|(at,pending)|(((now-at)/REWARD_OUT).clamp(0.0,1.0) as f32,pending));
        let opened=now-self.selection.opened;
        let ready=view.ready&&!view.busy&&now>=self.selection.armed_at&&closing.is_none();
        let key=|keys:&[Key]|keys.iter().any(|k|ui.is_key_pressed_no_repeat(*k));
        let count=contract.options();
        if ready {
            if key(&[Key::A,Key::LeftArrow,Key::GamepadDpadLeft]){self.selection.step(-1,count);}
            if key(&[Key::D,Key::RightArrow,Key::GamepadDpadRight]){self.selection.step(1,count);}
        }
        const LEVELS:[&str;4]=["","I","II","III"];
        let fresh=contract.rules==1;
        use erdtree_tower::contracts::Card;
        // (贴图, 标题, 角标说明, 增益, 深化奖励, 描边颜色)
        let cards:Vec<(usize,String,Option<String>,String,String,Option<(u8,u8,u8)>)>=contract.cards().into_iter().map(|card|match card {
            Card::Oath(kind) if fresh=>(kind.index(),format!("{} I",kind.name()),None,kind.boon_at(1),String::new(),None),
            Card::Oath(kind)=>(kind.index(),kind.name().to_owned(),None,kind.boon().to_owned(),String::new(),None),
            Card::Deepen(kind)=>{
                let level=(contract.level(kind).unwrap_or(1)+1).min(3);
                (kind.index(),format!("{} {}",kind.name(),LEVELS[usize::from(level)]),Some(format!("深化 · {} 升至 {}",LEVELS[usize::from(level-1)],LEVELS[usize::from(level)])),kind.boon_at(level),"获得圣杯滴露 ×1".to_owned(),Some((236,196,104)))
            },
        }).collect();
        let size=ui.io().display_size;let s=(size[0]/1600.0).min(size[1]/900.0);
        let oy=(size[1]-900.0*s)*0.5;let mid=size[0]*0.5;
        let gold=[0.91,0.79,0.53,1.0];
        let _bg=ui.push_style_color(StyleColor::WindowBg,[0.0,0.0,0.0,0.0]);
        let _border=ui.push_style_color(StyleColor::Border,[0.0,0.0,0.0,0.0]);
        ui.window("幕间契约").position([0.0,0.0],Condition::Always).size(size,Condition::Always)
            .flags(hudhook::imgui::WindowFlags::NO_NAV)
            .title_bar(false).resizable(false).movable(false).collapsible(false).scroll_bar(false).build(|| {
            // 透出游戏场景：整体压暗，上下两端与四周再暗一些（与三选一相同）
            {
                let draw=ui.get_window_draw_list();
                let fade=ease(opened,0.0,0.3).max(0.05)*closing.map_or(1.0,|(k,_)|1.0-k);
                let shade=|a:f32|ImColor32::from_rgba(0,0,0,(a*fade*255.0) as u8);
                draw.add_rect([0.0,0.0],size,shade(0.5)).filled(true).build();
                draw.add_rect_filled_multicolor([0.0,0.0],[size[0],size[1]*0.26],shade(0.4),shade(0.4),shade(0.0),shade(0.0));
                draw.add_rect_filled_multicolor([0.0,size[1]*0.7],size,shade(0.0),shade(0.0),shade(0.45),shade(0.45));
                draw.add_rect_filled_multicolor([0.0,0.0],[size[0]*0.18,size[1]],shade(0.3),shade(0.0),shade(0.0),shade(0.3));
                draw.add_rect_filled_multicolor([size[0]*0.82,0.0],size,shade(0.0),shade(0.3),shade(0.3),shade(0.0));
            }
            // 标题：淡入并从上方落下一点，离场时先淡出
            {
                let appear=ease(opened,0.0,0.4)*closing.map_or(1.0,|(k,_)|1.0-(k*2.0).min(1.0));
                let _alpha=ui.push_style_var(StyleVar::Alpha(appear.max(0.001)));
                let dy=(1.0-appear)*-14.0*s;
                ui.set_window_font_scale(s*0.95);center(ui,mid,oy+32.0*s+dy,&format!("第 {} 幕",run.act),gold);
                ui.set_window_font_scale(s*1.85);center(ui,mid,oy+73.0*s+dy,"立 下 誓 约",gold);
                let subtitle=if !fresh {"二选一 · 本幕生效"}else if count==3 {"三选一 · 誓约整局保留，可以深化"}else{"二选一 · 誓约整局保留"};
                ui.set_window_font_scale(s*0.9);center(ui,mid,oy+127.0*s+dy,subtitle,[0.72,0.66,0.52,1.0]);
                if fresh&&!contract.held.is_empty() {
                    let held=contract.held.iter().map(|o|format!("{} {}",o.kind.name(),LEVELS[usize::from(o.level.min(3))])).collect::<Vec<_>>().join(" · ");
                    ui.set_window_font_scale(s*0.8);center(ui,mid,oy+155.0*s+dy,&format!("已立誓约：{held}"),[0.84,0.74,0.54,1.0]);
                }
            }
            let width=366.0*s;let gap=72.0*s;let top=oy+187.0*s;let height=549.0*s;
            for (i,(art,title,label,boon,bonus,accent)) in cards.iter().enumerate() {
                let x=mid-(width*count as f32+gap*(count as f32-1.0))*0.5+i as f32*(width+gap);
                let selected=self.selection.selected==i;
                let hovered=ready&&ui.is_mouse_hovering_rect([x,top-7.0*s],[x+width,top+height]);
                // 入场：从下方依次升起（略微越过再落回）并淡入；离场：选中的卡上浮淡出，其余下沉淡出
                let start=0.08+i as f64*0.09;
                let (rise,appear)=(back_out(opened,start,0.5),ease(opened,start,0.3));
                let chosen=closing.is_some_and(|(_,p)|p==Pending::Claim(i));
                let (out_y,out_a)=match closing {
                    Some((k,_)) if chosen=>(-30.0*k,1.0-((k-0.35)/0.65).clamp(0.0,1.0)),
                    Some((k,_))=>(90.0*k*k,1.0-(k*1.7).min(1.0)),
                    None=>(0.0,1.0),
                };
                let alpha=appear*out_a;
                if alpha<=0.0 {continue;}
                let _alpha=ui.push_style_var(StyleVar::Alpha(alpha));
                let a8=|a:f32|(a*alpha*255.0) as u8;
                let y=top-if selected{7.0*s}else if hovered{3.0*s}else{0.0}+((1.0-rise)*70.0+out_y)*s;
                let draw=ui.get_window_draw_list();
                // 卡片背后一层柔和的暗影，让卡片从游戏场景里浮出来
                for (spread,a) in [(18.0,0.10),(10.0,0.16),(4.0,0.22)] {
                    let d=spread*s;draw.add_rect([x-d,y-d+6.0*s],[x+width+d,y+height+d+6.0*s],ImColor32::from_rgba(0,0,0,a8(a))).filled(true).rounding(d).build();
                }
                crate::oath_art::card_alpha(&draw,*art,[x,y],[x+width,y+height],if selected{255}else if hovered{225}else{170},a8(1.0));
                if let Some((r,g,b))=accent {
                    draw.add_rect([x-4.0*s,y-4.0*s],[x+width+4.0*s,y+height+4.0*s],ImColor32::from_rgba(*r,*g,*b,a8(if selected{0.9}else{0.6}))).rounding(6.0*s).thickness(2.5*s).build();
                }
                // 确认时选中的卡外扩一圈金光
                if let Some((k,_))=closing.filter(|_|chosen) {
                    let d=(4.0+36.0*k)*s;
                    draw.add_rect([x-d,y-d],[x+width+d,y+height+d],ImColor32::from_rgba(255,226,160,((1.0-k)*230.0) as u8)).rounding(4.0*s).thickness((3.0-2.0*k)*s).build();
                    draw.add_rect([x,y],[x+width,y+height],ImColor32::from_rgba(255,240,205,((1.0-k)*(1.0-k)*120.0) as u8)).filled(true).build();
                }
                if selected {
                    for (offset,a,thickness) in [(3.0,35,9.0),(2.0,80,4.0),(1.0,220,1.5)] {
                        draw.add_rect([x-offset*s,y-offset*s],[x+width+offset*s,y+height+offset*s],ImColor32::from_rgba(225,204,143,a8(a as f32/255.0))).rounding(2.0*s).thickness(thickness*s).build();
                    }
                }
                drop(draw);
                if let Some(label)=label {
                    let (r,g,b)=accent.unwrap_or((236,196,104));
                    ui.set_window_font_scale(s*0.85);
                    let half=ui.calc_text_size(crate::i18n::t(label))[0]*0.5+14.0*s;let (cx,cy)=(x+width*0.5,y+300.0*s);
                    let draw=ui.get_window_draw_list();
                    draw.add_rect([cx-half,cy-3.0*s],[cx+half,cy+ui.text_line_height()+3.0*s],ImColor32::from_rgba(14,10,7,a8(0.88))).filled(true).rounding(11.0*s).build();
                    draw.add_rect([cx-half,cy-3.0*s],[cx+half,cy+ui.text_line_height()+3.0*s],ImColor32::from_rgba(r,g,b,a8(0.86))).rounding(11.0*s).thickness(1.4*s).build();
                    drop(draw);
                    center(ui,cx,cy,label,[f32::from(r)/255.0*0.6+0.4,f32::from(g)/255.0*0.6+0.4,f32::from(b)/255.0*0.6+0.4,1.0]);
                }
                center_fitted(ui,x+width*0.5,y+333.0*s,title,gold,s*1.35,width-40.0*s);
                ui.set_window_font_scale(s*0.95);
                let bonus_y=(401.0+boon.lines().count() as f32*24.0+14.0).max(462.0);
                for (offset,text,color) in [(401.0,boon.as_str(),[0.64,0.83,0.58,1.0]),(bonus_y,bonus.as_str(),gold)] {
                    if text.is_empty(){continue;}
                    center_fitted(ui,x+width*0.5,y+offset*s,text,color,s*0.95,width-40.0*s);
                }
                if selected {ui.set_window_font_scale(s*0.9);center(ui,x+width*0.5,y+height-52.0*s,"已选",gold);}
                ui.set_cursor_pos([x,y]);let _disabled=ui.begin_disabled(!ready);
                if ui.invisible_button(format!("contract-{i}"),[width,height]){self.selection.selected=i;}
            }
            // 按钮与提示：卡片升起后淡入，离场时先淡出
            let controls=ease(opened,0.35,0.3)*closing.map_or(1.0,|(k,_)|1.0-(k*2.0).min(1.0));
            let _controls=ui.push_style_var(StyleVar::Alpha(controls.max(0.001)));
            let buttons_y=oy+768.0*s;
            ui.set_window_font_scale(s);
            let confirm={let _disabled=ui.begin_disabled(!ready);textured_button(ui,"确认誓约",Some(crate::pad::CONFIRM),[mid-170.0*s,buttons_y],[340.0*s,52.0*s],gold)};
            {let origin=ui.window_pos();crate::pad::hints(ui,[origin[0]+mid,origin[1]+buttons_y+80.0*s],0.5,&[(Some(crate::pad::MOVE_X),"切换")],24.0*s,17.0*s,[gold[0],gold[1],gold[2],controls],crate::pad::Tone::Light);}
            if confirm||key(&[Key::Enter,Key::GamepadFaceDown]) {if let Some(index)=self.selection.claim(now,ready){self.selection.closing=Some((now,Pending::Claim(index)));}}
            let skip={let _disabled=ui.begin_disabled(!ready);ui.set_window_font_scale(s*0.85);textured_button(ui,"跳过誓约",Some(crate::pad::BACK),[24.0*s,size[1]-66.0*s],[220.0*s,44.0*s],gold)};
            if (skip||key(&[Key::Escape,Key::GamepadFaceRight]))&&self.selection.claim(now,ready).is_some() {self.selection.closing=Some((now,Pending::Skip));}
            if !crate::oath_art::ready(){ui.set_window_font_scale(s*0.8);center(ui,mid,oy+866.0*s,"誓约贴图缺失，请重启更新后的启动器",[0.91,0.49,0.40,1.0]);}
        });
    }
    pub fn initialize(&mut self,renderer:&mut dyn RenderContext) {
        self.textures.clear();self.retry.clear();self.wanted.clear();self.rare_blue=None;self.rarity_cards=None;self.card=None;
        let path=crate::LOG_PATH.with_file_name("scene-assets").join("reward-art/rare-blue.rgba");
        match std::fs::read(path) {
            Ok(bytes) if bytes.len()==887*1774*4=>self.rare_blue=renderer.load_texture(&bytes,887,1774).ok(),
            _=>crate::log("Blue reward texture missing or invalid"),
        }
        let path=crate::LOG_PATH.with_file_name("scene-assets").join("reward-art/rarity-cards.rgba");
        match std::fs::read(path) {
            Ok(bytes) if bytes.len()==1536*1024*4=>self.rarity_cards=renderer.load_texture(&bytes,1536,1024).ok(),
            _=>crate::log("Reward rarity texture missing or invalid"),
        }
        let card_path=crate::LOG_PATH.with_file_name("scene-assets").join("reward-art/card.rgba");
        match std::fs::read(card_path) {
            Ok(bytes) if bytes.len()==1024*1536*4=>self.card=renderer.load_texture(&bytes,1024,1536).ok(),
            _=>crate::log("Reward card texture missing or invalid"),
        }
        std::thread::spawn(||{LazyLock::force(&DETAILS);LazyLock::force(&RARITIES);});
    }
    pub fn draw(&mut self,ui:&Ui,run:&Run,view:&View) {
        let gift=run.contract.as_ref().filter(|c|c.chosen.is_some()&&!c.gear_done&&!c.deepened);
        let gift_offers:Vec<_>=gift.map(|c|c.gear.iter().copied().map(Reward::Item).collect()).unwrap_or_default();
        let (id,offers)=if gift.is_some(){(usize::MAX,&gift_offers)}else if let Phase::Reward{id,offers}=&run.phase{(*id,offers)}else{return;};
        if offers.is_empty(){return;}
        let now=ui.time();
        self.selection.sync(format!("{}:{id}:{offers:?}",run.seed),now);
        if let Some(receipt)=gift.and_then(|c|c.gift.as_ref()){self.selection.selected=receipt.index;}
        // 已提交、等游戏切走这一页：先不画；2 秒还没切走（提交没生效）就重新显示
        if let Some(at)=self.selection.closed {
            if now-at<2.0 {return;}
            self.selection.closed=None;self.selection.opened=now;self.selection.armed_at=now+0.35;
        }
        // 离场动画播完：提交操作
        if let Some((at,pending))=self.selection.closing.filter(|(at,_)|now-at>=REWARD_OUT) {
            let _=at;
            runtime::submit(match pending {Pending::Claim(i)=>Action::Claim(i),Pending::Gear(i)=>Action::Gear(i),Pending::Skip=>if gift.is_some(){Action::SkipGear}else{Action::KeepCurrency}});
            self.selection.closing=None;self.selection.closed=Some(now);return;
        }
        let closing=self.selection.closing.map(|(at,pending)|(((now-at)/REWARD_OUT).clamp(0.0,1.0) as f32,pending));
        let opened=now-self.selection.opened;
        let ready=view.ready&&!view.busy&&now>=self.selection.armed_at&&closing.is_none();
        let key=|keys:&[Key]|keys.iter().any(|k|ui.is_key_pressed_no_repeat(*k));
        let was_details=self.selection.details;
        if ready&&!self.selection.details&&!self.selection.skip {
            if key(&[Key::A,Key::LeftArrow,Key::GamepadDpadLeft]){self.selection.step(-1,offers.len());}
            if key(&[Key::D,Key::RightArrow,Key::GamepadDpadRight]){self.selection.step(1,offers.len());}
            if key(&[Key::Tab,Key::GamepadFaceUp]){self.selection.details=true;}
        }
        if closing.is_none()&&key(&[Key::Escape,Key::GamepadFaceRight]){if self.selection.details {self.selection.close_details(now);}self.selection.skip=false;}
        if ready&&!self.selection.details&&!self.selection.skip&&key(&[Key::GamepadFaceLeft]) {
            self.selection.skip=true;self.selection.armed_at=now+0.25;
        }
        let size=ui.io().display_size;let scale=(size[0]/1600.0).min(size[1]/900.0);
        let gold=[0.91,0.79,0.53,1.0];let ink=[0.88,0.85,0.76,1.0];
        // 不铺背景图：透出游戏场景，只压一层暗色（详情页文字多，压得更暗）
        let _bg=ui.push_style_color(StyleColor::WindowBg,[0.0,0.0,0.0,0.0]);
        let _border=ui.push_style_color(StyleColor::Border,[0.0,0.0,0.0,0.0]);
        let _text=ui.push_style_color(StyleColor::Text,gold);
        let _button=ui.push_style_color(StyleColor::Button,[0.16,0.14,0.10,1.0]);
        let _hover=ui.push_style_color(StyleColor::ButtonHovered,[0.32,0.26,0.15,1.0]);
        ui.window("战利品##reward").position([0.0,0.0],Condition::Always).size(size,Condition::Always)
            .flags(hudhook::imgui::WindowFlags::NO_NAV)
            .title_bar(false).resizable(false).movable(false).collapsible(false).scroll_bar(false).build(|| {
            ui.set_window_font_scale(scale);
            {
                let draw=ui.get_window_draw_list();let shade=|a:f32|ImColor32::from_rgba(0,0,0,(a*255.0) as u8);
                // 入场第一帧也留一点暗色（完全透明的图形 ImGui 不画，这一帧就什么都没有了）
                let fade=ease(opened,0.0,0.3).max(0.05)*closing.map_or(1.0,|(k,_)|1.0-k);
                let shade=|a:f32|shade(a*fade);
                let base=if self.selection.details {0.75}else{0.45};
                draw.add_rect([0.0,0.0],size,shade(base)).filled(true).build();
                // 上下两端再暗一些（底部是按钮），四周压暗角，卡片所在的中间最亮
                draw.add_rect_filled_multicolor([0.0,0.0],[size[0],size[1]*0.22],shade(0.35),shade(0.35),shade(0.0),shade(0.0));
                draw.add_rect_filled_multicolor([0.0,size[1]*0.7],size,shade(0.0),shade(0.0),shade(0.45),shade(0.45));
                draw.add_rect_filled_multicolor([0.0,0.0],[size[0]*0.18,size[1]],shade(0.3),shade(0.0),shade(0.0),shade(0.3));
                draw.add_rect_filled_multicolor([size[0]*0.82,0.0],size,shade(0.0),shade(0.3),shade(0.3),shade(0.0));
            }
            if self.selection.details {
                let reward=&offers[self.selection.selected];
                let preview=offer_detail(run,id,self.selection.selected,reward);let d=preview.as_ref();
                let left=(size[0]-1360.0*scale)*0.5;
                let top=(size[1]-900.0*scale)*0.5;
                ui.set_window_font_scale(scale*1.45);
                ui.set_cursor_pos([left,top+48.0*scale]);
                let tier=quality(run,reward);let text_color=rarity_color(tier);
                {
                    // 详情页标题：与奖励卡相同的品质特效
                    let font=crate::fancy_text::title_font().map(|f|ui.push_font(f));
                    if font.is_some() {ui.set_window_font_scale(scale*0.94);}
                    let origin=ui.window_pos();let size=ui.current_font_size();
                    let name=d.map_or("奖励详情",|d|d.name.as_str());
                    crate::fancy_text::quality_name(crate::fancy_text::Layer::Window,origin[0]+left,origin[1]+top+48.0*scale,size,name,text_color,tier,0.0,ui.time() as f32);
                    if let Some(font)=font {font.pop();}
                }
                ui.set_window_font_scale(scale);
                let _child=ui.push_style_color(StyleColor::ChildBg,[0.035,0.04,0.035,0.92]);
                ui.set_cursor_pos([left,top+115.0*scale]);
                ui.child_window("物品属性").size([540.0*scale,640.0*scale]).build(|| {
                    ui.set_window_font_scale(scale);
                    if let Some(d)=d {
                        if let Some(texture)=self.icon(d.icon) {
                            ui.set_cursor_pos([150.0*scale,18.0*scale]);
                            hudhook::imgui::Image::new(texture,[240.0*scale,240.0*scale]).build(ui);
                        }
                        ui.set_cursor_pos([24.0*scale,285.0*scale]);
                        let _indent=ui.push_style_var(hudhook::imgui::StyleVar::IndentSpacing(24.0*scale));ui.indent();
                        let _wrap=ui.push_text_wrap_pos_with_pos(516.0*scale);let _cjk=crate::fancy_text::wrap_at(516.0*scale);
                        ui.text_colored(gold,crate::i18n::t("属性"));ui.spacing();
                        let _text=ui.push_style_color(StyleColor::Text,ink);
                        crate::fancy_text::text_wrapped(ui,if d.stats.trim().is_empty(){"—"}else{&d.stats});
                        ui.unindent();
                    } else {crate::fancy_text::text_wrapped(ui,crate::map_ui::reward_description(run,reward));}
                });
                ui.set_cursor_pos([left+580.0*scale,top+115.0*scale]);
                ui.child_window("物品说明").size([780.0*scale,640.0*scale]).build(|| {
                    ui.set_window_font_scale(scale);
                    if key(&[Key::UpArrow,Key::GamepadDpadUp]){ui.set_scroll_y((ui.scroll_y()-80.0*scale).max(0.0));}
                    if key(&[Key::DownArrow,Key::GamepadDpadDown]){ui.set_scroll_y(ui.scroll_y()+80.0*scale);}
                    ui.set_cursor_pos([24.0*scale,20.0*scale]);
                    let _indent=ui.push_style_var(hudhook::imgui::StyleVar::IndentSpacing(24.0*scale));
                    ui.indent();
                    let _wrap=ui.push_text_wrap_pos_with_pos(750.0*scale);let _cjk=crate::fancy_text::wrap_at(750.0*scale);
                    let _text=ui.push_style_color(StyleColor::Text,ink);
                    if let Some(d)=d {
                        if !d.info.trim().is_empty(){ui.text_colored(gold,crate::i18n::t("效果"));ui.spacing();{let _color=ui.push_style_color(StyleColor::Text,text_color);crate::fancy_text::text_wrapped(ui,&d.info);}ui.spacing();ui.separator();ui.spacing();}
                        if matches!(reward,Reward::TalismanBuff(_)){crate::fancy_text::text_wrapped(ui,"本局生效，不占护符栏位");ui.spacing();}
                        ui.text_colored(gold,crate::i18n::t("物品说明"));ui.spacing();
                        if item_id(run,reward).is_some_and(|id|erdtree_tower::affixes::tier(id).is_some()) {
                            if let Some((lore,affix))=d.caption.rsplit_once("\n\n") {
                                crate::fancy_text::text_wrapped(ui,lore);ui.spacing();let _color=ui.push_style_color(StyleColor::Text,text_color);crate::fancy_text::text_wrapped(ui,affix);
                            } else {let _color=ui.push_style_color(StyleColor::Text,text_color);crate::fancy_text::text_wrapped(ui,&d.caption);}
                        } else {crate::fancy_text::text_wrapped(ui,&d.caption);}
                        if !d.skill.trim().is_empty(){ui.spacing();ui.separator();ui.spacing();ui.text_colored(gold,crate::i18n::t("战技"));ui.spacing();crate::fancy_text::text_wrapped(ui,&d.skill);}
                    } else {crate::fancy_text::text_wrapped(ui,crate::map_ui::reward_description(run,reward));}
                    ui.unindent();
                });
                if textured_button(ui,"返回",Some(crate::pad::BACK),[left,top+795.0*scale],[300.0*scale,52.0*scale],gold){self.selection.close_details(now);}
                let origin=ui.window_pos();
                crate::pad::hints(ui,[origin[0]+left+580.0*scale,origin[1]+top+821.0*scale],0.0,&[(None,"滚轮"),(Some(crate::pad::MOVE_Y),"滚动说明")],24.0*scale,17.0*scale,gold,crate::pad::Tone::Light);
                return;
            }
            let width=330.0*scale;let gap=36.0*scale;let height=490.0*scale;
            let left=(size[0]-(width+gap)*offers.len() as f32+gap)*0.5;let top=178.0*scale;
            for (i,reward) in offers.iter().enumerate() {
                let x=left+i as f32*(width+gap);
                let selected=self.selection.selected==i;
                let hover=ready&&!self.selection.details&&!self.selection.skip&&ui.is_mouse_hovering_rect([x,top],[x+width,top+height]);
                // 入场：从下方依次升起（略微越过再落回）并淡入；离场：选中的卡上浮淡出，其余下沉淡出
                let start=0.05+i as f64*0.08;
                let (rise,appear)=(back_out(opened,start,0.5),ease(opened,start,0.3));
                let chosen=closing.is_some_and(|(_,p)|p==Pending::Claim(i)||p==Pending::Gear(i));
                let (out_y,out_a)=match closing {
                    Some((k,_)) if chosen=>(-30.0*k,1.0-((k-0.35)/0.65).clamp(0.0,1.0)),
                    Some((k,_))=>(90.0*k*k,1.0-(k*1.7).min(1.0)),
                    None=>(0.0,1.0),
                };
                let alpha=appear*out_a;
                if alpha<=0.0 {continue;}
                let _alpha=ui.push_style_var(StyleVar::Alpha(alpha));
                let a8=|a:f32|(a*alpha*255.0) as u8;
                let y=top-if selected{7.0*scale}else if hover{3.0*scale}else{0.0}+((1.0-rise)*70.0+out_y)*scale;
                let preview=offer_detail(run,id,i,reward);let detail=preview.as_ref();
                let (category,title,summary)=match reward {
                    Reward::Item(id)=>{
                        let item=erdtree_tower::rewards::lookup(*id);let base=erdtree_tower::affixes::base(*id);let legendary=erdtree_tower::spell_affixes::variant(*id).is_none()&&erdtree_tower::elite::LEGENDARY.contains(&base);
                        let category=item.map_or("物品",|v|if let Some(tier)=erdtree_tower::affixes::tier(*id).filter(|_|v.kind==erdtree_tower::rewards::ItemKind::Weapon){["普通武器","稀有武器","史诗武器","传说武器"][tier as usize]}else if let Some(roll)=erdtree_tower::spirit_affixes::roll_item(run.spirit_affix_seed(),*id){["普通骨灰","稀有骨灰","史诗骨灰","传说骨灰"][usize::from(roll.tier.min(3))]}else if legendary {match v.kind {erdtree_tower::rewards::ItemKind::Sorcery=>"传说魔法",erdtree_tower::rewards::ItemKind::Incantation=>"传说祷告",_=>"传说武器"}}else if erdtree_tower::elite::EPIC.contains(&base){"史诗武器"}else{v.kind.label()});
                        (category,detail.map_or("未知物品".into(),|v|v.name.clone()),detail.map_or(String::new(),card_summary))
                    },
                    Reward::Blessing(_)=>("护符",detail.map_or("护符".into(),|v|v.name.clone()),detail.map_or(String::new(),|v|v.info.clone())),
                    Reward::UpgradeWeapon=>("强化","武器强化".into(),"背包最高等效等级\n再普通 +3 / 失色 +1".into()),
                    Reward::Gold(n)=>("卢恩",format!("{n} 卢恩"),"获得卢恩".into()),
                    Reward::TalismanBuff(_)=>("护符赐福",detail.map_or("护符效果".into(),|v|v.name.clone()),format!("{}\n本局生效，不占护符栏位",detail.map_or("",|v|v.info.as_str()))),
                    Reward::SacredTear=>("强化材料","圣杯滴露 ×1".into(),"圣杯瓶恢复量 +1\n交给服务 NPC 使用，最高 +12".into()),
                    Reward::UpgradeStone=>("强化材料","强化石 ×1".into(),"在营地铁匠或商店\n强化一次武器（追上最高等效等级）\n也可调灵骨灰；可保留".into()),
                    Reward::FlaskCapacity=>("增益","圣杯扩容".into(),"红、蓝瓶上限各 +1\n本局生效，不补瓶".into()),
                    Reward::MemorySlot=>("增益","记忆扩容".into(),"记忆栏位 +1\n魔法与祷告共用，本局生效".into()),
                    Reward::StarStream=>("增益","星流引导".into(),"彗星亚兹勒随视角左右瞄准\n光束保持水平".into()),
                    Reward::Ember(ember)=>("余烬",ember.name().into(),ember.effect().into()),
                    Reward::CustomEmber(id)=>crate::plugin_host::custom_ember(id).map_or_else(
                        ||("余烬",id.clone(),"插件扩展余烬".into()),
                        |e|("余烬",e.name,e.effect),
                    ),
                    Reward::Ammo(id)=>{let (name,info)=erdtree_tower::rewards::ammo(*id).unwrap_or(("弹药",""));("弹药",format!("{name} ×{}",erdtree_tower::rewards::AMMO_QUANTITY),info.replace(" · ","\n"))},
                    Reward::PossessForm(id)=>{
                        let def=erdtree_tower::possess_rewards::lookup(id);
                        let category=if def.is_some_and(|f|f.is_boss()){"变身形态 · 传说"}else{"变身形态 · 史诗"};
                        let name=def.map_or(id.as_str(),|f|f.name).to_owned();
                        (category,name,possess_form_summary(run,id))
                    },
                };
                let tier=quality(run,reward);
                // 余烬：卡面与名字按余烬的品质着色，类别写成“余烬 · 品质”，外加一圈余火色的外框，和普通奖励区分开
                let ember=matches!(reward,Reward::Ember(_)|Reward::CustomEmber(_));
                let quality_color=rarity_color(tier);
                let ember_category=format!("余烬 · {}",["普通","稀有","史诗","传说"][tier.min(3)]);
                // 武器卡：类别后面写上武器种类（“传说武器 · 大剑”）
                let typed=match reward {
                    Reward::Item(id) if erdtree_tower::rewards::lookup(erdtree_tower::affixes::base(*id)).is_some_and(|v|v.kind==erdtree_tower::rewards::ItemKind::Weapon)
                        =>erdtree_tower::weapon_training::type_name(*id).map(|name|format!("{category} · {name}")),
                    _=>None,
                };
                let category=if ember {ember_category.as_str()}else if let Some(typed)=typed.as_ref() {typed.as_str()}else{category};
                if tier>=3 {legendary_bloom(&ui.get_window_draw_list(),[x,y],[x+width,y+height],scale,now as f32+i as f32*1.3,alpha);}
                if let Some(texture)=if tier==1 {self.rare_blue}else{None} {
                    let light=card_light(tier,selected,hover,now);
                    ui.get_window_draw_list().add_image(texture,[x,y],[x+width,y+height])
                        .col(ImColor32::from_rgba(light,light,light,a8(1.0))).build();
                } else if let Some(texture)=self.rarity_cards {
                    let cell=tier.saturating_sub(1) as f32;
                    let light=card_light(tier,selected,hover,now+i as f64*0.4);
                    ui.get_window_draw_list().add_image(texture,[x,y],[x+width,y+height])
                        .uv_min([(cell+0.002)/3.0,0.0]).uv_max([(cell+0.998)/3.0,1.0])
                        .col(ImColor32::from_rgba(light,light,light,a8(1.0))).build();
                } else if let Some(texture)=self.card {
                    let light=if selected{255}else if hover{225}else{172};
                    ui.get_window_draw_list().add_image(texture,[x,y],[x+width,y+height])
                        .col(ImColor32::from_rgba(light,light,light,a8(1.0))).build();
                }
                // 领取时选中的卡外扩一圈金光
                if let Some((k,_))=closing.filter(|_|chosen) {
                    let d=(4.0+36.0*k)*scale;
                    ui.get_window_draw_list().add_rect([x-d,y-d],[x+width+d,y+height+d],ImColor32::from_rgba(255,226,160,((1.0-k)*230.0) as u8)).rounding(4.0*scale).thickness((3.0-2.0*k)*scale).build();
                    ui.get_window_draw_list().add_rect([x,y],[x+width,y+height],ImColor32::from_rgba(255,240,205,((1.0-k)*(1.0-k)*120.0) as u8)).filled(true).build();
                }
                if selected {
                    let draw=ui.get_window_draw_list();
                    for (offset,alpha,thickness) in [(3.0,35,9.0),(2.0,80,4.0),(1.0,220,1.5)] {
                        draw.add_rect([x-offset*scale,y-offset*scale],[x+width+offset*scale,y+height+offset*scale],ImColor32::from_rgba(225,204,143,a8(alpha as f32/255.0))).rounding(2.0*scale).thickness(thickness*scale).build();
                    }
                }
                if ember {
                    let draw=ui.get_window_draw_list();
                    for (offset,alpha,thickness) in [(6.0,40,10.0),(4.0,90,4.0),(2.0,230,2.0)] {
                        draw.add_rect([x-offset*scale,y-offset*scale],[x+width+offset*scale,y+height+offset*scale],ImColor32::from_rgba(236,120,58,a8(alpha as f32/255.0))).rounding(4.0*scale).thickness(thickness*scale).build();
                    }
                }
                if tier>=3 {legendary_frame(&ui.get_window_draw_list(),[x,y],[x+width,y+height],scale,now as f32+i as f32*1.3,alpha);}
                center(ui,x+width*0.5,y+61.0*scale,category,quality_color);
                if let Some(texture)=card_icon(run,reward).and_then(|icon|self.icon(icon)) {
                    let side=175.0*scale;ui.get_window_draw_list().add_image(texture,[x+(width-side)*0.5,y+91.0*scale],[x+(width+side)*0.5,y+266.0*scale]).col(ImColor32::from_rgba(255,255,255,a8(1.0))).build();
                } else {
                    center(ui,x+width*0.5,y+145.0*scale,match reward {Reward::UpgradeWeapon=>"强化",Reward::FlaskCapacity=>"圣杯",Reward::MemorySlot=>"记忆",Reward::StarStream=>"星流",Reward::Ammo(_)=>"弹药",Reward::PossessForm(_)=>"变身",_=>"卢恩"},gold);
                }
                // 物品名、余烬名与变身形态名用标题字体：传说整名金色流光，其他品质的前缀带特效；其他奖励保持原样
                if !ember&&!matches!(reward,Reward::Item(_)|Reward::PossessForm(_)) {
                    ui.set_window_font_scale(scale*1.2);
                    let title_width=ui.calc_text_size(crate::i18n::t(&title))[0];
                    if title_width>width-40.0*scale {ui.set_window_font_scale(scale*1.2*(width-40.0*scale)/title_width);}
                    center(ui,x+width*0.5,y+278.0*scale,&title,quality_color);
                } else {
                    let font=crate::fancy_text::title_font().map(|f|ui.push_font(f));
                    ui.set_window_font_scale(scale*if font.is_some(){0.78}else{1.2});
                    let mut size=ui.current_font_size();
                    let title_width=crate::fancy_text::measure(&title,size);
                    if title_width>width-40.0*scale {size*=(width-40.0*scale)/title_width;}
                    let origin=ui.window_pos();
                    crate::fancy_text::quality_name(crate::fancy_text::Layer::Window,origin[0]+x+width*0.5,origin[1]+y+276.0*scale,size,&title,[quality_color[0],quality_color[1],quality_color[2],quality_color[3]*alpha],tier,0.5,now as f32);
                    if let Some(font)=font {font.pop();}
                }
                let summary_top=y+329.0*scale;
                let summary_bottom=y+height-84.0*scale;
                // 说明放不下时先缩小字号（0.90 → 0.72），仍放不下才在最后一行截断加“…”
                let (mut step,mut max_lines)=(0.0,1usize);
                for font_scale in [0.90f32,0.84,0.78,0.72] {
                    ui.set_window_font_scale(scale*font_scale);
                    step=ui.text_line_height_with_spacing();
                    max_lines=((summary_bottom-summary_top+ui.clone_style().item_spacing[1])/step).floor().max(1.0) as usize;
                    if crate::fancy_text::wrap_lines(&summary,width-80.0*scale,|text|ui.calc_text_size(text)[0]).len()<=max_lines {break;}
                }
                {
                    // 实测用：第一次画卡片说明时记下排版数值（有人反馈一行就被截断）
                    static LOGGED:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
                    if !LOGGED.swap(true,std::sync::atomic::Ordering::Relaxed) {
                        crate::log(format!("Reward card summary layout: scale={scale:.3} area={:.1} step={step:.1} line={:.1} lines={max_lines} font={:.1}",summary_bottom-summary_top,ui.text_line_height(),ui.current_font_size()));
                    }
                }
                for (row,line) in summary_lines(&summary,width-80.0*scale,max_lines,|text|ui.calc_text_size(text)[0]).iter().enumerate() {
                    ui.set_cursor_pos([x+40.0*scale,summary_top+row as f32*step]);
                    ui.text_colored(quality_color,line);
                }
                ui.set_window_font_scale(scale);
                if selected {center(ui,x+width*0.5,y+height-76.0*scale,"已选",gold);}
                ui.set_cursor_pos([x,y]);let _disabled=ui.begin_disabled(!ready||self.selection.details||self.selection.skip);
                if ui.invisible_button(format!("reward-card-{i}"),[width,height]){self.selection.selected=i;}
            }
            let buttons_y=top+height+25.0*scale;
            let controls=ease(opened,0.35,0.3)*closing.map_or(1.0,|(k,_)|1.0-(k*2.0).min(1.0));
            let _controls=ui.push_style_var(StyleVar::Alpha(controls.max(0.001)));
            ui.set_cursor_pos([size[0]*0.5-255.0*scale,buttons_y]);
            let mut confirm=false;
            {let _disabled=ui.begin_disabled(!ready||self.selection.details||self.selection.skip);
                confirm|=textured_button(ui,"领取",Some(crate::pad::CONFIRM),[size[0]*0.5-255.0*scale,buttons_y],[245.0*scale,48.0*scale],gold);
                if textured_button(ui,"详情",Some(crate::pad::Input::new(crate::pad::Pad::Y,"Tab")),[size[0]*0.5+10.0*scale,buttons_y],[245.0*scale,48.0*scale],gold){self.selection.details=true;}
            }
            if !was_details&&!self.selection.details&&!self.selection.skip {confirm|=key(&[Key::Enter,Key::GamepadFaceDown]);}
            if confirm {if let Some(index)=self.selection.claim(now,ready){self.selection.closing=Some((now,if gift.is_some(){Pending::Gear(index)}else{Pending::Claim(index)}));}}
            {let origin=ui.window_pos();crate::pad::hints(ui,[origin[0]+size[0]*0.5,origin[1]+buttons_y+76.0*scale],0.5,&[(Some(crate::pad::MOVE_X),"切换")],24.0*scale,17.0*scale,[gold[0],gold[1],gold[2],controls],crate::pad::Tone::Light);}
            {let _disabled=ui.begin_disabled(!ready||self.selection.details||self.selection.skip);
                ui.set_window_font_scale(scale*0.85);
                if textured_button(ui,"跳过奖励",Some(crate::pad::Input::new(crate::pad::Pad::X,"")),[24.0*scale,size[1]-66.0*scale],[220.0*scale,44.0*scale],gold){self.selection.skip=true;self.selection.armed_at=now+0.25;}
                ui.set_window_font_scale(scale);
            }
            if self.selection.skip {
                ui.set_cursor_pos([size[0]*0.5-220.0*scale,size[1]*0.4]);
                let _child=ui.push_style_color(StyleColor::ChildBg,[0.09,0.095,0.08,1.0]);
                ui.child_window("确认放弃").size([440.0*scale,150.0*scale]).border(true).build(||{
                    crate::fancy_text::text_wrapped(ui,"放弃本次三选一奖励并继续旅程？");
                    if (crate::pad::button(ui,"skip-confirm","确认放弃",Some(crate::pad::CONFIRM),[0.0,0.0])||key(&[Key::Enter,Key::KeypadEnter,Key::GamepadFaceDown]))&&ready&&now>=self.selection.armed_at {self.selection.closing=Some((now,Pending::Skip));self.selection.skip=false;}
                    ui.same_line();if crate::pad::button(ui,"skip-cancel","返回选择",Some(crate::pad::BACK),[0.0,0.0])||(key(&[Key::Escape,Key::GamepadFaceRight])&&now>=self.selection.armed_at){self.selection.skip=false;}
                });
            }
        });
    }
}
/// 纹理按钮：pos 为窗口内坐标；文字左边加按键标签（手柄 / 键盘随最后用的设备切换），文字用当前的字号
fn textured_button(ui:&Ui,label:&str,input:Option<crate::pad::Input>,pos:[f32;2],size:[f32;2],color:[f32;4])->bool {
    ui.set_cursor_pos(pos);
    let clicked=ui.invisible_button(label,size);
    let origin=ui.window_pos();let (min,max)=([origin[0]+pos[0],origin[1]+pos[1]],[origin[0]+pos[0]+size[0],origin[1]+pos[1]+size[1]]);
    crate::oath_art::button_alpha(&ui.get_window_draw_list(),min,max,if ui.is_item_hovered(){255}else{205},(ui.clone_style().alpha*255.0) as u8);
    let scale=ui.current_font_size()/{ui.set_window_font_scale(1.0);ui.current_font_size()};
    crate::pad::label_in(ui,min,max,input,label,color,scale,crate::pad::Tone::Light);
    clicked
}
// wrap_lines translates the complete source before wrapping. Never truncate catalog keys.
fn summary_lines(text:&str,width:f32,max_lines:usize,measure:impl Fn(&str)->f32)->Vec<String> {
    let mut lines=crate::fancy_text::wrap_lines(text,width,&measure);
    let overflow=lines.len()>max_lines;
    lines.truncate(max_lines);
    for (index,line) in lines.iter_mut().enumerate() {
        if (overflow&&index+1==max_lines)||measure(line)>width {
            while !line.is_empty()&&measure(&format!("{}…",line.trim_end()))>width {line.pop();}
            *line=format!("{}…",line.trim_end());
        }
    }
    lines
}
fn center(ui:&Ui,x:f32,y:f32,text:&str,color:[f32;4]) {ui.set_cursor_pos([x-ui.calc_text_size(crate::i18n::t(text))[0]*0.5,y]);ui.text_colored(color,crate::i18n::t(text));}
fn center_fitted(ui:&Ui,x:f32,y:f32,text:&str,color:[f32;4],scale:f32,width:f32) {
    ui.set_window_font_scale(scale);
    let measured=ui.calc_text_size(crate::i18n::t(text))[0];
    if measured>width {ui.set_window_font_scale(scale*width/measured);}
    center(ui,x,y,text,color);
    ui.set_window_font_scale(scale);
}

#[cfg(test)]
pub(crate) fn write_frame(path:&std::path::Path,data:&hudhook::imgui::DrawData,width:i32,height:i32) {
    use std::io::Write;
    let mut file=std::fs::File::create(path).unwrap();writeln!(file,"{width} {height}").unwrap();
    for list in data.draw_lists(){for cmd in list.commands(){if let hudhook::imgui::DrawCmd::Elements{count,cmd_params:p}=cmd {
        writeln!(file,"C {} {} {} {} {}",p.texture_id.id(),p.clip_rect[0],p.clip_rect[1],p.clip_rect[2],p.clip_rect[3]).unwrap();
        for triangle in list.idx_buffer()[p.idx_offset..p.idx_offset+count].chunks_exact(3) {
            write!(file,"T").unwrap();for index in triangle {let v=list.vtx_buffer()[*index as usize+p.vtx_offset];write!(file," {} {} {} {} {} {} {} {}",v.pos[0],v.pos[1],v.uv[0],v.uv[1],v.col[0],v.col[1],v.col[2],v.col[3]).unwrap();}writeln!(file).unwrap();
        }
    }}}
}

#[cfg(test)]
pub fn test_frames(context:&mut hudhook::imgui::Context) {
    crate::oath_art::preview();
    use std::io::Write;
    let output=std::env::var("ERDTREE_UI_PREVIEW").ok().map(std::path::PathBuf::from);
    if let Some(path)=&output {
        std::fs::create_dir_all(path).unwrap();let atlas=context.fonts().build_rgba32_texture();
        std::fs::write(path.join("font.rgba"),atlas.data).unwrap();
        std::fs::write(path.join("font.size"),format!("{} {}",atlas.width,atlas.height)).unwrap();
    }
    let mut run=Run::new(42,erdtree_tower::Class::Samurai);
    run.phase=Phase::Reward{id:0,offers:vec![Reward::Blessing(erdtree_tower::BlessingKind::Vigor),Reward::Item(9000000),Reward::UpgradeWeapon]};
    let mut view=runtime::view().unwrap();view.ready=true;view.busy=false;view.status.clear();
    {
        context.io_mut().config_flags.insert(hudhook::imgui::ConfigFlags::NAV_ENABLE_GAMEPAD);
        context.io_mut().backend_flags.insert(hudhook::imgui::BackendFlags::HAS_GAMEPAD);
        context.io_mut().display_size=[1920.0,1080.0];
        context.io_mut().add_mouse_pos_event([960.0,400.0]);
        for oath in [false,true] {
            let mut pad_run=run.clone();if oath {pad_run.enable_contracts();}
            let draw:fn(&mut Panel,&Ui,&Run,&View)=if oath {Panel::draw_contract}else{Panel::draw};
            let count=if oath{pad_run.contract.as_ref().unwrap().cards().len()}else{3};
            for target in 0..count {
                let mut panel=Panel::default();
                for _ in 0..40 {draw(&mut panel,context.frame(),&pad_run,&view);context.render();}
                let (direction,steps)=if target==count-1 {(Key::GamepadDpadLeft,1)}else{(Key::GamepadDpadRight,target)};
                for _ in 0..steps {
                    context.io_mut().add_key_event(direction,true);draw(&mut panel,context.frame(),&pad_run,&view);context.render();
                    context.io_mut().add_key_event(direction,false);draw(&mut panel,context.frame(),&pad_run,&view);context.render();
                }
                assert_eq!(panel.selection.selected,target);
                context.io_mut().add_key_event(Key::GamepadFaceDown,true);draw(&mut panel,context.frame(),&pad_run,&view);context.render();
                assert_eq!(panel.selection.closing.map(|(_,p)|p),Some(Pending::Claim(target)),"Controller confirm must claim the highlighted card, oath={oath}");
                context.io_mut().add_key_event(Key::GamepadFaceDown,false);draw(&mut panel,context.frame(),&pad_run,&view);context.render();
            }
        }
    }
    let mut panel=Panel::default();
    panel.card=Some(TextureId::new(200003));
    panel.rarity_cards=Some(TextureId::new(200004));
    panel.rare_blue=Some(TextureId::new(200005));
    for (width,height) in [(1280,720),(1920,1080),(3440,1440)] {
        context.io_mut().display_size=[width as f32,height as f32];
    }
    for detail in DETAILS.values(){panel.textures.insert(detail.icon,TextureId::new(detail.icon as usize+1));}
    if let Some(path)=&output {
        let mut talismans=run.clone();
        talismans.phase=Phase::Reward{id:0,offers:[("生命护符",2),("汲灵护符",3),("雷龙爆发护符",3)].into_iter().map(|(name,tier)|Reward::Item(erdtree_tower::talismans::CATALOG.iter().find(|i|i.name.ends_with(name)&&erdtree_tower::talismans::tier(i.id)==Some(tier)).unwrap().id)).collect()};
        context.io_mut().display_size=[1920.0,1080.0];
        for details in [false,true] {
            for _ in 0..4 {panel.draw(context.frame(),&talismans,&view);context.render();panel.selection.selected=1;panel.selection.details=details;}
            panel.draw(context.frame(),&talismans,&view);let data=context.render();
            write_frame(&path.join(if details{"talisman-details-1920.draw"}else{"talismans-1920.draw"}),data,1920,1080);
        }
        let mut colored=run.clone();
        colored.phase=Phase::Reward{id:0,offers:(1..=3).map(|tier|Reward::Item(erdtree_tower::affixes::CATALOG.iter().find(|i|erdtree_tower::affixes::base(i.id)==1000000&&erdtree_tower::affixes::tier(i.id)==Some(tier)&&erdtree_tower::affixes::profile(i.id)==Some(0)).unwrap().id)).collect()};
        context.io_mut().display_size=[1920.0,1080.0];
        for details in [false,true] {
            for _ in 0..4 {panel.draw(context.frame(),&colored,&view);context.render();panel.selection.selected=1;panel.selection.details=details;}
            panel.draw(context.frame(),&colored,&view);let data=context.render();
            write_frame(&path.join(if details{"rarity-details-1920.draw"}else{"rarity-1920.draw"}),data,1920,1080);
        }
    }
    for (width,height) in [(1280,720),(1920,1080),(3440,1440)] {
        context.io_mut().display_size=[width as f32,height as f32];
        let mut elite=Run::new(42,erdtree_tower::Class::Astrologer);
        elite.phase=Phase::Reward{id:0,offers:erdtree_tower::elite::offers(&elite,0)};
        if let Phase::Reward{ref offers,..}=elite.phase {for reward in offers {assert!(item_id(&elite,reward).is_some_and(|id|DETAILS.contains_key(&id)));}}
        for _ in 0..3 {panel.draw(context.frame(),&elite,&view);context.render();}
        panel.draw(context.frame(),&elite,&view);let data=context.render();assert!(data.total_vtx_count>0);
        if width==1920 {if let Some(path)=&output {write_frame(&path.join("elite-1920.draw"),data,width,height);}}
    }
    for (width,height) in [(1280,720),(1920,1080),(3440,1440)] {
        context.io_mut().display_size=[width as f32,height as f32];
        for kind in erdtree_tower::contracts::Kind::ALL {
            let mut contract=Run::new(42,erdtree_tower::Class::Samurai);contract.enable_contracts();
            contract.contract.as_mut().unwrap().offers=vec![kind,erdtree_tower::contracts::Kind::ALL[(kind.index()+1)%erdtree_tower::contracts::Kind::ALL.len()]];
            for _ in 0..3 {panel.draw_contract(context.frame(),&contract,&view);context.render();}
            panel.draw_contract(context.frame(),&contract,&view);let data=context.render();assert!(data.total_vtx_count>0);
            if let Some(path)=&output {write_frame(&path.join(format!("oath-{}-{width}.draw",kind.index())),data,width,height);}
            contract.contract.as_mut().unwrap().choose(0,contract.seed,contract.class).unwrap();
            contract.contract.as_mut().unwrap().peak=24;
            for _ in 0..3 {panel.draw(context.frame(),&contract,&view);context.render();}
            panel.draw(context.frame(),&contract,&view);let data=context.render();assert!(data.total_vtx_count>0);
            if width==1920&&kind==erdtree_tower::contracts::Kind::Mystic {if let Some(path)=&output {write_frame(&path.join("contract-gift-1920.draw"),data,width,height);}}
        }
        use erdtree_tower::contracts::{Kind,Oath,State};
        let mut deepen=Run::new(42,erdtree_tower::Class::Samurai);
        deepen.contract=Some(State::start(deepen.reward_seed(),deepen.class,2,vec![Oath{kind:Kind::Steel,level:1},Oath{kind:Kind::Blood,level:2}],0));
        assert_eq!(deepen.contract.as_ref().unwrap().options(),3);
        for _ in 0..3 {panel.draw_contract(context.frame(),&deepen,&view);context.render();}
        panel.draw_contract(context.frame(),&deepen,&view);let data=context.render();assert!(data.total_vtx_count>0);
        if let Some(path)=&output {write_frame(&path.join(format!("oath-deepen-{width}.draw")),data,width,height);}
        let seed=deepen.reward_seed();deepen.contract.as_mut().unwrap().choose(2,seed,deepen.class).unwrap();
        panel.draw(context.frame(),&deepen,&view);context.render();
    }
    if let Some(path)=&output {
        use erdtree_tower::contracts::Kind;
        let mut screenshot=Run::new(42,erdtree_tower::Class::Samurai);screenshot.enable_contracts();
        screenshot.contract.as_mut().unwrap().offers=vec![Kind::Mystic,Kind::Execution,Kind::Ascetic];
        context.io_mut().display_size=[1920.0,1080.0];
        let mut panel=Panel::default();
        for _ in 0..120 {panel.draw_contract(context.frame(),&screenshot,&view);context.render();}
        panel.draw_contract(context.frame(),&screenshot,&view);let data=context.render();
        assert!(data.total_vtx_count>400,"Oath cards must be visible after their entrance animation");
        write_frame(&path.join("oath-screenshot-1920.draw"),data,1920,1080);
    }
    run.phase=Phase::Reward{id:0,offers:vec![Reward::Item(1000000),Reward::Item(erdtree_tower::elite::EPIC[0]),Reward::Item(2140000)]};
    for (width,height,details) in [(1280,720,false),(1280,720,true),(1920,1080,false),(1920,1080,true),(3440,1440,false),(3440,1440,true)] {
        context.io_mut().display_size=[width as f32,height as f32];
        for _ in 0..24 {
            panel.draw(context.frame(),&run,&view);context.render();
            panel.selection.selected=1;panel.selection.details=details;
        }
        panel.draw(context.frame(),&run,&view);
        let data=context.render();assert!(data.total_vtx_count>0);
        if let Some(path)=&output {
            let mut f=std::fs::File::create(path.join(format!("{width}-{height}-{details}.draw"))).unwrap();
            writeln!(f,"{width} {height}").unwrap();
            for list in data.draw_lists(){for command in list.commands(){if let hudhook::imgui::DrawCmd::Elements{count,cmd_params:p}=command {
                writeln!(f,"C {} {} {} {} {}",p.texture_id.id(),p.clip_rect[0],p.clip_rect[1],p.clip_rect[2],p.clip_rect[3]).unwrap();
                for triangle in list.idx_buffer()[p.idx_offset..p.idx_offset+count].chunks_exact(3) {
                    write!(f,"T").unwrap();for index in triangle {let v=list.vtx_buffer()[*index as usize+p.vtx_offset];write!(f," {} {} {} {} {} {} {} {}",v.pos[0],v.pos[1],v.uv[0],v.uv[1],v.col[0],v.col[1],v.col[2],v.col[3]).unwrap();}writeln!(f).unwrap();
                }
            }}}
        }
    }
}

#[repr(C)]
#[derive(Default)]
struct Gamepad {buttons:u16,left_trigger:u8,right_trigger:u8,lx:i16,ly:i16,rx:i16,ry:i16}
#[repr(C)]
#[derive(Default)]
struct PadState {packet:u32,pad:Gamepad}
#[link(name="xinput1_4",kind="raw-dylib")]
unsafe extern "system" {fn XInputGetState(index:u32,state:*mut PadState)->u32;}
fn stick(value:i16)->f32 {
    let value=value as f32;
    if value.abs()<=8000.0 {0.0}else{value.signum()*((value.abs()-8000.0)/24767.0).min(1.0)}
}
fn pad_direction(pad:&Gamepad,mask:u16,map:bool)->bool {
    pad.buttons&mask!=0 || !map&&match mask {1=>stick(pad.ly)>0.5,2=>stick(pad.ly)< -0.5,4=>stick(pad.lx)< -0.5,8=>stick(pad.lx)>0.5,_=>false}
}
#[derive(Default)]
struct MapPointer {position:Option<[f32;2]>,physical:Option<[i32;2]>}
impl MapPointer {
    fn step(&mut self,active:bool,physical:Option<[i32;2]>,mouse:[f32;2],size:[f32;2],motion:[f32;2],dt:f32)->Option<[f32;2]> {
        if !active {*self=Self::default();return None;}
        if physical.zip(self.physical).is_some_and(|(now,old)|now!=old) {self.position=None;}
        self.physical=physical;
        let moving=motion.iter().any(|&value|value!=0.0);
        if !moving&&self.position.is_none(){return None;}
        let old=self.position.unwrap_or(mouse);
        let point=std::array::from_fn(|axis| {
            let end=(size[axis]-1.0).max(0.0);
            let start=if old[axis].is_finite()&&old[axis]>=0.0 {old[axis]}else{end*0.5};
            (start+motion[axis].clamp(-1.0,1.0)*700.0*dt.clamp(0.0,0.05)).clamp(0.0,end)
        });
        self.position=Some(point);Some(point)
    }
}
thread_local! {static MAP_POINTER:std::cell::RefCell<MapPointer>=std::cell::RefCell::new(MapPointer::default());}
#[derive(Default)]
struct MapConfirm {active:bool,down:bool,pressed:bool}
impl MapConfirm {
    fn update(&mut self,active:bool,down:bool) {
        self.pressed=active&&self.active&&down&&!self.down;
        self.active=active;self.down=down;
    }
}
thread_local! {static MAP_CONFIRM:std::cell::RefCell<MapConfirm>=std::cell::RefCell::new(MapConfirm::default());}
pub fn map_command()->Option<(Option<[f32;2]>,bool)> {
    MAP_CONFIRM.with(|state|{let state=state.borrow();state.active.then(||(MAP_POINTER.with(|p|p.borrow().position),state.pressed))})
}
thread_local! {static PAD_RETRY:std::cell::Cell<[Option<std::time::Instant>;4]>=const {std::cell::Cell::new([None;4])};}
pub fn poll_pad(io:&mut Io,active:bool,map:bool) {
    let mut state=PadState::default();let mut found=false;
    if active {PAD_RETRY.with(|retry| {
        let mut slots=retry.get();let now=std::time::Instant::now();
        for i in 0..4 {
            if slots[i].is_some_and(|at|now<at){continue;}
            match unsafe{XInputGetState(i as u32,&mut state)} {0=>{slots[i]=None;found=true;break;},1167=>slots[i]=Some(now+std::time::Duration::from_secs(2)),_=>slots[i]=None}
        }
        retry.set(slots);
    });}
    feed_pad(io,&state.pad,found,map);
}
fn feed_pad(io:&mut Io,pad:&Gamepad,found:bool,map:bool) {
    //[fix] 地图界面右摇杆是当鼠标用的，那上面按「鼠标」算，不算手柄输入（否则一推摇杆箭头就闪没）。
    if found&&!map&&(pad.buttons!=0||pad.left_trigger>48||pad.right_trigger>48||stick(pad.lx).abs()>0.4||stick(pad.ly).abs()>0.4||stick(pad.rx).abs()>0.4||stick(pad.ry).abs()>0.4) {crate::input::note_pad();}
    MAP_CONFIRM.with(|state|state.borrow_mut().update(found&&map,found&&pad.buttons&0x1000!=0));
    io.backend_flags.set(hudhook::imgui::BackendFlags::HAS_GAMEPAD,found);
    for (key,mask) in [(Key::GamepadDpadUp,1),(Key::GamepadDpadDown,2),(Key::GamepadDpadLeft,4),(Key::GamepadDpadRight,8),(Key::GamepadFaceDown,0x1000),(Key::GamepadFaceRight,0x2000),(Key::GamepadFaceLeft,0x4000),(Key::GamepadFaceUp,0x8000),(Key::GamepadBack,0x20),(Key::GamepadL1,0x100),(Key::GamepadR1,0x200)] {
        io.add_key_event(key,found&&pad_direction(pad,mask,map));
    }
    for (key,down) in [(Key::GamepadL2,pad.left_trigger>48),(Key::GamepadR2,pad.right_trigger>48),(Key::GamepadL3,pad.buttons&0x40!=0),(Key::GamepadR3,pad.buttons&0x80!=0)] {io.add_key_event(key,found&&down);}
    if !found||!map {MAP_POINTER.with(|state|*state.borrow_mut()=MapPointer::default());}
    if found&&map {
        let button=|mask|if pad.buttons&mask!=0 {1.0}else{0.0};
        let x=stick(pad.lx)+button(8)-button(4);
        let y= -stick(pad.ly)+button(2)-button(1);
        //[fix] 地图上一直要箭头：右摇杆/十字键在推虚拟指针，跟鼠标一样算。
        crate::input::note_mouse();
        let point=MAP_POINTER.with(|state|state.borrow_mut().step(true,crate::input::desktop_pointer(),io.mouse_pos,io.display_size,[x,y],io.delta_time));
        if let Some(point)=point {io.add_mouse_pos_event(point);}
        let scroll=stick(pad.ry)+button(0x100)-button(0x200);
        if scroll!=0.0 {io.add_mouse_wheel_event([0.0,scroll.clamp(-1.0,1.0)*8.0*io.delta_time.clamp(0.0,0.05)]);}
    }
}

#[cfg(test)]
pub fn test_map_pad(io:&mut Io,point:[f32;2],down:bool) {
    MAP_POINTER.with(|state|state.borrow_mut().position=Some(point));
    feed_pad(io,&Gamepad{buttons:if down {0x1000}else{0},..Default::default()},true,true);
}
#[cfg(test)]
pub fn test_pad_frames(context:&mut hudhook::imgui::Context) {
    for key in [Key::GamepadDpadRight,Key::GamepadFaceDown,Key::GamepadFaceLeft,Key::GamepadFaceUp,Key::GamepadFaceRight,Key::GamepadL2,Key::GamepadR2,Key::GamepadL3,Key::GamepadR3] {
        let mask=match key {Key::GamepadDpadRight=>8,Key::GamepadFaceDown=>0x1000,Key::GamepadFaceLeft=>0x4000,Key::GamepadFaceUp=>0x8000,Key::GamepadL3=>0x40,Key::GamepadR3=>0x80,Key::GamepadL2|Key::GamepadR2=>0,_=>0x2000};
        feed_pad(context.io_mut(),&Gamepad::default(),false,false);
        context.frame();context.render();
        feed_pad(context.io_mut(),&Gamepad{buttons:mask,left_trigger:if key==Key::GamepadL2 {255}else{0},right_trigger:if key==Key::GamepadR2 {255}else{0},..Default::default()},true,false);
        assert!(context.frame().is_key_pressed_no_repeat(key),"Controller key lost during ImGui NewFrame: {key:?}");
        context.render();
        feed_pad(context.io_mut(),&Gamepad{buttons:mask,left_trigger:if key==Key::GamepadL2 {255}else{0},right_trigger:if key==Key::GamepadR2 {255}else{0},..Default::default()},true,false);
        assert!(!context.frame().is_key_pressed_no_repeat(key),"Held button repeated unexpectedly");context.render();
        feed_pad(context.io_mut(),&Gamepad::default(),false,false);
        assert!(!context.frame().is_key_down(key),"Disconnected controller left a stuck button");context.render();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shared_cards_fall_back_without_aliasing_profile_equipment() {
        use super::{Path,icon_data};
        let profile=Path::new("base/expansions/erte-convergence/scene-assets/reward-icons");
        let root=Path::new("base/scene-assets/reward-icons");
        let lookup=|p:&Path|p.parent().filter(|d|*d==root).map(|_|true);
        assert_eq!(icon_data(profile,990086,lookup),Some(true));
        assert_eq!(icon_data(profile,990086,|_|Some(false)),Some(false));
        for id in [5040,989999,990105,2000000] {assert_eq!(icon_data(profile,id,lookup),None);}
        assert_eq!(super::shared_icon_root(root),None);
    }

    #[test]
    fn texture_retry_waits_and_recovers_without_resubmitting_uploaded_icons() {
        use super::{Panel,Path,TextureId,Instant};
        let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("../scene-assets/reward-icons");
        let mut panel=Panel::default();
        let icon=990086;
        panel.icon(icon);panel.icon(icon);
        assert_eq!(panel.wanted,[icon]);
        panel.upload_icons(&root,Instant::now(),|_,_|Err("temporary"));
        panel.icon(icon);
        assert!(panel.wanted.is_empty());
        panel.retry.get_mut(&icon).unwrap().0=Instant::now();
        panel.icon(icon);
        panel.upload_icons(&root,Instant::now(),|bytes,side|{
            assert_eq!((bytes.len(),side),(160*160*4,160));
            Ok::<_,()>(TextureId::new(72))
        });
        assert!(panel.retry.is_empty());
        assert_eq!(panel.icon(icon),Some(TextureId::new(72)));
        assert!(panel.wanted.is_empty());
    }

    #[test]
    fn legacy_erte_descriptions_only_replace_matching_weapons_and_skills() {
        let axe = "熔岩火浆\n战技：熔岩火浆 侍奉火山官邸的骑士们使用的战技。";
        let spear = "恶意气息\n专用战技：恶意气息 高举展翼大角，招来恶意气息的战技。";
        for (name, old) in [("恶魔大斧", axe), ("幽儿希卡枪", spear)] {
            let expect = include_str!("../../extensions/import/ErteChinese.tsv").lines()
                .find(|row| row.split('\t').nth(3) == Some(name)).unwrap()
                .split('\t').nth(6).unwrap().replace("\\n", "\n");
            for prefix in ["", "普通·", "稀有·", "史诗·", "传说·"] {
                assert_eq!(super::legacy_erte_skill(&format!("{prefix}{name}"), old), Some(expect.as_str()));
            }
            assert_eq!(super::legacy_erte_skill(name, &expect), None);
        }
        assert_eq!(super::legacy_erte_skill("展翼大角", spear), None);
        assert_eq!(super::legacy_erte_skill("恶魔大斧", spear), None);
    }

    #[test]
    fn missing_or_truncated_emblems_only_affect_their_own_icons() {
        use erdtree_tower::embers::Ember;
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../scene-assets/reward-icons");
        let ids=super::available_emblems(|id|match id {
            990084=>None,
            990085=>Some(102399),
            _=>Some(std::fs::metadata(root.join(format!("{id}.rgba"))).unwrap().len()),
        });
        for ember in Ember::ALL.into_iter().chain([Ember::Stride]) {
            let id=super::EMBER_EMBLEMS+ember.emblem_index() as u32;
            assert_eq!(ids.contains(&id),!matches!(id,990084|990085),"{ember:?}");
        }
        let mut art=std::collections::HashSet::new();
        let mut native=std::collections::HashSet::new();
        for ember in Ember::ALL {
            assert!(native.insert(ember.icon_index()));
            assert!(matches!(ember.icon_index(),0..=69|81..=99));
            let bytes=std::fs::read(root.join(format!("{}.rgba",super::EMBER_EMBLEMS+ember.emblem_index() as u32))).unwrap();
            assert_eq!(bytes.len(),160*160*4);
            assert!(art.insert(bytes),"{ember:?} duplicates another emblem");
        }
        assert!([990017,990027,990044].iter().all(|id|ids.contains(id)));
    }
    #[test]
    fn fool_card_art_is_unique_and_ready() {
        use erdtree_tower::embers::Ember;
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../scene-assets/reward-icons");
        let mut icons=std::collections::HashSet::new();
        for ember in Ember::ALL {
            let index=ember.emblem_index() as u32;
            if !(62..=76).contains(&index) {continue;}
            let bytes=std::fs::read(root.join(format!("{}.rgba",super::EMBER_EMBLEMS+index))).unwrap();
            assert_eq!(bytes.len(),160*160*4);
            assert!(bytes.chunks_exact(4).any(|pixel|pixel[3]>200));
            assert!(icons.insert(bytes),"{ember:?} duplicates another card");
        }
        assert_eq!(icons.len(),15);
    }
    // ImGui and the selected language are process-global; run this test separately.
    #[test]
    #[ignore = "run explicitly with --ignored --test-threads=1; optional ERDTREE_CARD_PREVIEW exports frames"]
    fn localized_card_summaries_translate_before_clipping() {
        use super::*;
        use erdtree_tower::{embers::Ember,localization::{self,Language}};
        use hudhook::imgui::{Context,FontConfig,FontGlyphRanges,FontSource};
        struct RestoreLanguage(bool);
        impl Drop for RestoreLanguage {fn drop(&mut self){localization::set(if self.0 {Language::English} else {Language::Chinese});}}
        let _restore=RestoreLanguage(localization::english());
        let mut ctx=Context::create();ctx.set_ini_filename(None);ctx.io_mut().delta_time=1.0/60.0;
        ctx.fonts().add_font(&[FontSource::TtfData{data:include_bytes!("../../scene-assets/fonts/TowerSerif-Regular.otf"),size_pixels:20.0,
            config:Some(FontConfig{glyph_ranges:FontGlyphRanges::chinese_full(),..Default::default()})}]);
        let output=std::env::var_os("ERDTREE_CARD_PREVIEW").map(std::path::PathBuf::from);
        let atlas=ctx.fonts().build_rgba32_texture();
        if let Some(path)=&output {
            std::fs::create_dir_all(path).unwrap();std::fs::write(path.join("font.rgba"),atlas.data).unwrap();
            std::fs::write(path.join("font.size"),format!("{} {}",atlas.width,atlas.height)).unwrap();
        }
        let harvest=Ember::Harvest.effect();
        assert_eq!(localization::translate_en(&harvest),"Critical kills raise max HP:\nnormal 2%, elite 5%, boss 10%");
        for language in [Language::English,Language::Chinese] {
            localization::set(language);
            for (width,height) in [(1280,720),(1920,1080),(2560,1440),(3840,2160)] {
                ctx.io_mut().display_size=[width as f32,height as f32];
                let ui=ctx.frame();
                ui.window("card-summary-test").build(|| {
                    let scale=(width as f32/1600.0).min(height as f32/900.0);
                    ui.set_window_font_scale(scale*0.90);
                    let measure=|text:&str|ui.calc_text_size(text)[0];
                    let available=250.0*scale;
                    let step=ui.text_line_height_with_spacing();
                    let count=((77.0*scale+ui.clone_style().item_spacing[1])/step).floor() as usize;
                    for ember in Ember::ALL.into_iter().chain([Ember::Stride]) {
                        let source=ember.effect();
                        let full=crate::fancy_text::wrap_lines(&source,available,measure);
                        let clipped=summary_lines(&source,available,count,measure);
                        assert!(!clipped.is_empty()&&clipped.len()<=count,"{ember:?}");
                        assert!((clipped.len()-1) as f32*step+ui.text_line_height()<=77.0*scale+0.1);
                        for line in &clipped {
                            assert!(measure(line)<=available+0.1,"{ember:?}: {line}");
                            if language==Language::English {assert!(!line.chars().any(|c|('\u{3400}'..='\u{9fff}').contains(&c)),"{ember:?}: {line}");}
                        }
                        if full.len()>count {assert!(clipped.last().unwrap().ends_with('…'));}
                        else {assert_eq!(clipped,full);}
                        let prefix=clipped.join(" ");let source=full.join(" ");
                        assert!(source.starts_with(prefix.trim_end_matches('…')),"{ember:?}: {prefix}");
                    }
                    assert_eq!(summary_lines("",available,count,measure),vec![""]);
                    let long="x".repeat(200);let clipped=summary_lines(&long,available,count,measure);
                    assert!(clipped[0].ends_with('…')&&measure(&clipped[0])<=available);
                });
                ctx.render();
            }
            if let Some(path)=&output {
                crate::oath_art::preview();
                ctx.io_mut().display_size=[1920.0,1080.0];
                let mut run=Run::new(42,erdtree_tower::Class::Samurai);
                run.phase=Phase::Reward{id:0,offers:vec![Reward::Ember(Ember::Harvest),Reward::Ember(Ember::Bloodlord),Reward::Ember(Ember::FrostShackle)]};
                let mut view=runtime::view().unwrap();view.ready=true;view.busy=false;
                let mut panel=Panel::default();panel.card=Some(TextureId::new(200003));panel.rarity_cards=Some(TextureId::new(200004));panel.rare_blue=Some(TextureId::new(200005));
                for ember in [Ember::Harvest,Ember::Bloodlord,Ember::FrostShackle] {if let Some(icon)=ember_icon(ember){panel.textures.insert(icon,TextureId::new(icon as usize+1));}}
                for _ in 0..120 {panel.draw(ctx.frame(),&run,&view);ctx.render();}
                panel.draw(ctx.frame(),&run,&view);write_frame(&path.join(format!("cards-{}.draw",language.id())),ctx.render(),1920,1080);
                panel.selection.details=true;
                for _ in 0..3 {panel.draw(ctx.frame(),&run,&view);ctx.render();}
                panel.draw(ctx.frame(),&run,&view);write_frame(&path.join(format!("details-{}.draw",language.id())),ctx.render(),1920,1080);
            }
        }
    }
    #[test]
    fn special_rewards_have_their_own_card_icons() {
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../scene-assets/reward-icons");
        for index in 0..5 {assert_eq!(std::fs::metadata(root.join(format!("{}.rgba",super::EXTRA_ICONS+index))).map(|m|m.len()).unwrap_or(0),160*160*4);}
    }
    #[test]
    fn talisman_variants_have_chinese_details_icons_and_matching_rarity() {
        for item in erdtree_tower::talismans::CATALOG.iter() {
            let d=&DETAILS[&item.id];assert_eq!(d.name,item.name);assert!(!d.info.is_empty()&&!d.caption.is_empty());
            assert_eq!(item_quality(item.id),erdtree_tower::talismans::tier(item.id).unwrap());
            assert_eq!(std::fs::metadata(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../scene-assets/reward-icons").join(format!("{}.rgba",d.icon))).unwrap().len(),102400);
        }
    }
    #[test]
    fn no_detail_shows_the_dlc_dummy_placeholder() {
        assert!(DETAILS.values().all(|d|!d.skill.contains("DLC dummy")&&!d.info.contains("DLC dummy")));
    }
    #[test]
    fn fixed_skill_crossbows_keep_their_real_description() {
        let run=Run::new(42,erdtree_tower::Class::Samurai);
        for id in [43000000,44000000] {
            assert!(!crate::random_ashes::eligible(id));
            let detail=offer_detail(&run,3,0,&Reward::Item(id)).unwrap();
            assert!(!detail.skill.is_empty());assert!(!detail.skill.contains("获得时独立随机"));
            assert_eq!(detail.skill,DETAILS[&id].skill);
        }
    }
    #[test]
    fn card_and_details_show_the_same_gem_used_by_delivery() {
        let mut run=Run::new(42,erdtree_tower::Class::Samurai);
        run.embers.push(erdtree_tower::embers::Ember::AshLegacy);
        for (node,slot,id) in [(3,0,1000000),(3,1,1000000),(usize::MAX,2,33000000)] {
            let d=offer_detail(&run,node,slot,&Reward::Item(id)).unwrap();
            let gem=crate::random_ashes::preview(&run,node,slot,id);
            let (name,description)=crate::random_ashes::description(gem).unwrap();
            assert_eq!(d.skill,format!("{name}\n{}",description.replace("\\n","\n")));
            assert!(card_summary(&d).contains(name));
        }
    }
    #[test]
    fn equipment_palette_is_distinct_opaque_and_matches_native_hex_colors() {
        let colors:Vec<_>=(0..4).map(super::rarity_color).collect();
        assert!(colors.iter().all(|c|c[3]==1.0&&c.iter().all(|v|(0.0..=1.0).contains(v))));
        for i in 0..4 {for j in i+1..4 {assert_ne!(colors[i],colors[j]);}}
        assert_eq!(super::rarity_color(99),colors[3]);
        assert!(colors[1][2]>colors[1][0]);
        assert!(colors[2][0]>colors[2][1]&&colors[2][2]>colors[2][1]);
        assert!(colors[3][0]>colors[3][2]);
    }
    use super::*;
    #[test]
    fn map_confirm_requires_new_press_and_does_not_carry_from_rewards() {
        let mut state=MapConfirm::default();
        state.update(false,true);state.update(true,true);assert!(!state.pressed);
        state.update(true,false);state.update(true,true);assert!(state.pressed);
        state.update(true,true);assert!(!state.pressed);
        state.update(false,false);assert!(!state.pressed);
    }
    #[test]
    fn map_pointer_accumulates_and_stays_put_until_real_mouse_moves() {
        let mut cursor=MapPointer::default();
        let physical=Some([100,100]);let mouse=[100.0,100.0];let size=[1920.0,1080.0];
        let first=cursor.step(true,physical,mouse,size,[1.0,0.0],0.02).unwrap();
        let second=cursor.step(true,physical,mouse,size,[1.0,0.0],0.02).unwrap();
        assert!(second[0]>first[0]);
        for _ in 0..60 {assert_eq!(cursor.step(true,physical,mouse,size,[0.0,0.0],0.02),Some(second));}
        assert_eq!(cursor.step(true,Some([101,100]),mouse,size,[0.0,0.0],0.02),None);
        assert_eq!(cursor.step(true,physical,[1918.0,1079.0],size,[1.0,1.0],0.02),Some([1919.0,1079.0]));
        assert_eq!(cursor.step(false,physical,mouse,size,[0.0,0.0],0.02),None);
        assert!(cursor.position.is_none());
    }
    #[test]
    fn controller_deadzone_and_card_navigation_do_not_conflict_with_map_cursor() {
        for value in [-8000,0,8000] {assert_eq!(stick(value),0.0);}
        assert_eq!(stick(i16::MIN),-1.0);assert_eq!(stick(i16::MAX),1.0);
        let pad=Gamepad{lx:i16::MAX,ly:i16::MIN,..Default::default()};
        assert!(pad_direction(&pad,8,false));assert!(pad_direction(&pad,2,false));
        assert!(!pad_direction(&pad,8,true));assert!(!pad_direction(&pad,0x1000,false));
        let pad=Gamepad{buttons:0x4004,..Default::default()};
        assert!(pad_direction(&pad,4,true));assert!(pad_direction(&pad,0x4000,false));
    }
    #[test]
    fn reward_quality_covers_all_details_and_legendary_animation_is_bounded() {
        assert!(DETAILS.keys().all(|id|RARITIES.contains_key(&erdtree_tower::rewards::spirit_base(*id))));
        let run=Run::new(42,erdtree_tower::Class::Samurai);
        assert_eq!(quality(&run,&Reward::Gold(100)),0);
        assert_eq!(quality(&run,&Reward::StarStream),2);
        let icon=card_icon(&run,&Reward::StarStream).unwrap();
        assert_eq!(icon,DETAILS[&(0x40000000|4200)].icon);
        assert_eq!(item_id(&run,&Reward::StarStream),None);
        assert_eq!(std::fs::metadata(format!("../scene-assets/reward-icons/{icon}.rgba")).unwrap().len(),160*160*4);
        assert_eq!(quality(&run,&Reward::Item(1000000)),1);
        for id in erdtree_tower::elite::EPIC.iter(){assert_eq!(quality(&run,&Reward::Item(*id)),2);}
        for id in erdtree_tower::elite::LEGENDARY {assert_eq!(quality(&run,&Reward::Item(*id)),3);}
        for selected in [false,true] {for tier in 0..4 {
            let lights:Vec<_>=(0..100).map(|i|card_light(tier,selected,false,i as f64/20.0)).collect();
            assert!(lights.iter().all(|v|*v>=135));
            assert_eq!(lights.iter().min()!=lights.iter().max(),tier==3);
        }}
        assert_eq!(std::fs::metadata("../scene-assets/reward-art/rarity-cards.rgba").unwrap().len(),1536*1024*4);
        assert_eq!(std::fs::metadata("../scene-assets/reward-art/rare-blue.rgba").unwrap().len(),887*1774*4);
    }
    #[test]
    fn all_possess_forms_match_catalog_and_have_verified_icons() {
        let forms = crate::possess::forms();
        let catalog = erdtree_tower::possess_rewards::CATALOG;
        assert_eq!(forms.len(), catalog.len(), "native FORMS and core CATALOG must stay in 1:1 sync");
        let run = Run::new_personal(1, erdtree_tower::Class::Samurai, 2);
        let icon_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../scene-assets/reward-icons");
        for form in forms {
            let def = erdtree_tower::possess_rewards::lookup(form.id)
                .unwrap_or_else(|| panic!("missing core possess reward entry for {}", form.id));
            assert_eq!(def.model, form.model, "model mismatch for {}", form.id);
            assert_eq!(def.dlc, form.dlc, "dlc mismatch for {}", form.id);
            assert_eq!(def.name, form.name, "name mismatch for {}", form.id);
            let reward = Reward::PossessForm(form.id.to_owned());
            let icon = card_icon(&run, &reward)
                .unwrap_or_else(|| panic!("missing reward card icon for {}", form.id));
            let rgba = icon_dir.join(format!("{icon}.rgba"));
            assert!(rgba.is_file(), "missing icon rgba file {} for {}", rgba.display(), form.id);
            let detail = offer_detail(&run, 0, 0, &reward).unwrap();
            assert_eq!(detail.icon, icon);
            assert_eq!(detail.name, form.name);
            assert!(!detail.info.is_empty() && !detail.caption.is_empty() && !detail.skill.is_empty());
        }
    }
    #[test]
    fn returning_from_details_preserves_selection_and_debounces_claim() {
        let mut s=Selection::default();s.sync("reward".into(),1.0);s.selected=2;s.details=true;
        s.close_details(2.0);
        assert_eq!(s.selected,2);assert!(!s.details);
        assert_eq!(s.claim(2.0,true),None);assert_eq!(s.claim(2.2,true),None);
        assert_eq!(s.claim(2.26,true),Some(2));
    }
    #[test]
    fn generated_reward_card_has_complete_rgba_pixels() {
        assert_eq!(std::fs::metadata("../scene-assets/reward-art/card.rgba").unwrap().len(),1024*1536*4);
    }
    #[test]
    fn selection_requires_confirmation_and_blocks_entry_click_and_detail_confirmation() {
        let mut s=Selection::default();s.sync("a".into(),1.0);
        assert_eq!(s.claim(1.1,true),None);s.step(-1,3);assert_eq!(s.selected,2);
        s.details=true;assert_eq!(s.claim(2.0,true),None);s.details=false;
        assert_eq!(s.claim(2.0,false),None);assert_eq!(s.claim(2.0,true),Some(2));
        assert_eq!(s.claim(2.1,true),None);s.sync("b".into(),3.0);assert_eq!(s.selected,0);
    }
    #[test]
    fn every_offered_item_and_talisman_has_native_description() {
        for item in erdtree_tower::rewards::CATALOG.iter(){assert!(!DETAILS[&item.id].caption.is_empty());}
        for kind in erdtree_tower::BlessingKind::ALL {for level in 1..=3 {assert!(!DETAILS[&(0x20000000|crate::blessings::talisman(kind,level).0)].caption.is_empty());}}
        let katana=&DETAILS[&9000000];assert_eq!(katana.name,"打刀");assert!(katana.stats.contains("属性要求：无"));assert!(!katana.skill.trim().is_empty());
        for item in erdtree_tower::rewards::CATALOG.iter().filter(|i|i.kind==erdtree_tower::rewards::ItemKind::Spirit) {assert!(DETAILS[&item.id].stats.contains("0 专注值、0 生命值"));}
    }
    #[test]
    fn staff_in_name_does_not_make_a_melee_weapon_a_catalyst() {
        for id in [2210000,11110000,12200000,23010000,23070000,23140000] {
            let summary=card_summary(&DETAILS[&id]);
            assert!(summary.starts_with("战技："),"{}: {summary}",DETAILS[&id].name);
        }
        assert!(card_summary(&DETAILS[&33000000]).contains("施展魔法"));
        assert!(card_summary(&DETAILS[&34000000]).contains("施展祷告"));
    }
}
/// 职业专属余烬的标注（“影刃专属”“星辉术士、祷誓者专属”）；通用余烬没有
pub fn ember_class_label(ember:erdtree_tower::embers::Ember)->Option<String> {
    ember.classes().map(|classes|format!("{}专属",classes.iter().map(|c|crate::map_ui::class_name(*c)).collect::<Vec<_>>().join("、")))
}
