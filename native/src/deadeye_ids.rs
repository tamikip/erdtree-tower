//! HansFix 死瞳：参数行编号与射击行为编号（scene-builder/DeadEyeAssets.cs 里的同名常量必须一致，单元测试会对一遍）。
//!
//! 弓弩的射击行为是 BehaviorParam_PC 105VVVVJJJ：VVVV = 弹药编号 / 10000（0xxx 箭、1xxx 大箭、2xxx 弩箭、3xxx 大弩箭），
//! JJJ = 动作里的行为判定编号。同一种弹药有好几个判定编号（箭 300 / 310 / 400，弩箭 300～342、400～442，大弩箭 300 / 310 / 320），
//! 不同武器、不同手用不同的那个；300～499 是普通射击，500 起是战技等特殊射击。
//! 死瞳的变体（第二阶段的箭、小弓 / 弩炮的瞳箭、跳射）都是复制普通射击行，编号 = 原编号 + 一个千万级的偏移，
//! 落在原版和本模组都没用的 115～135 百万段，任何判定编号都不会撞。
use std::ops::Range;

/// 所有弹药的射击行为（箭、大箭、弩箭、大弩箭）
pub const SHOTS:Range<i32>=105_000_000..105_400_000;
/// 箭与大箭（弓、大弓、小弓射的；拉弓阶段只管这些）
pub const ARROWS:Range<i32>=105_000_000..105_200_000;
/// 大箭（只有大弓能射，没有小弓的瞳箭）
pub const GREAT_ARROWS:Range<i32>=105_100_000..105_200_000;
/// 弩箭（弩射的；蓄力射出同样触发死瞳阶段结算）
pub const BOLTS:Range<i32>=105_200_000..105_300_000;
/// 大弩箭（弩炮）
pub const BALLISTA:Range<i32>=105_300_000..105_400_000;
/// 普通射击的判定编号
pub const NORMAL:Range<i32>=300..500;

/// 第二阶段的箭（穿透、追踪，近身停止追踪）
pub const STAGE2_COPY:i32=10_000_000;
/// 一直追踪、绕着目标反复命中的箭：小弓的第二阶段、弩炮有瞳时的每一发
pub const EYE_COPY:i32=20_000_000;
/// 跳射（内容和原行一样，只为了在伤害里认出来）
pub const JUMP_COPY:i32=30_000_000;

// ---- 参数行 ----
/// 死瞳匕首（EquipParamWeapon）与它的战技「死瞳标记」（SwordArtsParam）
pub const DAGGER:i32=1_095_000;
pub const MARK_ARTS:u32=995;
/// 拉弓第一 / 第二阶段、第二阶段射出、摘阶段特效用的空特效（SpEffectParam，同一叠加类别）
pub const STAGE1_EFFECT:i32=9_810_060;
pub const STAGE2_EFFECT:i32=9_810_061;
pub const RELEASE_EFFECT:i32=9_810_062;
pub const STAGE_CLEAR_EFFECT:i32=9_810_074;
/// 死瞳标记（受到的伤害提高）、打满异常条的 7 行（中毒、腐败、出血、咒死、冻伤、催眠、发狂）
pub const MARK_EFFECT:i32=9_810_063;
pub const FILL_FIRST:i32=9_810_064;
/// 余烬：轻弦、羽落之身
pub const LIGHT_STRING_EFFECT:i32=9_810_072;
pub const FEATHERFALL_EFFECT:i32=9_810_073;
/// 死瞳标记的接触（行为、攻击）与引爆（行为）
pub const CONTACT_BEHAVIOR:i32=100_109_990;
pub const CONTACT_ATK:u32=109_990;
pub const DETONATE_BEHAVIOR:i32=100_109_991;
pub const DETONATE_ATK:u32=109_991;
/// 远程武器补灵巧补正用的属性补正行 = 原行 + 这个偏移
pub const DEX_AE_OFFSET:i32=1000;

/// 角色句柄 → u64（死瞳各模块拿它当键）
pub fn handle_key(h:&eldenring::cs::FieldInsHandle)->u64 {unsafe {std::ptr::read_unaligned((h as *const eldenring::cs::FieldInsHandle).cast::<u64>())}}

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub enum Kind {Plain,Stage2,Eye,Jump}

/// 普通射击（死瞳的变体都从这些复制）
pub fn is_normal_shot(behavior:i32)->bool {SHOTS.contains(&behavior)&&NORMAL.contains(&behavior.rem_euclid(1000))}
/// 射击行为（含死瞳的变体）→ (原版行为, 哪种变体)；不是射击就 None
pub fn split(behavior:i32)->Option<(i32,Kind)> {
    if behavior<SHOTS.start {return None;}
    [(0,Kind::Plain),(STAGE2_COPY,Kind::Stage2),(EYE_COPY,Kind::Eye),(JUMP_COPY,Kind::Jump)].into_iter()
        .map(|(offset,kind)|(behavior-offset,kind)).find(|(base,kind)|SHOTS.contains(base)&&(*kind==Kind::Plain||NORMAL.contains(&base.rem_euclid(1000))))
}
/// 弹药行编号（EquipParamWeapon）
pub fn ammo_of(behavior:i32)->Option<u32> {split(behavior).map(|(b,_)|((b/1000-100_000)*10_000) as u32)}
/// 普通射击的行为编号：(第一个弹药, 最后一个弹药) 之间每种弹药 × 每个普通判定编号（存不存在由调用方查参数）
pub fn normal_shots(range:Range<i32>)->impl Iterator<Item=i32> {range.step_by(1000).flat_map(|b|NORMAL.map(move |j|b+j))}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn variants_round_trip_and_never_collide() {
        assert_eq!(split(105_000_300),Some((105_000_300,Kind::Plain)));
        assert_eq!(split(105_000_810),Some((105_000_810,Kind::Plain)));
        assert_eq!(split(105_203_320+STAGE2_COPY),Some((105_203_320,Kind::Stage2)));
        assert_eq!(split(105_302_320+EYE_COPY),Some((105_302_320,Kind::Eye)));
        assert_eq!(split(105_101_310+JUMP_COPY),Some((105_101_310,Kind::Jump)));
        // 战技射击（8xx）没有变体
        assert_eq!(split(105_000_810+JUMP_COPY),None);
        assert_eq!(split(100_109_990),None);
        assert!(is_normal_shot(105_302_320)&&is_normal_shot(105_000_400)&&!is_normal_shot(105_000_810)&&!is_normal_shot(105_203_500));
        assert!(BOLTS.contains(&105_203_320)&&!ARROWS.contains(&105_203_320)&&!BALLISTA.contains(&105_203_320));
        assert_eq!(ammo_of(105_101_300+STAGE2_COPY),Some(51_010_000));
        // 变体段互不重叠，也不落进原版射击段
        for o in [STAGE2_COPY,EYE_COPY,JUMP_COPY] {assert!(!SHOTS.contains(&(SHOTS.start+o))&&!SHOTS.contains(&(SHOTS.end-1+o)));}
        assert!(SHOTS.end+STAGE2_COPY<=SHOTS.start+EYE_COPY&&SHOTS.end+EYE_COPY<=SHOTS.start+JUMP_COPY);
        assert_eq!(normal_shots(105_000_000..105_001_000).count(),200);
    }
    /// scene-builder 那边的同名常量（C#）要和这里一模一样
    #[test]
    fn scene_builder_uses_the_same_ids() {
        let cs=include_str!("../../scene-builder/DeadEyeAssets.cs");
        let get=|name:&str|->i64 {
            let key=format!("{name}=");
            let at=cs.match_indices(&key).map(|(i,_)|i).find(|i|!cs[..*i].ends_with(|c:char|c.is_ascii_alphanumeric()||c=='_'))
                .unwrap_or_else(||panic!("DeadEyeAssets.cs 没有 {name}"))+key.len();
            cs[at..].chars().take_while(|c|c.is_ascii_digit()).collect::<String>().parse().unwrap()
        };
        for (name,value) in [("ShotsFrom",SHOTS.start),("ShotsTo",SHOTS.end),("ArrowsTo",ARROWS.end),("GreatArrowsFrom",GREAT_ARROWS.start),("BallistaFrom",BALLISTA.start),
            ("Stage2Copy",STAGE2_COPY),("EyeCopy",EYE_COPY),("JumpCopy",JUMP_COPY),("Dagger",DAGGER),("MarkArts",MARK_ARTS as i32),
            ("Stage1",STAGE1_EFFECT),("Stage2",STAGE2_EFFECT),("Release",RELEASE_EFFECT),("StageClear",STAGE_CLEAR_EFFECT),("Mark",MARK_EFFECT),("FillFirst",FILL_FIRST),
            ("LightString",LIGHT_STRING_EFFECT),("Featherfall",FEATHERFALL_EFFECT),("DetonateBehavior",DETONATE_BEHAVIOR),("DexAeOffset",DEX_AE_OFFSET)] {
            assert_eq!(get(name),i64::from(value),"{name}");
        }
        assert!(cs.contains(&format!("Contacts=[({CONTACT_BEHAVIOR},10950000,{CONTACT_ATK})]")));
        assert_eq!(DAGGER,erdtree_tower::Class::DEADEYE_DAGGER as i32);
    }
}
