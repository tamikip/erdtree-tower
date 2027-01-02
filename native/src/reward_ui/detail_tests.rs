use super::{super::*,lore,numbers,skill,stats};
use erdtree_tower::{Class,embers::Ember,localization::{self,Language}};

#[test]
fn stat_text_becomes_bars_facts_and_notes() {
    let s=stats("属性要求：无\n补正组合：灵巧/信仰\n基础攻击力（+0，未质变，未计属性补正）：\n物理 47　魔力 0　火焰 0　雷电 0　神圣 38\n重量：1.48\n质变后伤害构成以装备面板为准。","");
    assert_eq!(s.bars.iter().map(|b|(b.label,b.value)).collect::<Vec<_>>(),[("物理",47.0),("魔力",0.0),("火焰",0.0),("雷电",0.0),("神圣",38.0)]);
    assert!(!s.bars[0].percent);
    assert_eq!(s.facts.iter().map(|f|f.0.as_str()).collect::<Vec<_>>(),["属性要求","补正组合","重量"]);
    assert_eq!(s.notes,["质变后伤害构成以装备面板为准。"]);
    let armor=stats("物理减伤 7.4%　魔力减伤 1.2%　火焰减伤 1.5%　雷电减伤 1.1%　神圣减伤 1.5%\n重量：3.94","");
    assert!(armor.bars[0].percent&&armor.bars[0].value==7.4&&armor.bars[4].label=="神圣");
    assert_eq!(stats("饮血：击杀回血 3%\n以装备面板为准。","饮血：击杀回血 3%").facts,[]);
}
#[test]
fn ornament_atlas_matches_the_declared_sizes() {
    for (name,w,h) in [("detail-ornaments",1536,1280),("detail-stone",1024,576)] {
        assert_eq!(std::fs::metadata(format!("../scene-assets/reward-art/{name}.rgba")).unwrap().len(),w*h*4,"{name}");
    }
}
#[test]
fn lore_drops_lines_already_listed_as_effects() {
    assert_eq!(lore("短剑。\n\n攻击较弱。\n\n战技伤害 +6%","战技伤害 +6%"),"短剑。\n\n攻击较弱。");
    assert_eq!(lore("战技伤害 +6%","战技伤害 +6%"),"");
}
#[test]
fn skill_splits_name_from_description_and_numbers_are_marked() {
    assert_eq!(skill("真空斩\n战技：真空斩\n\n失传战技。\n朝前方释放。"),("真空斩".into(),"失传战技。\n朝前方释放。".into()));
    assert_eq!(skill("无战技\n没有战技。"),("无战技".into(),"没有战技。".into()));
    assert_eq!(skill("F+1：重砸（20精 / 8蓝）\nF+2：吼叫").0,"");
    assert_eq!(numbers("伤害 +6.5%，持续 30 秒"),[(false,"伤害 "),(true,"+6.5%"),(false,"，持续 "),(true,"30"),(false," 秒")]);
    assert_eq!(numbers("F+1：重砸"),[(false,"F+"),(true,"1"),(false,"：重砸")]);
}
/// 每把武器、每件防具的属性文字都要能拆成五条数值；拆不出来就会整段当备注显示
#[test]
fn every_affixed_item_has_five_bars_or_an_explicit_note() {
    for (id,d) in DETAILS.iter().filter(|(id,_)|erdtree_tower::affixes::tier(**id).is_some()&&*id>>28<2) {
        let s=stats(&d.stats,&super::effects(&d.info,&d.stats));
        assert!(s.bars.len()==5||!s.notes.is_empty(),"{id}: {}",d.stats);
    }
}
fn samples()->Vec<(&'static str,Run,Vec<Reward>)> {
    let run=|class|Run::new_personal(21,class,5);
    let affix=|kind:u32,tier:u8|Reward::Item(erdtree_tower::affixes::CATALOG.iter().find(|i|i.id>>28==kind&&erdtree_tower::affixes::tier(i.id)==Some(tier)&&i.id>160000000).unwrap().id);
    let spell=erdtree_tower::spell_affixes::VARIANTS.iter().find(|v|DETAILS.contains_key(&v.item.id)).unwrap().item.id;
    let spirit=erdtree_tower::rewards::CATALOG.iter().find(|i|i.kind==erdtree_tower::rewards::ItemKind::Spirit).unwrap().id;
    let form=crate::possess::forms()[0].id;
    vec![
        ("weapon",run(Class::Samurai),vec![Reward::Item(160030000),Reward::Item(160010000),Reward::Ember(Ember::ShadowMirror)]),
        ("armor",run(Class::Samurai),vec![affix(1,2),Reward::Item(160010000),Reward::UpgradeStone]),
        ("ember",run(Class::Samurai),vec![Reward::Ember(Ember::ShadowMirror),affix(1,2),Reward::FlaskCapacity]),
        ("spell",run(Class::Astrologer),vec![Reward::Item(spell),Reward::Item(160020000),Reward::MemorySlot]),
        ("talisman",run(Class::Hero),vec![Reward::Item(537831014),Reward::Item(160020000),Reward::UpgradeStone]),
        ("spirit",run(Class::Confessor),vec![Reward::Item(spirit),Reward::Item(160020000),Reward::SacredTear]),
        ("form",run(Class::Fool),vec![Reward::PossessForm(form.into()),Reward::Item(160020000),Reward::Gold(1500)]),
        ("flask",run(Class::Hero),vec![Reward::FlaskCapacity,Reward::UpgradeWeapon,Reward::Gold(1500)]),
    ]
}
/// 各类奖励、三种语言、几种分辨率都要能画出来；设置 ERDTREE_CARD_PREVIEW 时导出画面
#[test]
#[ignore = "run alone: changes the global language; optional ERDTREE_CARD_PREVIEW exports frames"]
fn detail_pages_render_for_every_reward_kind() {
    use hudhook::imgui::{Context,FontConfig,FontGlyphRanges,FontSource};
    let output=std::env::var_os("ERDTREE_CARD_PREVIEW").map(std::path::PathBuf::from);
    let mut ctx=Context::create();ctx.set_ini_filename(None);ctx.io_mut().delta_time=1.0/60.0;
    let range=|text:&str|{let mut v=vec![];for c in text.chars().filter(|c|*c as u32>31&&(*c as u32)<0x10000){v.extend([c as u32,c as u32]);}v.push(0);&*Box::leak(v.into_boxed_slice())};
    let zh=range(&format!("{}{}",(' '..='~').collect::<String>(),include_str!("../../../scene-assets/fonts/ui-glyphs.txt")));
    let tw=range(include_str!("../../../scene-assets/fonts/ui-glyphs-tw.txt"));
    let font=|data,px,ranges|FontSource::TtfData{data,size_pixels:px,config:Some(FontConfig{glyph_ranges:ranges,rasterizer_multiply:1.15,..Default::default()})};
    ctx.fonts().add_font(&[font(include_bytes!("../../../scene-assets/fonts/TowerSerif-Regular.otf"),20.0,FontGlyphRanges::from_slice(zh)),
        font(include_bytes!("../../../scene-assets/fonts/TowerSerif-TW-Regular.otf"),20.0,FontGlyphRanges::from_slice(tw))]);
    let title=ctx.fonts().add_font(&[font(include_bytes!("../../../scene-assets/fonts/TowerTitleSerif-Bold.otf"),32.0,FontGlyphRanges::from_slice(zh)),
        font(include_bytes!("../../../scene-assets/fonts/TowerTitleSerif-TW-Bold.otf"),32.0,FontGlyphRanges::from_slice(tw))]);
    crate::fancy_text::set_title_font(crate::fancy_text::TitleFont(title));
    let atlas=ctx.fonts().build_rgba32_texture();
    if let Some(path)=&output {
        std::fs::create_dir_all(path).unwrap();std::fs::write(path.join("font.rgba"),atlas.data).unwrap();
        std::fs::write(path.join("font.size"),format!("{} {}",atlas.width,atlas.height)).unwrap();
        crate::oath_art::preview();
    }
    let mut view=runtime::view().unwrap();view.ready=true;view.busy=false;view.status.clear();
    for language in [Language::Chinese,Language::TraditionalChinese,Language::English] {
        localization::set(language);
        for (name,mut run,offers) in samples() {
            for reward in &offers {assert!(card_icon(&run,reward).is_some(),"{name}: {reward:?} has no icon");}
            run.phase=Phase::Reward{id:0,offers};
            for (w,h) in [(1920,1080),(1280,720),(3440,1440)] {
                ctx.io_mut().display_size=[w as f32,h as f32];
                let mut panel=Panel::default();
                // 圣杯那组不给素材，验证缺图时的退路
                if name!="flask"||output.is_some()&&w==1920 {panel.detail_art=Some(super::Art{ornaments:TextureId::new(200020),stone:TextureId::new(200021)});}
                let Phase::Reward{offers,..}=&run.phase else{unreachable!()};
                for reward in offers {if let Some(icon)=card_icon(&run,reward) {panel.textures.insert(icon,TextureId::new(icon as usize+1));}}
                for _ in 0..30 {panel.draw(ctx.frame(),&run,&view);ctx.render();panel.selection.details=true;}
                panel.draw(ctx.frame(),&run,&view);let data=ctx.render();assert!(data.total_vtx_count>400,"{name}");
                if let Some(path)=output.as_ref().filter(|_|w==1920||name=="weapon") {write_frame(&path.join(format!("{name}-{}-{w}.draw",language.id())),data,w,h);}
            }
        }
    }
    // 详情页里左右切换会跟着换卡，返回后停在换到的那张
    localization::set(Language::Chinese);
    let (_,mut run,offers)=samples().remove(0);run.phase=Phase::Reward{id:0,offers};
    let mut panel=Panel::default();
    for _ in 0..40 {panel.draw(ctx.frame(),&run,&view);ctx.render();}
    panel.selection.details=true;
    for key in [Key::RightArrow,Key::Escape] {
        ctx.io_mut().add_key_event(key,true);panel.draw(ctx.frame(),&run,&view);ctx.render();
        ctx.io_mut().add_key_event(key,false);panel.draw(ctx.frame(),&run,&view);ctx.render();
    }
    assert_eq!((panel.selection.selected,panel.selection.details,panel.selection.closing),(1,false,None));
}
