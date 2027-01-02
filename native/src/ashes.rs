//! HansFix 固有战技失色战灰（hans-ash）。
//! 目前只有测试工具：把一行原版没用到的测试战灰（PROBE）临时改成任意固有战技，
//! 复制右手武器并装上它，然后用 PgUp / PgDn 逐个切换战技，Home / Insert / End 记下“能用 / 部分能用 / 不能用”。
//! 只在调试模式（tower-debug.enable）下生效；结果追加写到日志旁边的 ash-probe-results.tsv。
use eldenring::cs::{AtkParam_Pc,BehaviorParam_PC,ChrAsmArmStyle,ChrAsmHand,ChrInsExt,EquipParamGem,EquipParamWeapon,PlayerIns,SoloParamRepository,SwordArtsParam};
use eldenring::param::{ATK_PARAM_ST,EQUIP_PARAM_WEAPON_ST};
use fromsoftware_shared::FromStatic;
use std::sync::{LazyLock,Mutex,atomic::{AtomicBool,AtomicUsize,Ordering}};

/// 测试用战灰行：原版 EquipParamGem 1017 是没用到的测试行（不卖、不进随机池，名字是 [ERROR]）
pub const PROBE:u32=1017;
/// 原版没用到的测试战灰行（编号 10～1017，共 126 行）的可安装武器类型不全（大太刀等会被游戏判为「不正确的战灰」并卸下）。
/// 模组的正常战灰（商店、随机池、弓盾专用池）都已全开，只有这批没开；固有战技战灰以后也要用这批行，所以进游戏后一次性全部打开，
/// 别的字段不动（图标、名字由下面的测试逻辑和文本钩子负责）
const TEST_ROWS_BELOW:i64=10000;
static MOUNT_OPENED:AtomicBool=AtomicBool::new(false);
fn open_mount_types(params:&mut SoloParamRepository)->usize {
    let mut count=0;
    for (id,row) in params.rows_mut::<EquipParamGem>() {
        if id as i64>=TEST_ROWS_BELOW {continue;}
        row.set_can_mount_wep_dagger(true);
        row.set_can_mount_wep_sword_normal(true);
        row.set_can_mount_wep_sword_large(true);
        row.set_can_mount_wep_sword_gigantic(true);
        row.set_can_mount_wep_saber_normal(true);
        row.set_can_mount_wep_saber_large(true);
        row.set_can_mount_wep_katana(true);
        row.set_can_mount_wep_sword_double_edge(true);
        row.set_can_mount_wep_sword_pierce(true);
        row.set_can_mount_wep_rapier_heavy(true);
        row.set_can_mount_wep_axe_normal(true);
        row.set_can_mount_wep_axe_large(true);
        row.set_can_mount_wep_hammer_normal(true);
        row.set_can_mount_wep_hammer_large(true);
        row.set_can_mount_wep_flail(true);
        row.set_can_mount_wep_spear_normal(true);
        row.set_can_mount_wep_spear_large(true);
        row.set_can_mount_wep_spear_heavy(true);
        row.set_can_mount_wep_spear_axe(true);
        row.set_can_mount_wep_sickle(true);
        row.set_can_mount_wep_knuckle(true);
        row.set_can_mount_wep_claw(true);
        row.set_can_mount_wep_whip(true);
        row.set_can_mount_wep_axhammer_large(true);
        row.set_can_mount_wep_bow_small(true);
        row.set_can_mount_wep_bow_normal(true);
        row.set_can_mount_wep_bow_large(true);
        row.set_can_mount_wep_closs_bow(true);
        row.set_can_mount_wep_ballista(true);
        row.set_can_mount_wep_staff(true);
        row.set_can_mount_wep_sorcery(true);
        row.set_can_mount_wep_talisman(true);
        row.set_can_mount_wep_shield_small(true);
        row.set_can_mount_wep_shield_normal(true);
        row.set_can_mount_wep_shield_large(true);
        row.set_can_mount_wep_torch(true);
        row.set_can_mount_wep_hand_to_hand(true);
        row.set_can_mount_wep_perfume_bottle(true);
        row.set_can_mount_wep_thrusting_shield(true);
        row.set_can_mount_wep_throwing_weapon(true);
        row.set_can_mount_wep_reverse_hand_sword(true);
        row.set_can_mount_wep_light_greatsword(true);
        row.set_can_mount_wep_great_katana(true);
        row.set_can_mount_wep_beast_claw(true);
        count+=1;
    }
    count
}

pub struct Art {pub id:i32,pub name:&'static str,pub weapon:&'static str,pub kind:&'static str,pub group:&'static str,pub judges:Vec<i32>,pub weapon_dummy:u32,pub sample:bool}
/// 原版没有对应战灰的 148 个固有战技（先排 17 个样本；5461 不是正式战技，已排除；1165/1199/4990 与原版战灰同名或同动作，已排除）：战技编号、战技名、原武器、原武器类型、静态分类、
/// 动作文件（a{600+序号}.tae）里在原武器上能找到行为参数的判定号、从武器点位发出的弹体事件数、是否样本
pub static ARTS:LazyLock<Vec<Art>>=LazyLock::new(||include_str!("ash_probe_arts.tsv").lines().filter(|l|!l.is_empty()).map(|line|{
    let p:Vec<_>=line.split('\t').collect();
    Art{id:p[0].parse().unwrap(),name:p[1],weapon:p[2],kind:p[3],group:p[4],
        judges:p[5].split(',').filter(|s|!s.is_empty()).map(|s|s.parse().unwrap()).collect(),
        weapon_dummy:p[6].parse().unwrap(),sample:p[7]=="1"}
}).collect());

/// 动作里的判定号在某把武器上能不能找到行为参数：BehaviorParam_PC 编号 = 段 × 1 亿 + 变体 × 1000 + 判定号后三位，
/// 段 = 判定号的千位（三位数的判定是武器段 1；本体固有战技 39xx 是段 3，DLC 战技 6xxx/7xxx 是段 6/7）；
/// 依次找武器自己的变体、同类基础变体（整百）、通用变体 0。原武器上 1103 个判定能解析 1090 个
pub fn behavior_ids(variation:i32,judge:i32)->[i32;3] {
    let segment=if judge>=1000 {judge/1000} else {1};let low=judge%1000;
    [variation,variation/100*100,0].map(|v|segment*100_000_000+v*1000+low)
}
pub fn resolves(params:&SoloParamRepository,variation:i32,judge:i32)->bool {
    behavior_ids(variation,judge).into_iter().any(|id|id>=0&&params.get::<BehaviorParam_PC>(id as u32).is_some())
}
/// (能找到的判定数, 判定总数)
pub fn predict(params:&SoloParamRepository,weapon:i32,art:&Art)->Option<(usize,usize)> {
    let variation=params.get::<EquipParamWeapon>(weapon_row(params,weapon)?)?.behavior_variation_id();
    Some((art.judges.iter().filter(|j|resolves(params,variation,**j)).count(),art.judges.len()))
}

static ACTIVE:AtomicBool=AtomicBool::new(false);
static INDEX:AtomicUsize=AtomicUsize::new(0);
/// 已经写进参数的战技（-1 表示还没写过）
static APPLIED:Mutex<i32>=Mutex::new(-1);
/// 右手武器（游戏线程每帧更新，界面线程读）：(参数编号, 武器类型)
static RIGHT:Mutex<Option<(i32,u16)>>=Mutex::new(None);
/// 当前战技在右手武器上的预测：(战技, 武器, 能找到, 总数)
static PREDICTION:Mutex<Option<(i32,i32,usize,usize)>>=Mutex::new(None);
/// 记下的结果：(战技, 武器类型) -> 结果；第一次用时从 ash-probe-results.tsv 读回以前的记录（同一战技、同一类型取最后一条）
static VERDICTS:LazyLock<Mutex<Vec<(i32,u16,Verdict)>>>=LazyLock::new(||Mutex::new(load_verdicts(&std::fs::read_to_string(results_path()).unwrap_or_default())));
fn load_verdicts(text:&str)->Vec<(i32,u16,Verdict)> {
    let mut out:Vec<(i32,u16,Verdict)>=Vec::new();
    for line in text.lines().skip(1) {
        let p:Vec<_>=line.split('\t').collect();
        if p.len()<3 {continue;}
        let (Ok(art),Some(kind),Some(verdict))=(p[0].parse::<i32>(),p.get(p.len()-3).and_then(|n|(0..=255u16).find(|k|kind_name(*k)==*n)),
            match p[p.len()-1] {"能用"=>Some(Verdict::Works),"部分"=>Some(Verdict::Partial),"不能用"=>Some(Verdict::Broken),_=>None}) else{continue};
        out.retain(|(a,k,_)|!(*a==art&&*k==kind));out.push((art,kind,verdict));
    }
    out
}

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub enum Verdict {Works,Partial,Broken}
impl Verdict {
    fn label(self)->&'static str {match self {Verdict::Works=>"能用",Verdict::Partial=>"部分",Verdict::Broken=>"不能用"}}
    fn mark(self)->&'static str {match self {Verdict::Works=>"○",Verdict::Partial=>"△",Verdict::Broken=>"□"}}
}

pub fn active()->bool {super::debug_menu::enabled()&&ACTIVE.load(Ordering::Relaxed)}
pub fn set_active(on:bool) {ACTIVE.store(on,Ordering::Relaxed);super::log(format!("ASH probe active={on}"));}
/// 还没确认的战技。其余已实测没问题（2026-12-01 前的 r5～r7 测试），只在勾选「显示全部」时出现在待测列表里；
/// 修正逻辑（借参数等）对清单里所有战技都生效，和待测列表无关。
const PENDING:[i32;3]=[1183,5040,5130];
static SHOW_ALL:AtomicBool=AtomicBool::new(false);
/// 待测列表：ARTS 里的下标
fn queue()->Vec<usize> {
    let all=SHOW_ALL.load(Ordering::Relaxed);
    ARTS.iter().enumerate().filter(|(_,a)|all||PENDING.contains(&a.id)).map(|(i,_)|i).collect()
}
pub fn current()->&'static Art {let q=queue();&ARTS[q[index().min(q.len()-1)]]}
pub fn index()->usize {INDEX.load(Ordering::Relaxed).min(queue().len()-1)}
pub fn select(index:usize) {INDEX.store(index%queue().len(),Ordering::Relaxed);}
pub fn step(delta:isize) {let n=queue().len() as isize;select(((index() as isize+delta)%n+n) as usize);}
fn set_show_all(on:bool) {
    let id=current().id;
    SHOW_ALL.store(on,Ordering::Relaxed);
    select(queue().iter().position(|&k|ARTS[k].id==id).unwrap_or(0));
    super::log(format!("ASH probe show_all={on} queue={}",queue().len()));
}

pub fn kind_name(kind:u16)->&'static str {
    match kind {
        1=>"匕首",3=>"直剑",5=>"大剑",7=>"特大剑",9=>"曲剑",11=>"大曲剑",13=>"刀",14=>"双头剑",15=>"刺剑",16=>"重刺剑",
        17=>"斧",19=>"大斧",21=>"槌",23=>"大槌",24=>"连枷",25=>"矛",28=>"大矛",29=>"戟",31=>"镰刀",35=>"拳头",37=>"钩爪",
        39=>"鞭子",41=>"特大武器",50=>"小弓",51=>"弓",53=>"大弓",55=>"弩",56=>"弩炮",57=>"法杖",61=>"圣印记",65=>"小盾",
        67=>"中盾",69=>"大盾",87=>"火把",88=>"格斗术",89=>"调香瓶",90=>"刺盾",91=>"投掷刃",92=>"反手剑",93=>"轻型大剑",
        94=>"大太刀",95=>"兽爪",_=>"其他"
    }
}

/// 游戏线程每帧：把当前选中的战技写进测试战灰行，并记下右手武器
pub fn tick(player:&PlayerIns) {
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return};
    if !MOUNT_OPENED.swap(true,Ordering::Relaxed) {
        let count=open_mount_types(params);
        super::log(format!("ASH test gem rows below {TEST_ROWS_BELOW}: all weapon types mountable ({count} rows)"));
    }
    if !super::debug_menu::enabled() {return;}
    let slot=player.chr_asm.equipment.active_weapon_slot(ChrAsmHand::Right) as usize;
    let right=player.chr_asm.equipment_param_ids.get(slot).copied().filter(|id|*id>=0)
        .map(|id|(id,weapon_row(params,id).and_then(|r|params.get::<EquipParamWeapon>(r)).map_or(0,|w|w.wep_type())));
    if let Ok(mut r)=RIGHT.lock() && *r!=right {
        *r=right;
        if active() {super::log(format!("ASH probe right weapon: {right:?}"));}
    }
    if !active() {return;}
    let art=current();
    if let Some((weapon,_))=right && let Ok(mut p)=PREDICTION.lock() && p.is_none_or(|(a,w,_,_)|a!=art.id||w!=weapon) {
        *p=predict(params,weapon,art).map(|(ok,n)|(art.id,weapon,ok,n));
        if let Some((_,_,ok,n))=*p {super::log(format!("ASH predict art={} {} weapon={weapon} judges {ok}/{n} group={} weapon_dummy={}",art.id,art.name,art.group,art.weapon_dummy));}
    }
    let Ok(mut applied)=APPLIED.lock() else{return};
    if *applied==art.id {return;}
    if params.get::<SwordArtsParam>(art.id as u32).is_none() {
        super::log_repeating(format!("ASH probe: SwordArtsParam {} missing",art.id));return;
    }
    // 图标用这个战技原武器的图标（找不到就保持原样）
    let icon=params.rows::<EquipParamWeapon>().find(|(id,w)|(*id as i64)%10000==0&&(*id as i64)<100_000_000&&w.sword_arts_param_id()==art.id).map(|(_,w)|w.icon_id());
    let Some(row)=params.get_mut::<EquipParamGem>(PROBE) else{super::log_repeating(format!("ASH probe: gem row {PROBE} missing"));return};
    row.set_sword_arts_param_id(art.id);
    if let Some(icon)=icon {row.set_icon_id(icon);}
    *applied=art.id;
    super::log(format!("ASH probe art {}/{}: {} {} (原: {} {}) right={right:?}",index()+1,queue().len(),art.id,art.name,art.weapon,art.kind));
}

// ---------------------------------------------------------------------------------------------
/// 固有战技装到别的武器上时的运行时修正（只在战技动作期间改内存参数，动作一结束立刻还原，不落盘）：
/// 1. 借用原武器行为变体：攻击判定号按“手上武器的行为变体”查 BehaviorParam_PC（规则 H）。
///    当前武器查不全这个战技的判定号时，把双手武器行的 behaviorVariationId 临时改成原武器的；全查得到就不动（DLC 通用行）。
/// 2. 属性补正：有些战技的攻击只按武器的魔/火/雷/圣攻击力算（物理补正 0、没有固定伤害），纯物理武器打 0。
///    当前武器没有对应属性时，把物理补正临时设成这些属性补正里最大的那个。
/// 3. 成对武器判定点：成对武器（对剑、对斧……）的战技判定挂在 1xxxx/11xxx 号点（左右两半），
///    别的武器没有这些点，临时改成同号的武器普通点（100/110/120…）。
/// 4. 箭矢：弓类战技的弹体按箭矢的变体查（如怨魂射击 900/901 只有普通箭有），大箭/弩箭查不到时临时借普通箭的变体。
/// 5. 狩猎大蛇：战技期间给玩家挂原版“拉卡德战”标记 1908（状态 187），超长白色剑气（判定 5900/5901）才会出；只在挂点 143 的武器上（大蛇狩猎矛）能出伤害。
/// 6. 月光剑（试验）：身上有月光剑的附魔（1721/1723）时，把右手武器的强攻击类别临时换成暗月大剑的（129）、变体换成 301，
///    让重击播暗月大剑的“月光波”版本。
static BORROW_ON:AtomicBool=AtomicBool::new(true);
static ELEM_ON:AtomicBool=AtomicBool::new(true);
static PAIRED_ON:AtomicBool=AtomicBool::new(true);
/// 月光剑附魔改重击（试验）：会改普通武器的重击，默认关；调试台「固有战技测试」页可以打开
static MOON_ON:AtomicBool=AtomicBool::new(false);
pub fn borrow_enabled()->bool {BORROW_ON.load(Ordering::Relaxed)}
fn toggle(flag:&AtomicBool,name:&str,on:bool) {flag.store(on,Ordering::Relaxed);super::log(format!("ASH fix {name}={on}"));}
/// 狩猎大蛇（1188）不做战灰，只保留大蛇狩猎矛自带战技的拉卡德战剑气；它的动作组是 a788
const SERPENT_SET:i32=788;
const SERPENT_FLAG:i32=1908;
const MOON_BUFFS:[i32;4]=[1720,1721,1722,1723];
const MOON_VARIATION:i32=301;
const MOON_SPATK:u16=129;
const ARROW_VARIATION:i32=5000;
const MAG:u8=1;const FIRE:u8=2;const THUN:u8=4;const DARK:u8=8;

/// 动作组 -> (战技, 原武器行为变体)
#[derive(Default)]
struct Owners {
    direct:std::collections::HashMap<i32,(i32,i32)>,
    shared:std::collections::HashMap<i32,Vec<(i32,Option<i32>)>>,
}
static OWNER_MAP:std::sync::OnceLock<Owners>=std::sync::OnceLock::new();
static BORROW_STATUS:Mutex<String>=Mutex::new(String::new());
pub fn borrow_status()->String {BORROW_STATUS.lock().map(|s|s.clone()).unwrap_or_default()}

/// 研究脚本生成：战技, 只按属性算的攻击(编号:属性位), 成对判定点攻击, 箭矢判定号
struct Fix {elem:Vec<(u32,u8)>,paired:Vec<u32>,ammo:Vec<i32>}
static FIXES:LazyLock<std::collections::HashMap<i32,Fix>>=LazyLock::new(||include_str!("ash_fixes.tsv").lines().filter(|l|!l.is_empty()).map(|line|{
    let p:Vec<&str>=line.split('\t').collect();
    let col=|i:usize|p.get(i).copied().unwrap_or("").split(',').filter(|x|!x.is_empty()).collect::<Vec<_>>();
    (p[0].parse().unwrap(),Fix{
        elem:col(1).into_iter().map(|x|{let (a,m)=x.split_once(':').unwrap();(a.parse().unwrap(),m.parse().unwrap())}).collect(),
        paired:col(2).into_iter().map(|x|x.parse().unwrap()).collect(),
        ammo:col(3).into_iter().map(|x|x.parse().unwrap()).collect()})
}).collect());
fn art_of(id:i32)->Option<&'static Art> {ARTS.iter().find(|a|a.id==id)}

// An animation shared by multiple arts cannot identify the donor weapon.
fn pick_art(arts:&[i32],ours:&std::collections::HashSet<i32>)->Option<i32> {
    match arts { [art] if ours.contains(art)=>Some(*art), _=>None }
}
fn owner_map(params:&SoloParamRepository)->Owners {
    let ours:std::collections::HashSet<i32>=ARTS.iter().map(|a|a.id).collect();
    let mut by_index:std::collections::HashMap<u16,Vec<i32>>=std::collections::HashMap::new();
    for (id,row) in params.rows::<SwordArtsParam>() {
        let index=row.sword_arts_type_new();
        by_index.entry(index).or_default().push(id as i32);
    }
    let mut owner:std::collections::HashMap<i32,(u32,i32)>=std::collections::HashMap::new();
    for (id,w) in params.rows::<EquipParamWeapon>() {
        if id%10000!=0||id>=100_000_000 {continue;}
        let art=w.sword_arts_param_id();
        if !ours.contains(&art) {continue;}
        let e=owner.entry(art).or_insert((id,w.behavior_variation_id()));
        if id<e.0 {*e=(id,w.behavior_variation_id());}
    }
    let mut map=Owners::default();
    for (index,arts) in &by_index {
        let set=600+i32::from(*index);
        if let Some(art)=pick_art(arts,&ours) && let Some((_,variation))=owner.get(&art) {
            map.direct.insert(set,(art,*variation));
        } else if arts.iter().any(|a|owner.contains_key(a)) {
            map.shared.insert(set,arts.iter().map(|&a|(a,owner.get(&a).map(|&(_,v)|v))).collect());
        }
    }
    super::log(format!("ASH borrow map: {} skill animation sets, {} shared, {} arts with param fixes",map.direct.len(),map.shared.len(),FIXES.len()));
    map
}
/// 规则 H 实际查到的行
fn resolve_id(params:&SoloParamRepository,variation:i32,judge:i32)->Option<i32> {
    behavior_ids(variation,judge).into_iter().find(|id|*id>=0&&params.get::<BehaviorParam_PC>(*id as u32).is_some())
}
// Only an explicitly mounted skill may replace a valid universal fallback.
fn needs_owner_row(current:Option<i32>,original:Option<i32>,mounted:bool)->bool {
    original.is_some() && current!=original &&
        (mounted || current.is_none_or(|id|(id/1000)%100_000!=0))
}
/// 装备栏里的武器号可能带强化等级（末两位），参数行按去掉等级的号找
fn weapon_row(params:&SoloParamRepository,id:i32)->Option<u32> {
    if id<0 {return None;}
    let id=id as u32;
    if params.get::<EquipParamWeapon>(id).is_some() {return Some(id);}
    let base=id-id%100;
    params.get::<EquipParamWeapon>(base).map(|_|base)
}

type DmyGet=fn(&ATK_PARAM_ST)->i16;
type DmySet=fn(&mut ATK_PARAM_ST,i16);
const DMYS:[(DmyGet,DmySet);32]=[
    (ATK_PARAM_ST::hit0_dmy_poly1,ATK_PARAM_ST::set_hit0_dmy_poly1),(ATK_PARAM_ST::hit1_dmy_poly1,ATK_PARAM_ST::set_hit1_dmy_poly1),
    (ATK_PARAM_ST::hit2_dmy_poly1,ATK_PARAM_ST::set_hit2_dmy_poly1),(ATK_PARAM_ST::hit3_dmy_poly1,ATK_PARAM_ST::set_hit3_dmy_poly1),
    (ATK_PARAM_ST::hit4_dmy_poly1,ATK_PARAM_ST::set_hit4_dmy_poly1),(ATK_PARAM_ST::hit5_dmy_poly1,ATK_PARAM_ST::set_hit5_dmy_poly1),
    (ATK_PARAM_ST::hit6_dmy_poly1,ATK_PARAM_ST::set_hit6_dmy_poly1),(ATK_PARAM_ST::hit7_dmy_poly1,ATK_PARAM_ST::set_hit7_dmy_poly1),
    (ATK_PARAM_ST::hit8_dmy_poly1,ATK_PARAM_ST::set_hit8_dmy_poly1),(ATK_PARAM_ST::hit9_dmy_poly1,ATK_PARAM_ST::set_hit9_dmy_poly1),
    (ATK_PARAM_ST::hit10_dmy_poly1,ATK_PARAM_ST::set_hit10_dmy_poly1),(ATK_PARAM_ST::hit11_dmy_poly1,ATK_PARAM_ST::set_hit11_dmy_poly1),
    (ATK_PARAM_ST::hit12_dmy_poly1,ATK_PARAM_ST::set_hit12_dmy_poly1),(ATK_PARAM_ST::hit13_dmy_poly1,ATK_PARAM_ST::set_hit13_dmy_poly1),
    (ATK_PARAM_ST::hit14_dmy_poly1,ATK_PARAM_ST::set_hit14_dmy_poly1),(ATK_PARAM_ST::hit15_dmy_poly1,ATK_PARAM_ST::set_hit15_dmy_poly1),
    (ATK_PARAM_ST::hit0_dmy_poly2,ATK_PARAM_ST::set_hit0_dmy_poly2),(ATK_PARAM_ST::hit1_dmy_poly2,ATK_PARAM_ST::set_hit1_dmy_poly2),
    (ATK_PARAM_ST::hit2_dmy_poly2,ATK_PARAM_ST::set_hit2_dmy_poly2),(ATK_PARAM_ST::hit3_dmy_poly2,ATK_PARAM_ST::set_hit3_dmy_poly2),
    (ATK_PARAM_ST::hit4_dmy_poly2,ATK_PARAM_ST::set_hit4_dmy_poly2),(ATK_PARAM_ST::hit5_dmy_poly2,ATK_PARAM_ST::set_hit5_dmy_poly2),
    (ATK_PARAM_ST::hit6_dmy_poly2,ATK_PARAM_ST::set_hit6_dmy_poly2),(ATK_PARAM_ST::hit7_dmy_poly2,ATK_PARAM_ST::set_hit7_dmy_poly2),
    (ATK_PARAM_ST::hit8_dmy_poly2,ATK_PARAM_ST::set_hit8_dmy_poly2),(ATK_PARAM_ST::hit9_dmy_poly2,ATK_PARAM_ST::set_hit9_dmy_poly2),
    (ATK_PARAM_ST::hit10_dmy_poly2,ATK_PARAM_ST::set_hit10_dmy_poly2),(ATK_PARAM_ST::hit11_dmy_poly2,ATK_PARAM_ST::set_hit11_dmy_poly2),
    (ATK_PARAM_ST::hit12_dmy_poly2,ATK_PARAM_ST::set_hit12_dmy_poly2),(ATK_PARAM_ST::hit13_dmy_poly2,ATK_PARAM_ST::set_hit13_dmy_poly2),
    (ATK_PARAM_ST::hit14_dmy_poly2,ATK_PARAM_ST::set_hit14_dmy_poly2),(ATK_PARAM_ST::hit15_dmy_poly2,ATK_PARAM_ST::set_hit15_dmy_poly2),
];
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
struct AtkValues {corr:[u16;5],dmys:[i16;32]}
fn corrections(row:&ATK_PARAM_ST)->[u16;5] {
    [row.atk_phys_correction(),row.atk_mag_correction(),row.atk_fire_correction(),row.atk_thun_correction(),row.atk_dark_correction()]
}
fn read_atk(row:&ATK_PARAM_ST)->AtkValues {AtkValues{corr:corrections(row),dmys:DMYS.map(|(g,_)|g(row))}}
fn write_atk(row:&mut ATK_PARAM_ST,v:&AtkValues) {
    if corrections(row)!=v.corr {
        row.set_atk_phys_correction(v.corr[0]);row.set_atk_mag_correction(v.corr[1]);row.set_atk_fire_correction(v.corr[2]);
        row.set_atk_thun_correction(v.corr[3]);row.set_atk_dark_correction(v.corr[4]);
    }
    for (i,(g,s)) in DMYS.iter().enumerate() {if g(row)!=v.dmys[i] {s(row,v.dmys[i]);}}
}
/// 左半攻击在别的武器上不出的战技（实测：瞬雷之对斧在别的武器上、包括碎星大剑这种成对武器，冲刺后只中右半 3 段）：
/// 不改判定点，把每段左半的补正加到紧挨着的右半上，总伤和原版一致，只是 6 个数字变 3 个
const MERGE_HALVES:[i32;1]=[5130];
fn half(v:&AtkValues)->Option<bool> {
    if v.dmys.iter().any(|d|(10000..11000).contains(d)) {Some(true)} else if v.dmys.iter().any(|d|(11000..12000).contains(d)) {Some(false)} else {None}
}
/// 成对武器的判定点：10xxx = 右手武器的 xxx 号点（单把武器也有，实测能打中），11xxx = 左手武器的（左手空着就打不中）。
/// 左半改成右手武器的同号点，两半都打在手上这把武器上（原版对斧放一次是冲刺 + 6 段，别的武器之前只中 3 段）。
fn unpair(d:i16)->i16 {if (11000..12000).contains(&d) {d-1000} else {d}}
fn element_mask(w:&EQUIP_PARAM_WEAPON_ST)->u8 {
    (if w.attack_base_magic()>0 {MAG} else {0})|(if w.attack_base_fire()>0 {FIRE} else {0})
        |(if w.attack_base_thunder()>0 {THUN} else {0})|(if w.attack_base_dark()>0 {DARK} else {0})
}

mod forms;
mod routes;
#[derive(Default)]
struct Patches {weapons:std::collections::HashMap<u32,(i32,u16)>,atks:std::collections::HashMap<u32,AtkValues>,flag_added:bool,route:routes::State,forms:forms::State,signature:String}
static PATCHES:LazyLock<Mutex<Patches>>=LazyLock::new(Default::default);
#[derive(Default,Clone,Copy)]
struct AtkWant {phys:Option<u16>,unpair:bool,add:[u16;5]}

// ---------------------------------------------------------------------------------------------
/// 7. 翁吉的连星（5040）：星光特效在动作文件里挂在武器 800 号点上（10800），只有连星剑的模型有这个点，
///    别的武器上特效不出（伤害判定用的是角色身上的 856～858 号点，本来就有）。
///    动作文件读进内存后在堆里；第一次需要时在后台线程把这几个特效事件的挂点字段找出来（特效号 450970～450979 + 10800 + -1 + 65792），
///    战技期间、手上不是连星剑时改成 10300（武器 300 号点，几乎所有武器都有，和 800 在剑上的位置最接近），结束改回 10800。
static STAR_ON:AtomicBool=AtomicBool::new(true);
const STAR_ART:i32=5040;
const STAR_MODEL:u16=271;
const STAR_DMY:i32=10800;
const STAR_FALLBACK:i32=10300;
#[derive(Default)]
enum StarSites {#[default] Unscanned,Scanning,Ready(Vec<usize>)}
static STAR_SITES:Mutex<StarSites>=Mutex::new(StarSites::Unscanned);
static STAR_APPLIED:AtomicBool=AtomicBool::new(false);
mod star_memory {
    use std::ffi::c_void;
    #[repr(C)]
    struct Mbi {base:usize,alloc_base:usize,alloc_protect:u32,partition:u16,_pad:u16,size:usize,state:u32,protect:u32,kind:u32,_pad2:u32}
    #[link(name="kernel32")]
    unsafe extern "system" {
        fn VirtualQuery(address:*const c_void,buffer:*mut Mbi,length:usize)->usize;
        fn ReadProcessMemory(process:*mut c_void,address:*const c_void,buffer:*mut c_void,size:usize,read:*mut usize)->i32;
        fn WriteProcessMemory(process:*mut c_void,address:*mut c_void,buffer:*const c_void,size:usize,written:*mut usize)->i32;
        fn GetCurrentThread()->*mut c_void;
        fn SetThreadPriority(thread:*mut c_void,priority:i32)->i32;
    }
    const ME:*mut c_void=-1isize as *mut c_void;
    pub fn read(address:usize,out:&mut [u8])->bool {
        let mut got=0;
        (unsafe {ReadProcessMemory(ME,address as *const c_void,out.as_mut_ptr().cast(),out.len(),&mut got)})!=0&&got==out.len()
    }
    pub fn poke(address:usize,value:i32)->bool {
        let bytes=value.to_le_bytes();
        let mut written=0;
        (unsafe {WriteProcessMemory(ME,address as *mut c_void,bytes.as_ptr().cast(),bytes.len(),&mut written)})!=0&&written==bytes.len()
    }
    /// 一条特效事件参数：特效号 450970～450979、挂点、-1、65792
    pub fn is_event(b:&[u8],dmys:&[i32])->bool {
        let v=|i:usize|i32::from_le_bytes([b[i],b[i+1],b[i+2],b[i+3]]);
        (450_970..=450_979).contains(&v(0))&&dmys.contains(&v(4))&&v(8)==-1&&v(12)==65792
    }
    /// 扫描可读写的私有内存，返回挂点字段地址。
    /// 第一次 r9 是 4MB 一块全速读，4 秒内把内存带宽占满，游戏明显卡顿；
    /// 现在线程降到最低优先级、1MB 一块、每块之间停 2 毫秒，整次扫描拉长到十几秒，但不和游戏抢资源。
    pub fn scan()->Vec<usize> {
        const CHUNK:usize=8<<20;
        unsafe {SetThreadPriority(GetCurrentThread(),-15);}
        let mut found=Vec::new();let mut buffer=vec![0u8;CHUNK+16];
        let mut address:usize=0x10000;
        while address<0x7FFF_FFFF_0000 {
            let mut info=std::mem::MaybeUninit::<Mbi>::zeroed();
            if unsafe {VirtualQuery(address as *const c_void,info.as_mut_ptr(),std::mem::size_of::<Mbi>())}==0 {break;}
            let info=unsafe {info.assume_init()};
            let end=info.base.saturating_add(info.size);
            if end<=address {break;}
            if info.state==0x1000&&info.kind==0x20000&&info.protect==0x04 {
                let mut at=info.base;
                while at<end {
                    let n=(end-at).min(CHUNK+16);
                    if n>=16&&read(at,&mut buffer[..n]) {
                        let mut i=0;
                        while i+16<=n {
                            if is_event(&buffer[i..i+16],&[super::STAR_DMY]) {found.push(at+i+4);}
                            i+=4;
                        }
                    }
                    at+=CHUNK;
                }
            }
            address=end;
        }
        found
    }
}
/// 双手当前武器装着的战灰是不是这个战技
fn mounted_art(player:&PlayerIns,params:&SoloParamRepository,hand:ChrAsmHand)->Option<i32> {
    use eldenring::cs::{CSGaitemImp,CSWepGaitemIns};
    use fromsoftware_shared::Superclass;
    let asm=&player.chr_asm;
    let slot=asm.equipment.active_weapon_slot(hand) as usize;
    let handle=asm.gaitem_handles.get(slot)?;
    if !handle.is_indexed() || unsafe {player.player_game_data.as_ref()}.equipment.chr_asm.gaitem_handles.get(slot)!=Some(handle) {return None;}
    let manager=unsafe {CSGaitemImp::instance()}.ok()?;
    let weapon=manager.gaitem_ins_by_handle(handle)?.as_subclass::<CSWepGaitemIns>()?;
    let gem=weapon.gem_slot_table.gem_slots[0].gaitem_handle;
    let id=manager.gaitem_ins_by_handle(&gem)?.item_id.param_id()?;
    Some(params.get::<EquipParamGem>(id)?.sword_arts_param_id())
}

#[derive(Default,Clone,Copy)]
struct HandArt { row:Option<u32>, gem:Option<i32>, innate:Option<i32> }
impl HandArt {
    fn active(self)->Option<i32> {self.gem.or(self.innate)}
}

// Match GetSwordArtInfo for the shield and bow sets used by the somber ashes.
fn skill_hand(style:ChrAsmArmStyle,set:i32,read:impl Fn(ChrAsmHand)->HandArt,art_set:impl Fn(i32)->Option<i32>)->HandArt {
    use ChrAsmArmStyle::*;
    use ChrAsmHand::*;
    match style {
        EmptyHanded=>HandArt::default(),
        LeftBothHands=>read(Left),
        RightBothHands=>read(Right),
        OneHanded=>{
            if matches!(set,769|796|797|811|922|924|937|948|952|954|959|971) {
                let left=read(Left);
                if left.active().and_then(art_set)==Some(set) {return left;}
            }
            read(Right)
        }
    }
}

impl Owners {
    fn resolve(&self,set:i32,hand:HandArt)->Option<(i32,i32,u32)> {
        let art=hand.active()?;
        let variation=if let Some(&(id,v))=self.direct.get(&set) {
            if id!=art {return None;}
            v
        } else {
            let gem=hand.gem?;
            self.shared.get(&set)?.iter().find(|c|c.0==gem)?.1?
        };
        Some((art,variation,hand.row?))
    }
}
/// 改挂点；地址失效（动作文件重新加载过）就清掉，下次重扫
fn star_set(value:i32)->bool {
    let Ok(mut sites)=STAR_SITES.lock() else{return false};
    let StarSites::Ready(list)=&*sites else{return false};
    if list.is_empty() {return false;}
    // r9～r11 用 ReadProcessMemory/WriteProcessMemory 改，每次要卡 320ms 左右（日志 hitch 正好落在改挂点那一帧）；
    // 改成查页面属性后直接读写内存
    let t=std::time::Instant::now();
    let mut ok=0;
    for &site in list {
        let mut b=[0u8;16];
        if star_memory::read(site-4,&mut b)&&star_memory::is_event(&b,&[STAR_DMY,STAR_FALLBACK])&&star_memory::poke(site,value) {ok+=1;}
    }
    super::log(format!("ASH star set {value}: {ok}/{} sites in {}us",list.len(),t.elapsed().as_micros()));
    if ok==0||ok!=list.len() {
        super::log(format!("ASH star sites stale: {ok}/{} written, rescan next time",list.len()));
        *sites=StarSites::Unscanned;
    }
    ok>0
}
/// 还没扫过就在后台开始扫（选中 5040 测试时提前扫，不等第一次放战技）；返回是否已经扫完
fn star_prepare()->bool {
    let Ok(mut sites)=STAR_SITES.lock() else{return false};
    match &*sites {
        StarSites::Ready(_)=>true,
        StarSites::Scanning=>false,
        StarSites::Unscanned=>{
            *sites=StarSites::Scanning;
            std::thread::spawn(|| {
                let t=std::time::Instant::now();
                let list=star_memory::scan();
                super::log(format!("ASH star scan: {} event sites in {:.1}s (background, idle priority)",list.len(),t.elapsed().as_secs_f32()));
                // 找不到也记成 Ready(空)，本次游戏不再重扫
                if let Ok(mut s)=STAR_SITES.lock() {*s=StarSites::Ready(list);}
            });
            false
        }
    }
}
fn star_tick(want:bool) {
    if STAR_ON.load(Ordering::Relaxed)&&active()&&current().id==STAR_ART {star_prepare();}
    let applied=STAR_APPLIED.load(Ordering::Relaxed);
    if want==applied {return;}
    if want {
        if !star_prepare() {return;}
        if star_set(STAR_FALLBACK) {STAR_APPLIED.store(true,Ordering::Relaxed);super::log("ASH star effects moved to weapon point 300");}
    } else {
        star_set(STAR_DMY);STAR_APPLIED.store(false,Ordering::Relaxed);super::log("ASH star effects back on weapon point 800");
    }
}

/// 游戏线程每帧调用（不限调试模式）
pub fn borrow_tick(player:&mut PlayerIns) {
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return};
    let map=OWNER_MAP.get_or_init(||owner_map(params));
    let t=&player.chr_ins.modules.time_act;
    let (anim,elapsed)=t.anim_queue.get(t.read_idx as usize).map_or((-1,0.),|a|(a.anim_id,a.play_time));
    let set=if anim>=0 {anim/1_000_000} else {-1};
    static LAST_SET:std::sync::atomic::AtomicI32=std::sync::atomic::AtomicI32::new(-1);
    if LAST_SET.swap(set,Ordering::Relaxed)!=set&&active()&&(600..1000).contains(&set) {
        super::log(format!("ASH anim set={set} anim={anim} known={:?} shared={}",map.direct.get(&set),map.shared.contains_key(&set)));
    }
    // 测试时记录卡顿：两次调用间隔超过 50ms 就记一笔（看卡顿是不是跟着某个修正走）
    static LAST_TICK:Mutex<Option<std::time::Instant>>=Mutex::new(None);
    if let Ok(mut last)=LAST_TICK.lock() {
        let now=std::time::Instant::now();
        if active() && let Some(prev)=*last && now.duration_since(prev).as_millis()>50 {
            super::log(format!("ASH hitch {}ms anim={anim} star_moved={} sites={}",now.duration_since(prev).as_millis(),STAR_APPLIED.load(Ordering::Relaxed),
                match STAR_SITES.lock().as_deref() {Ok(StarSites::Ready(l))=>l.len() as i64,Ok(StarSites::Scanning)=>-2,_=>-1}));
        }
        *last=Some(now);
    }
    let Ok(mut st)=PATCHES.lock() else{return};
    st.forms.tick(player,params,anim,elapsed);
    let orig=|params:&SoloParamRepository,st:&Patches,row:u32|->Option<(i32,u16)> {
        st.weapons.get(&row).copied().or_else(||params.get::<EquipParamWeapon>(row).map(|w|(w.behavior_variation_id(),w.sp_atkcategory())))
    };
    let asm=&player.chr_asm;
    let hand_row=|hand:ChrAsmHand|{let slot=asm.equipment.active_weapon_slot(hand) as usize;asm.equipment_param_ids.get(slot).copied().and_then(|id|weapon_row(params,id))};
    let right=if asm.equipment.arm_style==ChrAsmArmStyle::LeftBothHands {None} else {hand_row(ChrAsmHand::Right)};
    let chosen=if map.shared.contains_key(&set) || routes::uses_set(set) || map.direct.contains_key(&set) {
        skill_hand(asm.equipment.arm_style,set,|hand| {
            let row=if hand==ChrAsmHand::Right {right} else {hand_row(hand)};
            let Some(id)=row else {return HandArt::default()};
            HandArt{row,gem:mounted_art(player,params,hand),
                innate:params.get::<EquipParamWeapon>(id).map(|w|w.sword_arts_param_id())}
        },|id|params.get::<SwordArtsParam>(id as u32).map(|art|600+i32::from(art.sword_arts_type_new())))
    } else {HandArt::default()};
    st.route.tick(player,params,set,chosen.active());
    let asm=&player.chr_asm;
    let mut want_w:std::collections::HashMap<u32,(i32,u16)>=std::collections::HashMap::new();
    let mut want_a:std::collections::HashMap<u32,AtkWant>=std::collections::HashMap::new();
    let mut want_flag=false;
    let mut want_star=false;
    let mut notes:Vec<String>=Vec::new();
    // 6. 月光剑附魔
    if MOON_ON.load(Ordering::Relaxed)&&player.chr_ins.special_effect.entries().any(|e|MOON_BUFFS.contains(&e.param_id))
        && let Some(r)=right && let Some((v,_))=orig(params,&st,r) && v!=MOON_VARIATION {
        want_w.insert(r,(MOON_VARIATION,MOON_SPATK));
        notes.push(format!("月光剑附魔：{r} 借用暗月大剑重击"));
    }
    if let Some((art,owner_var,row))=map.resolve(set,chosen) {
        let original=orig(params,&st,row);
        let foreign=original.is_some_and(|(v,_)|v!=owner_var);
        if borrow_enabled()&&foreign&&let Some((rv,sp))=original
            &&art_of(art).is_some_and(|a|a.judges.iter().any(|j|needs_owner_row(
                resolve_id(params,rv,*j),resolve_id(params,owner_var,*j),chosen.gem==Some(art)))) {
            let sp=want_w.get(&row).map_or(sp,|w|w.1);
            want_w.insert(row,(owner_var,sp));
            notes.push(format!("借用原武器行为变体 {owner_var}"));
        }
        if let Some(fix)=FIXES.get(&art) {
            // 2. 属性补正
            if foreign&&ELEM_ON.load(Ordering::Relaxed) && let Some(w)=params.get::<EquipParamWeapon>(row) {
                let have=element_mask(w);
                let mut n=0;
                for (atk,mask) in &fix.elem {
                    if have&mask!=0 {continue;}
                    let Some(a)=params.get::<AtkParam_Pc>(*atk) else{continue};
                    let saved=st.atks.get(atk).copied().unwrap_or_else(||read_atk(a));
                    let best=[(MAG,a.atk_mag_correction()),(FIRE,a.atk_fire_correction()),(THUN,a.atk_thun_correction()),(DARK,a.atk_dark_correction())]
                        .into_iter().filter(|(m,_)|mask&m!=0).map(|(_,c)|c).max().unwrap_or(100);
                    want_a.entry(*atk).or_default().phys=Some(saved.corr[0].max(best));n+=1;
                }
                if n>0 {notes.push(format!("{n} 段属性攻击改按物理补正"));}
            }
            // 3. 成对武器判定点
            if foreign&&PAIRED_ON.load(Ordering::Relaxed)&&!fix.paired.is_empty() {
                if MERGE_HALVES.contains(&art) {
                    let mut ids=fix.paired.clone();ids.sort_unstable();
                    let saved=|id:u32|st.atks.get(&id).copied().or_else(||params.get::<AtkParam_Pc>(id).map(read_atk));
                    let mut merged=0;
                    for w in ids.windows(2) {
                        let (Some(r),Some(l))=(saved(w[0]),saved(w[1])) else{continue};
                        if half(&r)==Some(true)&&half(&l)==Some(false) {
                            want_a.entry(w[0]).or_default().add=l.corr;merged+=1;
                        }
                    }
                    notes.push(format!("{merged} 段左半补正并到右半"));
                } else {
                    for atk in &fix.paired {want_a.entry(*atk).or_default().unpair=true;}
                    notes.push(format!("{} 段成对判定点的左半改到右手武器",fix.paired.len()));
                }
            }
            // 4. 箭矢
            if !fix.ammo.is_empty()&&fix.ammo.iter().all(|j|resolves(params,ARROW_VARIATION,*j)) {
                for slot in 6..12usize {
                    let Some(r)=asm.equipment_param_ids.get(slot).copied().and_then(|id|weapon_row(params,id)) else{continue};
                    if let Some((v,sp))=orig(params,&st,r) && fix.ammo.iter().any(|j|!resolves(params,v,*j)) {
                        want_w.insert(r,(ARROW_VARIATION,sp));
                        notes.push(format!("箭矢 {r} 借用普通箭变体"));
                    }
                }
            }
        }
        // 7. 翁吉的连星
        if art==STAR_ART&&STAR_ON.load(Ordering::Relaxed)&&params.get::<EquipParamWeapon>(row).is_some_and(|w|w.equip_model_id()!=STAR_MODEL) {
            want_star=true;notes.push("星光特效改挂武器 300 号点".into());
        }
        if !notes.is_empty() {notes.insert(0,format!("战技 {art}"));}
    }
    // 正式战灰：手上武器装着翁吉的连星（905040）就提前在后台扫描，第一次放就有星光（每秒查一次）
    static STAR_CHECK:AtomicUsize=AtomicUsize::new(0);
    if STAR_ON.load(Ordering::Relaxed)&&STAR_CHECK.fetch_add(1,Ordering::Relaxed)%60==0
        &&!matches!(STAR_SITES.lock().as_deref(),Ok(StarSites::Ready(_))|Ok(StarSites::Scanning))
        &&[ChrAsmHand::Right,ChrAsmHand::Left].into_iter().any(|h|mounted_art(player,params,h)==Some(STAR_ART)) {
        super::log("ASH star: Onze's Line of Stars equipped, scanning ahead");
        star_prepare();
    }
    star_tick(want_star);
    // 5. 狩猎大蛇
    if set==SERPENT_SET {want_flag=true;notes.push("狩猎大蛇：挂拉卡德战标记 1908".into());}
    // ---- 应用：先还原不再需要的，再改需要的 ----
    let stale:Vec<u32>=st.weapons.keys().filter(|r|!want_w.contains_key(r)).copied().collect();
    for r in stale {
        if let Some((v,sp))=st.weapons.remove(&r) && let Some(w)=params.get_mut::<EquipParamWeapon>(r) {w.set_behavior_variation_id(v);w.set_sp_atkcategory(sp);}
    }
    for (r,(v,sp)) in &want_w {
        if !st.weapons.contains_key(r) && let Some(w)=params.get::<EquipParamWeapon>(*r) {st.weapons.insert(*r,(w.behavior_variation_id(),w.sp_atkcategory()));}
        if let Some(w)=params.get_mut::<EquipParamWeapon>(*r) {
            if w.behavior_variation_id()!=*v {w.set_behavior_variation_id(*v);}
            if w.sp_atkcategory()!=*sp {w.set_sp_atkcategory(*sp);}
        }
    }
    let stale:Vec<u32>=st.atks.keys().filter(|a|!want_a.contains_key(a)).copied().collect();
    for a in stale {
        if let Some(v)=st.atks.remove(&a) && let Some(row)=params.get_mut::<AtkParam_Pc>(a) {write_atk(row,&v);}
    }
    for (a,want) in &want_a {
        let Some(row)=params.get_mut::<AtkParam_Pc>(*a) else{continue};
        let saved=*st.atks.entry(*a).or_insert_with(||read_atk(row));
        let mut target=saved;
        if let Some(p)=want.phys {target.corr[0]=p;}
        for i in 0..5 {target.corr[i]=target.corr[i].saturating_add(want.add[i]);}
        if want.unpair {target.dmys=saved.dmys.map(unpair);}
        write_atk(row,&target);
    }
    let present=player.chr_ins.special_effect.entries().any(|e|e.param_id==SERPENT_FLAG);
    if want_flag&&!st.flag_added&&!present {player.chr_ins.apply_speffect(SERPENT_FLAG,false);st.flag_added=true;}
    if !want_flag&&st.flag_added {if present {player.chr_ins.remove_speffect(SERPENT_FLAG);} st.flag_added=false;}
    // ---- 日志与提示 ----
    let mut keys:Vec<String>=want_w.iter().map(|(r,(v,sp))|format!("w{r}:{v}/{sp}")).chain(want_a.iter().map(|(a,w)|format!("a{a}:{:?}/{}/{:?}",w.phys,w.unpair,w.add))).collect();
    keys.sort();
    if want_flag {keys.push("flag1908".into());}
    let signature=keys.join(",");
    if signature!=st.signature {
        if signature.is_empty() {
            super::log(format!("ASH fix end anim={anim} (restored)"));
            if let Ok(mut s)=BORROW_STATUS.lock() && !s.is_empty() && !s.starts_with("上次") {*s=format!("上次：{s}（已还原）");}
        } else {
            super::log(format!("ASH fix start anim={anim} {} | {signature}",notes.join("；")));
            if let Ok(mut s)=BORROW_STATUS.lock() {*s=notes.join("；");}
        }
        if set==808 {
            let effects:Vec<i32>=player.chr_ins.special_effect.entries().map(|e|e.param_id).filter(|id|(1700..1800).contains(id)||(100400..100500).contains(id)).collect();
            super::log(format!("ASH moon probe effects={effects:?}"));
        }
        st.signature=signature;
    }
}

/// 文本钩子（instance_description::lookup）：测试战灰的名字、简介、说明跟着当前战技走，不再显示 [ERROR]。
/// 仅拦截战灰表（GemName/GemInfo/GemCaption），避免 PROBE=1017 误伤同 ID 的红露滴圣杯瓶＋８（Goods 1017）。
pub fn gem_text(table:usize,query:i32,lookup:&dyn Fn(usize,i32)->*const u16)->Option<*const u16> {
    if query!=PROBE as i32 {return None;}
    // Goods（1000=红露滴圣杯瓶）与 Accessory（1000=红琥珀链坠）均存在 1000，战灰表无 1000
    if !lookup(table,1000).is_null() {return None;}
    let raw=lookup(table,10000);
    if raw.is_null() {return None;}
    let len=(0..4096).position(|i|unsafe {*raw.add(i)}==0)?;
    let sample=String::from_utf16_lossy(unsafe {std::slice::from_raw_parts(raw,len)});
    let is_gem_text=["战灰","戰灰","战技","戰技","Ash of War","skill","affinity"]
        .iter().any(|k|sample.contains(k));
    if !is_gem_text {return None;}
    let art=current();
    let (kind,text)=if sample.contains('\n') {
        (2u8,format!("固有战技测试用战灰\n\n战技：{}\n原武器：{}（{}）\n分类：{}",art.name,art.weapon,art.kind,art.group))
    } else if ["战灰","戰灰","Ash of War"].iter().any(|p|sample.starts_with(p)) {
        (0,format!("战灰：{}",art.name))
    } else {return Some(raw)};// 简介沿用原版战灰的那句
    static CACHE:LazyLock<Mutex<std::collections::HashMap<(usize,i32,u8),Box<[u16]>>>>=LazyLock::new(Default::default);
    let mut cache=CACHE.lock().ok()?;
    Some(cache.entry((table,art.id,kind)).or_insert_with(||text.encode_utf16().chain([0]).collect()).as_ptr())
}

/// 调试命令：复制右手当前武器（同强化、同质变），装上测试战灰后放进背包
pub fn give_probe_weapon(player:&PlayerIns)->Result<String,String> {
    let slot=player.chr_asm.equipment.active_weapon_slot(ChrAsmHand::Right) as usize;
    let weapon=player.chr_asm.equipment_param_ids.get(slot).copied().filter(|id|*id>=0).ok_or("右手没有武器")?;
    if weapon/10000==11 {return Err("右手是空手，先装备一把武器".into());}
    let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"参数未就绪")?;
    if weapon_row(params,weapon).is_none() {return Err(format!("找不到武器参数 {weapon}"));}
    if params.get::<EquipParamGem>(PROBE).is_none() {return Err(format!("找不到测试战灰行 {PROBE}"));}
    super::items::give(&[(weapon,1,PROBE as i32)])?;
    set_active(true);
    super::log(format!("ASH probe weapon given: {weapon} gem={PROBE}"));
    Ok(format!("已复制右手武器 {weapon} 并装上测试战灰：请到装备界面换上新武器"))
}

fn results_path()->std::path::PathBuf {crate::LOG_PATH.with_file_name("ash-probe-results.tsv")}
pub fn record(verdict:Verdict) {
    let art=current();
    let Some((weapon,kind))=RIGHT.lock().ok().and_then(|r|*r) else{super::log("ASH verdict skipped: no right weapon");return};
    if let Ok(mut v)=VERDICTS.lock() {v.retain(|(a,k,_)|!(*a==art.id&&*k==kind));v.push((art.id,kind,verdict));}
    use std::io::Write;
    let new=!results_path().exists();
    if let Ok(mut file)=std::fs::OpenOptions::new().create(true).append(true).open(results_path()) {
        if new {let _=writeln!(file,"战技\t战技名\t原武器\t原类型\t分类\t测试武器\t测试类型\t预测\t结果");}
        let p=prediction_text(art.id,weapon);
        let _=writeln!(file,"{}\t{}\t{}\t{}\t{}\t{weapon}\t{}\t{p}\t{}",art.id,art.name,art.weapon,art.kind,art.group,kind_name(kind),verdict.label());
    }
    super::log(format!("ASH verdict art={} {} weapon={weapon} kind={} result={}",art.id,art.name,kind_name(kind),verdict.label()));
}
fn prediction_text(art:i32,weapon:i32)->String {
    match PREDICTION.lock().ok().and_then(|p|*p).filter(|(a,w,_,_)|*a==art&&*w==weapon) {
        Some((_,_,_,0))=>"无判定".into(),
        Some((_,_,ok,n))=>format!("{ok}/{n}"),
        None=>"未知".into(),
    }
}
/// 当前武器类型下某个战技的结果标记
pub fn mark(art:i32)->&'static str {
    let kind=RIGHT.lock().ok().and_then(|r|*r).map_or(0,|r|r.1);
    VERDICTS.lock().ok().and_then(|v|v.iter().find(|(a,k,_)|*a==art&&*k==kind).map(|x|x.2.mark())).unwrap_or(" ")
}

/// 界面线程：热键（只在测试开启时响应；在输入框里打字时不响应）。
/// PgUp/PgDn 切换，Delete=能用、Insert=部分、Backspace=不能用（Home 是模组的「结算」、End 是「跳过」，不能占用）
pub fn hotkeys(ui:&hudhook::imgui::Ui) {
    if !active()||!super::input::foreground()||ui.io().want_text_input {return;}
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState,VK_PRIOR,VK_NEXT,VK_DELETE,VK_INSERT,VK_BACK};
    static HELD:[AtomicBool;5]=[const{AtomicBool::new(false)};5];
    for (i,vk) in [VK_PRIOR,VK_NEXT,VK_DELETE,VK_INSERT,VK_BACK].into_iter().enumerate() {
        let down=unsafe {GetAsyncKeyState(i32::from(vk.0))}<0;
        if down&&!HELD[i].swap(true,Ordering::Relaxed) {
            match i {0=>step(-1),1=>step(1),2=>record(Verdict::Works),3=>record(Verdict::Partial),_=>record(Verdict::Broken)}
        } else if !down {HELD[i].store(false,Ordering::Relaxed);}
    }
}

/// 屏幕上方的测试提示
pub fn draw_hud(ui:&hudhook::imgui::Ui) {
    if !active() {return;}
    let art=current();
    let right=RIGHT.lock().ok().and_then(|r|*r);
    let applied=APPLIED.lock().map_or(-1,|a|*a);
    let lines=[
        format!("固有战技测试 [{}/{}] {} {}  {}",index()+1,queue().len(),art.id,art.name,mark(art.id)),
        format!("原武器：{}（{}）    当前右手：{}",art.weapon,art.kind,right.map_or("无".into(),|(id,k)|format!("{id}（{}）",kind_name(k)))),
        format!("{}分类：{}    行为判定：{}{}",if art.sample{"【样本】"}else{""},art.group,right.map_or("未知".into(),|(w,_)|prediction_text(art.id,w)),
            if art.weapon_dummy>0 {format!("    武器点位弹体 {}",art.weapon_dummy)} else {String::new()}),
        if applied==art.id {"PgUp/PgDn 切换 · Delete 能用 · Insert 部分 · Backspace 不能用 · 若战技没变，切一下武器再切回来".into()} else {"正在写入参数…".into()},
    ];
    let draw=ui.get_foreground_draw_list();
    // 放在画面最上方，不挡测伤人偶的伤害数字
    let mut y=ui.io().display_size[1]*0.008;
    for (i,text) in lines.iter().enumerate() {
        let x=(ui.io().display_size[0]-ui.calc_text_size(crate::i18n::t(text))[0])*0.5;
        let color=if i==0 {hudhook::imgui::ImColor32::from_rgb(240,200,120)} else {hudhook::imgui::ImColor32::from_rgb(225,225,225)};
        draw.add_text([x+1.5,y+1.5],hudhook::imgui::ImColor32::from_rgba(0,0,0,210),crate::i18n::t(text));
        draw.add_text([x,y],color,crate::i18n::t(text));
        y+=ui.text_line_height_with_spacing();
    }
    let status=borrow_status();
    if !status.is_empty() {
        let x=(ui.io().display_size[0]-ui.calc_text_size(crate::i18n::t(&status))[0])*0.5;
        draw.add_text([x+1.5,y+1.5],hudhook::imgui::ImColor32::from_rgba(0,0,0,210),crate::i18n::t(&status));
        draw.add_text([x,y],hudhook::imgui::ImColor32::from_rgb(150,210,255),crate::i18n::t(&status));
    }
}

/// 调试台里的“固有战技测试”页
/// 正式失色战灰的编号：本体 90000+战技号，DLC 900000+战技号（scene-builder/SomberAshAssets）
pub fn somber_gem(art:i32)->Option<u32> {
    let params=unsafe {SoloParamRepository::instance()}.ok()?;
    [90000+art,900000+art].into_iter().map(|id|id as u32).find(|id|params.get::<EquipParamGem>(*id).is_some_and(|g|g.sword_arts_param_id()==art))
}
pub fn draw_tab(ui:&hudhook::imgui::Ui,send:&mut dyn FnMut(),give:&mut dyn FnMut(u32)) {
    ui.text_wrapped(crate::i18n::t("右手装备要测试的武器，点下面的按钮复制一把装上测试战灰的同款武器，换上它后用 PgUp/PgDn 切换战技。Delete=能用、Insert=部分能用、Backspace=不能用，结果写入 runtime\\ash-probe-results.tsv。"));
    if ui.button(crate::i18n::t("复制右手武器并装上测试战灰")) {send();}
    ui.same_line();
    let mut on=ACTIVE.load(Ordering::Relaxed);
    if ui.checkbox(crate::i18n::t("测试开启（热键与提示）"),&mut on) {set_active(on);}
    // 正式战灰（商店、随机池里的那颗）
    let art=current();
    match somber_gem(art.id) {
        Some(gem)=>{if ui.button(crate::i18n::t(&format!("发放正式战灰：{}（{gem}）",art.name))) {give(0x8000_0000|gem);}}
        None=>ui.text_disabled(crate::i18n::t("这个战技没有正式战灰（regulation 里找不到）")),
    }
    ui.same_line();
    if ui.button(crate::i18n::t(&format!("发放全部 {} 颗正式战灰",ARTS.len()))) {
        for a in ARTS.iter() {if let Some(gem)=somber_gem(a.id) {give(0x8000_0000|gem);}}
    }
    if ui.button(crate::i18n::t("上一个")) {step(-1);}
    ui.same_line();if ui.button(crate::i18n::t("下一个")) {step(1);}
    ui.same_line();if ui.button(crate::i18n::t("能用")) {record(Verdict::Works);}
    ui.same_line();if ui.button(crate::i18n::t("部分")) {record(Verdict::Partial);}
    ui.same_line();if ui.button(crate::i18n::t("不能用")) {record(Verdict::Broken);}
    ui.text(crate::i18n::t("战技期间的修正（默认全开；关掉可对比修正前）："));
    for (flag,name,label) in [(&BORROW_ON,"borrow","借用原武器行为参数"),(&ELEM_ON,"element","纯属性攻击在无属性武器上按物理补正"),
        (&PAIRED_ON,"paired","成对武器左半的判定点改到右手武器"),(&MOON_ON,"moon","月光剑附魔时借用暗月大剑重击（试验）"),
        (&STAR_ON,"star","翁吉的连星：星光特效改挂到武器 300 号点（试验）")] {
        let mut on=flag.load(Ordering::Relaxed);
        if ui.checkbox(crate::i18n::t(label),&mut on) {toggle(flag,name,on);}
    }
    let status=borrow_status();
    if !status.is_empty() {ui.text_wrapped(crate::i18n::t(&status));}
    ui.separator();
    let mut all=SHOW_ALL.load(Ordering::Relaxed);
    if ui.checkbox(crate::i18n::t(&format!("显示全部（含已确认没问题的；默认只列待测的 {} 个）",PENDING.len())),&mut all) {set_show_all(all);}
    let current=index();
    ui.child_window("##ash-probe-list").size([0.0,0.0]).build(|| {
        for (i,art) in queue().into_iter().map(|k|&ARTS[k]).enumerate() {
            let label=format!("{} {:>3}. {}{} {}  ·  {}（{}）· {}##ash-{}",mark(art.id),i+1,if art.sample{"★"}else{""},art.id,art.name,art.weapon,art.kind,art.group,art.id);
            if ui.selectable_config(crate::i18n::t(&label)).selected(i==current).build() {select(i);}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn probe_list_is_complete_and_unique() {
        assert_eq!(ARTS.len(),136);
        assert!(!ARTS.iter().any(|a|[1007,5461,5330,5150,1187,1188,1001,1002,1018,1195,1165,1199,4990].contains(&a.id)));
        let ids:std::collections::HashSet<_>=ARTS.iter().map(|a|a.id).collect();
        assert_eq!(ids.len(),ARTS.len());
        assert!(ARTS.iter().all(|a|a.id>=1000&&!a.name.is_empty()&&!a.weapon.is_empty()));
        assert_eq!(ARTS.iter().filter(|a|a.sample).count(),15);
        assert!(ARTS.iter().take(15).all(|a|a.sample),"samples come first");
        assert!(ARTS.iter().all(|a|(a.group=="无判定"||a.group=="规则未覆盖")==a.judges.is_empty()));
        assert!(ARTS.iter().any(|a|a.id==1036&&a.name=="死亡刀刃"));
    }
    #[test]
    fn probe_list_matches_the_released_somber_ashes() {
        let released:std::collections::HashSet<i32>=include_str!("../../scene-assets/somber-ash-arts.txt").lines().map(str::trim).filter(|l|!l.is_empty()).map(|l|l.parse().unwrap()).collect();
        let listed:std::collections::HashSet<i32>=ARTS.iter().map(|a|a.id).collect();
        assert_eq!(released,listed,"ash_probe_arts.tsv and scene-assets/somber-ash-arts.txt must list the same skills");
    }
    #[test]
    fn probe_row_never_enters_random_or_shop_pools() {
        assert!(!include_str!("../../scene-assets/unrestricted-ashes.txt").lines().any(|l|l.trim()==PROBE.to_string()));
        assert!(!include_str!("../../scene-assets/shop-catalog.txt").lines().any(|l|l.starts_with(&format!("4|{PROBE}|"))));
    }
    #[test]
    fn rule_h_ids_and_saved_verdicts() {
        assert_eq!(behavior_ids(101,3900),[300_101_900,300_100_900,300_000_900]);
        assert_eq!(behavior_ids(200,6522),[600_200_522,600_200_522,600_000_522]);
        assert_eq!(behavior_ids(305,120),[100_305_120,100_300_120,100_000_120]);
        let text="战技\t战技名\t原武器\t原类型\t分类\t测试武器\t测试类型\t预测\t结果\n1036\t死亡刀刃\t黑刀\t匕首\t专属行\t2000000\t直剑\t0/2\t部分\n1036\t死亡刀刃\t黑刀\t匕首\t专属行\t2000000\t直剑\t0/2\t能用\n5000\t伤龙斩\t猎龙大刀\t大太刀\t通用\t1000000\t匕首\t1/5\t不能用\n";
        assert_eq!(load_verdicts(text),vec![(1036,3,Verdict::Works),(5000,1,Verdict::Broken)]);
    }
    #[test]
    fn borrow_only_for_sets_owned_by_listed_arts() {
        let ours:std::collections::HashSet<i32>=ARTS.iter().map(|a|a.id).collect();
        assert_eq!(pick_art(&[1055,1012],&ours),None);
        assert_eq!(pick_art(&[1039],&ours),Some(1039));
        assert_eq!(pick_art(&[503,4990],&ours),None,"kick shares its animation with a common ash");
        assert_eq!(pick_art(&[101,5590],&ours),None);
        assert_eq!(pick_art(&[],&ours),None);
    }
    #[test]
    fn shared_animation_requires_the_mounted_skill_and_its_hand() {
        use ChrAsmArmStyle::*;
        let mut map=Owners::default();
        map.shared.insert(814,vec![(239,None),(1014,Some(314))]);
        map.shared.insert(812,vec![(1012,Some(315)),(1055,Some(215))]);
        let flame=HandArt{row:Some(118_020_000),gem:Some(1014),innate:Some(239)};
        let dragon=HandArt{row:Some(1_230_000),gem:None,innate:Some(239)};
        let native=HandArt{row:Some(3_140_000),gem:None,innate:Some(1014)};
        let read=|style,r,l|skill_hand(style,814,|h|if h==ChrAsmHand::Right {r} else {l},|_|Some(814));
        let target=Some((1014,314,118_020_000));
        assert_eq!(map.resolve(814,read(OneHanded,flame,dragon)),target);
        assert_eq!(map.resolve(814,read(OneHanded,dragon,flame)),None);
        assert_eq!(map.resolve(814,read(OneHanded,native,flame)),None);
        assert_eq!(read(OneHanded,native,dragon).active(),Some(1014));
        assert_eq!(map.resolve(814,read(LeftBothHands,dragon,flame)),target);
        assert_eq!(map.resolve(814,read(RightBothHands,dragon,flame)),None);
        assert_eq!(map.resolve(814,read(EmptyHanded,flame,flame)),None);
        assert_eq!(map.resolve(814,HandArt{gem:Some(239),..native}),None);
        assert_eq!(map.resolve(812,HandArt{gem:Some(1055),..flame}),Some((1055,215,118_020_000)));
    }
    #[test]
    fn shield_and_bow_prioritize_the_matching_left_hand_only() {
        use ChrAsmArmStyle::*;
        let mut map=Owners::default();
        for (set,art) in [(952,5440),(948,5370),(769,1169),(971,5600)] {
            map.direct.insert(set,(art,222));
            let right=HandArt{row:Some(10),gem:Some(art),innate:None};
            let left=HandArt{row:Some(20),gem:Some(art),innate:None};
            let choose=|style,l|skill_hand(style,set,|h|if h==ChrAsmHand::Right {right} else {l},|id|(id==art).then_some(set));
            assert_eq!(map.resolve(set,choose(OneHanded,left)),Some((art,222,20)));
            assert_eq!(map.resolve(set,choose(RightBothHands,left)),Some((art,222,10)));
            assert_eq!(map.resolve(set,choose(OneHanded,HandArt{gem:Some(239),..left})),Some((art,222,10)));
            assert_eq!(map.resolve(set,choose(LeftBothHands,HandArt{gem:Some(239),..left})),None);
        }
    }
    #[test]
    fn universal_projectile_is_replaced_only_for_a_mounted_skill() {
        let common=Some(300000900);
        let flame=Some(300314900);
        assert!(needs_owner_row(common,flame,true));
        assert!(!needs_owner_row(common,flame,false));
        assert!(needs_owner_row(None,flame,false));
        assert!(needs_owner_row(Some(300211900),flame,false));
        assert!(!needs_owner_row(flame,flame,true));
        assert!(!needs_owner_row(flame,None,true));
    }
    #[test]
    fn fix_table_parses() {
        assert!(FIXES.keys().all(|a|art_of(*a).is_some()),"every fix belongs to a listed art");
        assert_eq!(FIXES[&1011].elem.len(),7);
        assert!(FIXES[&1011].elem.iter().all(|(_,m)|*m==MAG|FIRE|THUN|DARK));
        assert_eq!(FIXES[&5600].ammo,vec![900,901]);
        assert!(FIXES[&5130].paired.contains(&700000312));
        assert_eq!((unpair(10120),unpair(11100),unpair(130),unpair(-1)),(10120,10100,130,-1));
    }
    #[test]
    fn star_event_pattern() {
        let mut b=Vec::new();for v in [450_976i32,10800,-1,65792] {b.extend_from_slice(&v.to_le_bytes());}
        assert!(star_memory::is_event(&b,&[STAR_DMY]));
        assert!(!star_memory::is_event(&b,&[STAR_FALLBACK]));
        assert!(star_memory::is_event(&b,&[STAR_DMY,STAR_FALLBACK]));
        b[0..4].copy_from_slice(&450_980i32.to_le_bytes());assert!(!star_memory::is_event(&b,&[STAR_DMY]));
    }
    #[test]
    fn pending_queue_lists_only_unconfirmed_arts() {
        assert!(PENDING.iter().all(|p|art_of(*p).is_some()),"pending arts are listed");
        assert_eq!(queue().len(),PENDING.len());
        assert!(queue().iter().all(|&k|PENDING.contains(&ARTS[k].id)));
    }
    #[test]
    fn halves_are_told_apart() {
        let mut v=AtkValues{corr:[39,39,39,39,39],dmys:[-1;32]};
        v.dmys[0]=10100;assert_eq!(half(&v),Some(true));
        v.dmys[0]=11100;assert_eq!(half(&v),Some(false));
        v.dmys[0]=100;assert_eq!(half(&v),None);
        assert!(FIXES[&5130].paired.len()==12&&MERGE_HALVES.contains(&5130));
    }
    #[test]
    fn stepping_wraps_both_ways() {
        select(0);step(-1);assert_eq!(index(),queue().len()-1);step(1);assert_eq!(index(),0);
    }
    #[test]
    fn gem_text_ignores_goods_tables_for_flask_1017() {
        let to_u16=|s:&str|->Vec<u16>{s.encode_utf16().chain([0]).collect()};
        let flask_name=to_u16("红露滴圣杯瓶");
        let glass_name=to_u16("玻璃碎片");
        let glass_info=to_u16("肮脏的玻璃碎片，是垃圾残渣");
        let glass_cap=to_u16("肮脏的玻璃碎片。\n是垃圾残渣。");
        let gem_name=to_u16("战灰：狮子斩");
        let gem_info=to_u16("可赋予武器战技、属性的物品");
        let gem_cap=to_u16("能赋予武器属性、战技的战灰。\n战技：狮子斩");

        // Goods tables (have ID 1000 + ID 10000 = 玻璃碎片) must NEVER be intercepted for query 1017
        assert!(gem_text(1,PROBE as i32,&|_,q|match q {1000=>flask_name.as_ptr(),10000=>glass_name.as_ptr(),_=>std::ptr::null()}).is_none());
        assert!(gem_text(2,PROBE as i32,&|_,q|match q {1000=>flask_name.as_ptr(),10000=>glass_info.as_ptr(),_=>std::ptr::null()}).is_none());
        assert!(gem_text(3,PROBE as i32,&|_,q|match q {1000=>flask_name.as_ptr(),10000=>glass_cap.as_ptr(),_=>std::ptr::null()}).is_none());
        // Even if 1000 were null, non-gem text like 玻璃碎片 must NOT be returned
        assert!(gem_text(4,PROBE as i32,&|_,q|match q {10000=>glass_name.as_ptr(),_=>std::ptr::null()}).is_none());

        // Real Gem tables (no ID 1000, ID 10000 is Lion's Claw Ash of War) still work
        assert!(gem_text(11,PROBE as i32,&|_,q|match q {10000=>gem_name.as_ptr(),_=>std::ptr::null()}).is_some());
        assert_eq!(gem_text(12,PROBE as i32,&|_,q|match q {10000=>gem_info.as_ptr(),_=>std::ptr::null()}),Some(gem_info.as_ptr()));
        assert!(gem_text(13,PROBE as i32,&|_,q|match q {10000=>gem_cap.as_ptr(),_=>std::ptr::null()}).is_some());
    }
}
