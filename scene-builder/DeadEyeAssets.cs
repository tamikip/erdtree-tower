using SoulsFormats;
using SoulsFormats.Cryptography;

/// HansFix 死瞳（职业出身 3）需要的参数行与文本：
/// - EquipParamWeapon 1095000「死瞳匕首」：复制单刃小刀 1090000，保留出血，不能安装战灰、不能改质、不能强化（同陨石杖）、不能出售，补正力量 D 59 / 敏捷 A 174；
/// - 死瞳标记：SwordArtsParam 995（碎步复制，不消耗专注值，名称「死瞳标记」，左手拿着也用自己的战技，同盾）；接触伤害 行为 100109990 → 弹体 10950000 → 攻击 109990（冲击力「中」，削韧照匕首轻攻击；伤害由 DLL 每秒改成固定攻击力 = 匕首面板 ×2，见 deadeye_mark.rs sync_contact_power）；
///   引爆 行为 100109991 → 弹体 10950001 → 攻击 109991（大硬直、高削韧、几乎不掉血）；SpEffectParam 9810063 标记（受到的伤害 ×1.10，35 秒）、9810064～9810070 打满异常条；
/// - SpEffectParam / SpEffectVfxParam 9810060～9810062：拉弓第一阶段、第二阶段（持续，射出才摘）与第二阶段射出（一次性）。
///   特效与音效是实验台定下的：第一阶段 690020（头部点位 92）；第二阶段再加 440150（点位 220，音效 440151）；射出 440750（武器点位 10130，音效 440751）。
///   阶段加成写在同一行：攻击力 ×1.15（第二阶段 ×1.15×1.30）、失衡值 ×1.5、冲击力（攻击方硬直等级）换成大弓普通射击那支大箭的等级；
/// - 射击变体（编号规则见 native/src/deadeye_ids.rs）：普通射击 = 105VVVVJJJ 里 JJJ 300～499 的行（同一种弹药有好几个，不同武器、不同手用不同的）；
///   · 第二阶段的箭：箭与大箭的普通射击复制到 +Stage2Copy，弹体 +980000，打开穿透、追踪 360 度/秒、寿命与射程 ×3，近身 1.5 米停止追踪；
///   · 瞳箭（+EyeCopy）：小弓的第二阶段（弹体 +970000）、弩炮有瞳时的每一发（弹体 +960000），不停止追踪，同一个敌人每隔 1 秒能再打中一次；
///   · 跳射（+JumpCopy）：所有普通射击原样复制一份，鹰隼跃射在伤害里按编号认出来；
///   DLL 在弹体钩子里把这一箭的行为编号换成对应的变体（见 native/src/deadeye.rs rewrite_spawn）；
/// - 大弓装连续射击（820/825）、宿灵射击（830/835）：8 种大箭各 4 行，行为 1051VV8xx、弹体 20005V2x/3x、攻击 51VV8xx。
///   新行 = 这种大箭的普通射击行 + 长弓版战技相对普通箭改过的字段；伤害、削精力、失衡值等修正按「大箭自己的 × 长弓战技的 / 100」，
///   硬直等级保留大箭的；体力消耗直接用长弓战技的数值。DLL 在玩家不是死瞳时把这 32 个弹体改成不出箭（见 deadeye.rs）。
static class DeadEyeAssets {
    public const int Dagger=1095000,DaggerTemplate=1090000;
    public const float DaggerStr=59f,DaggerDex=174f;
    public const int Stage1=9810060,Stage2=9810061,Release=9810062,StageClear=9810074;
    /// 拉弓阶段特效的叠加类别：「同类只留一个、新的顶掉旧的」（130～180 里原版和本模组都没用的 170）。
    /// 联机时摘特效不会同步给别人，挂特效会：拉弓阶段的几行放进同一类，换阶段、射出、取消时挂一个同类的特效就能在所有人那里顶掉旧的
    const int StageCategory=170;
    /// 死瞳标记：战技行（碎步 800 复制，不消耗专注值）、敌人身上的标记、打满异常条（中毒、腐败、出血、咒死、冻伤、催眠、发狂）
    /// 远程武器灵巧补正用的属性补正复制行：原编号 + 这个偏移（runtime 同名常量）
    public const int DexAeOffset=1000;
    public const int MarkArts=995,QuickstepArts=800,MarkFp=0,Mark=9810063,FillFirst=9810064;
    /// 接触 / 引爆：行为（死瞳匕首的行为变体 109）、弹体、攻击
    public const int DetonateBehavior=100109991,DetonateBullet=10950001,DetonateAtk=109991;
    /// 接触伤害（行为、弹体、攻击）
    public static readonly (int behavior,int bullet,int atk)[] Contacts=[(100109990,10950000,109990)];
    /// 死瞳标记的冲击力：中（AtkParam dmgLevel 2）
    const int ContactLevel=2;
    const float MarkSeconds=35f,MarkDamageTaken=1.10f,ContactCorrection=200f,Buildup=9999f;
    static readonly (int template,string field)[] Fills={(3176,"poizonAttackPower"),(3311,"diseaseAttackPower"),(3191,"bloodAttackPower"),(6800,"curseAttackPower"),(3141,"freezeAttackPower"),(3151,"sleepAttackPower"),(6750,"madnessAttackPower")};
    const int GreatArrowShot=105100300;
    const float Stage1Attack=1.15f,Stage2Attack=1.30f,Poise=1.5f;
    /// 弓弩的射击行为与死瞳的变体编号（native/src/deadeye_ids.rs 同名常量，两边必须一致）：
    /// 105VVVVJJJ，JJJ 300～499 是普通射击（同一种弹药有好几个，不同武器、不同手用不同的）；变体 = 原编号 + 千万级偏移
    const int ShotsFrom=105000000,ShotsTo=105400000,ArrowsTo=105200000,GreatArrowsFrom=105100000,BallistaFrom=105300000;
    const int Stage2Copy=10000000,EyeCopy=20000000,JumpCopy=30000000;
    static bool NormalShot(PARAM.Row r)=>r.ID>=ShotsFrom&&r.ID<ShotsTo&&r.ID%1000>=300&&r.ID%1000<500;
    const int StageBulletOffset=980000,Homing=360;
    /// 小弓射出的第二阶段箭（行为 +EyeCopy、弹体 +970000）与弩炮的瞳箭（弹体 +960000）：一直追踪锁定的目标，绕回来每隔 LightRehit 秒能再打中同一个敌人
    const int LightBulletOffset=970000,BallistaBulletOffset=960000;
    const float LightRehit=1.0f;
    /// 死瞳专属余烬：轻弦、羽落之身（跳射的行为副本见 JumpCopy；命定之瞳借用黑剑战技的斩击球，不用新行）
    const int LightString=9810072,Featherfall=9810073;
    const float LightStringRate=0.5f,FeatherfallLoad=3f;
    /// 余烬拾取显示物品（ember_notice GOODS_BASE、图标 65000 起）；序号同 Ember::index()，说明与 src/embers.rs 一致
    /// 图标借用已有的（65025、65001）：往菜单图集加图标后游戏启动卡死，先不加
    const int EmberGoods=9900000,EmberIcon=65000;
    /// 死瞳的卢恩（native/src/deadeye_rune.rs）：复制玛尔基特的囚具（使用动画 64），图标借用死王子的修复卢恩（8183）；
    /// 用了给自己挂空特效 RuneMark（0.5 秒），DLL 认这个特效记录 / 回归位置。不消耗、不能寄存，编号要小于 0x800000（商店不用低位副本）
    public const int Rune=7500120,RuneMark=9810075,RuneTemplate=2140,RuneIconSource=8183;
    /// 余烬显示物品用死瞳自己的图标（63051–63059，菜单图集要装 deadeye-atlas 生成的 01_common）；环境变量 DEADEYE_OWN_ICONS=1 时开（试验）
    static bool OwnIcons=>Environment.GetEnvironmentVariable("DEADEYE_OWN_ICONS")=="1";
    static (int index,int icon,string zh,string tw,string en,string zhInfo,string twInfo,string enInfo)[] EmberTexts=>[
        (51,25,"铁簇的重量","鐵簇的重量","Weight of the Iron Head","物理箭矢与弩箭\n造成的伤害翻倍","物理箭矢與弩箭\n造成的傷害翻倍","Physical arrows and bolts\ndeal double damage"),
        (52,1,"交错的箭羽","交錯的箭羽","Crossed Fletching","属性箭矢命中时随机附加 25 点异常\n异常箭矢命中时追加 30% 随机属性伤害","屬性箭矢命中時隨機附加 25 點異常\n異常箭矢命中時追加 30% 隨機屬性傷害","Elemental arrows inflict 25 random ailment buildup on hit;\nailment arrows add 30% random elemental damage"),
        (53,25,"轻弦","輕弦","Light String","跳跃与射箭消耗的精力\n降低 50%","跳躍與射箭消耗的精力\n降低 50%","Stamina spent jumping and shooting\nis reduced by 50%"),
        (54,25,"鹰隼跃射","鷹隼躍射","Hawk's Leaping Shot","跳跃中射出的箭矢与弩箭\n造成的伤害提高 40%","跳躍中射出的箭矢與弩箭\n造成的傷害提高 40%","Arrows and bolts shot while jumping\ndeal 40% more damage"),
        (55,25,"命定之瞳","命定之瞳","Eye of Destined Death","死瞳标记更难引爆（所需点数 ×1.5）\n引爆时炸开命定之死斩击球\n范围伤害并附加命定之死\n最大生命降低 10%，持续 45 秒","死瞳標記更難引爆（所需點數 ×1.5）\n引爆時炸開命定之死斬擊球\n範圍傷害並附加命定之死\n最大生命降低 10%，持續 45 秒","Death Marks are harder to detonate (points needed ×1.5);\ndetonating bursts the Black Blade's Destined Death slash sphere (area damage),\ninflicting Destined Death: max HP −10% for 45 seconds"),
        (56,25,"静默之瞳","靜默之瞳","Silent Eye","死瞳标记存在期间敌人不受伤害\n伤害累积到引爆时 ×1.3 结算\n到期未引爆则 ×0.75 结算","死瞳標記存在期間敵人不受傷害\n傷害累積到引爆時 ×1.3 結算\n到期未引爆則 ×0.75 結算","While Death Marked, enemies take no damage;\nthe damage is stored and dealt ×1.3 on detonation,\nor ×0.75 if the mark expires"),
        (57,25,"循迹箭羽","循跡箭羽","Seeking Fletching","射出的箭矢与弩箭\n追踪锁定的目标","射出的箭矢與弩箭\n追蹤鎖定的目標","Your arrows and bolts\nhome in on the locked-on target"),
        (58,25,"羽落之身","羽落之身","Featherfall","翻滚动作永远轻一档\n（中→轻、重→中、过重→重）","翻滾動作永遠輕一檔\n（中→輕、重→中、過重→重）","Your rolls are always one weight class lighter\n(medium→light, heavy→medium, overloaded→heavy)"),
        (59,25,"无尽箭筒","無盡箭筒","Endless Quiver","大箭不再消耗","大箭不再消耗","Great arrows are no longer consumed"),
    ];
    /// 余烬熔炉等事件房的对话菜单（menu_dlc02 第 33 张表）：死瞳余烬的名字与「换取这一枚？」三种确认句（30000100/200/300/400 + 序号）
    /// 由 cargo run --example event_dialog_text 生成后摘出死瞳的 9 枚（简体、繁体、英文）；余烬说明改了要重新生成
    static (int id,string zh,string tw,string en)[] EventTexts=>[
        // 梅琳娜对话菜单的储物箱选项（native/src/native_talk.rs STORAGE_OPTION）
        (9500122,"储物箱","儲物箱","Storage Chest"),
        (9500123,"保存并退出","儲存並退出","Save and Leave"),
        (9500124,"旅程存档管理","旅程存檔管理","Journey Slots"),
        (30000151,"铁簇的重量","鐵簇的重量","Weight of the Iron Head"),
        (30000152,"交错的箭羽","交錯的箭羽","Crossed Fletching"),
        (30000153,"轻弦","輕弦","Light String"),
        (30000154,"鹰隼跃射","鷹隼躍射","Hawk's Leaping Shot"),
        (30000155,"命定之瞳","命定之瞳","Eye of Destined Death"),
        (30000156,"静默之瞳","靜默之瞳","Silent Eye"),
        (30000157,"循迹箭羽","循跡箭羽","Seeking Fletching"),
        (30000158,"羽落之身","羽落之身","Featherfall"),
        (30000159,"无尽箭筒","無盡箭筒","Endless Quiver"),
        (30000251,"[传说] 铁簇的重量\n物理箭矢与弩箭\n造成的伤害翻倍\n销毁已选的余烬，换取这一枚？","[傳說] 鐵簇的重量\n物理箭矢與弩箭\n造成的傷害翻倍\n銷燬已選的餘燼，換取這一枚？","[Legendary] Weight of the Iron Head\nPhysical arrows and bolts\ndeal double damage\nBurn your selected ember to receive this one?"),
        (30000252,"[史诗] 交错的箭羽\n属性箭矢命中时随机附加 25 点异常\n异常箭矢命中时追加 30% 随机属性伤害\n销毁已选的余烬，换取这一枚？","[史詩] 交錯的箭羽\n屬性箭矢命中時隨機附加 25 點異常\n異常箭矢命中時追加 30% 隨機屬性傷害\n銷燬已選的餘燼，換取這一枚？","[Epic] Crossed Fletching\nElemental arrows inflict 25 random ailment buildup on hit;\nailment arrows add 30% random elemental damage\nBurn your selected ember to receive this one?"),
        (30000253,"[史诗] 轻弦\n跳跃与射箭消耗的精力\n降低 50%\n销毁已选的余烬，换取这一枚？","[史詩] 輕弦\n跳躍與射箭消耗的精力\n降低 50%\n銷燬已選的餘燼，換取這一枚？","[Epic] Light String\nStamina spent jumping and shooting\nis reduced by 50%\nBurn your selected ember to receive this one?"),
        (30000254,"[史诗] 鹰隼跃射\n跳跃中射出的箭矢与弩箭\n造成的伤害提高 40%\n销毁已选的余烬，换取这一枚？","[史詩] 鷹隼躍射\n跳躍中射出的箭矢與弩箭\n造成的傷害提高 40%\n銷燬已選的餘燼，換取這一枚？","[Epic] Hawk's Leaping Shot\nArrows and bolts shot while jumping\ndeal 40% more damage\nBurn your selected ember to receive this one?"),
        (30000255,"[传说] 命定之瞳\n死瞳标记更难引爆（所需点数 ×1.5）\n引爆时炸开命定之死斩击球\n范围伤害并附加命定之死\n最大生命降低 10%，持续 45 秒\n销毁已选的余烬，换取这一枚？","[傳說] 命定之瞳\n死瞳標記更難引爆（所需點數 ×1.5）\n引爆時炸開命定之死斬擊球\n範圍傷害並附加命定之死\n最大生命降低 10%，持續 45 秒\n銷燬已選的餘燼，換取這一枚？","[Legendary] Eye of Destined Death\nDeath Marks are harder to detonate (points needed ×1.5);\ndetonating bursts the Black Blade's Destined Death slash sphere (area damage),\ninflicting Destined Death: max HP −10% for 45 seconds\nBurn your selected ember to receive this one?"),
        (30000256,"[传说] 静默之瞳\n死瞳标记存在期间敌人不受伤害\n伤害累积到引爆时 ×1.3 结算\n到期未引爆则 ×0.75 结算\n销毁已选的余烬，换取这一枚？","[傳說] 靜默之瞳\n死瞳標記存在期間敵人不受傷害\n傷害累積到引爆時 ×1.3 結算\n到期未引爆則 ×0.75 結算\n銷燬已選的餘燼，換取這一枚？","[Legendary] Silent Eye\nWhile Death Marked, enemies take no damage;\nthe damage is stored and dealt ×1.3 on detonation,\nor ×0.75 if the mark expires\nBurn your selected ember to receive this one?"),
        (30000257,"[史诗] 循迹箭羽\n射出的箭矢与弩箭\n追踪锁定的目标\n销毁已选的余烬，换取这一枚？","[史詩] 循跡箭羽\n射出的箭矢與弩箭\n追蹤鎖定的目標\n銷燬已選的餘燼，換取這一枚？","[Epic] Seeking Fletching\nYour arrows and bolts\nhome in on the locked-on target\nBurn your selected ember to receive this one?"),
        (30000258,"[史诗] 羽落之身\n翻滚动作永远轻一档\n（中→轻、重→中、过重→重）\n销毁已选的余烬，换取这一枚？","[史詩] 羽落之身\n翻滾動作永遠輕一檔\n（中→輕、重→中、過重→重）\n銷燬已選的餘燼，換取這一枚？","[Epic] Featherfall\nYour rolls are always one weight class lighter\n(medium→light, heavy→medium, overloaded→heavy)\nBurn your selected ember to receive this one?"),
        (30000259,"[史诗] 无尽箭筒\n大箭不再消耗\n销毁已选的余烬，换取这一枚？","[史詩] 無盡箭筒\n大箭不再消耗\n銷燬已選的餘燼，換取這一枚？","[Epic] Endless Quiver\nGreat arrows are no longer consumed\nBurn your selected ember to receive this one?"),
        (30000351,"[传说] 铁簇的重量\n物理箭矢与弩箭\n造成的伤害翻倍\n花费 2000 卢恩领取？","[傳說] 鐵簇的重量\n物理箭矢與弩箭\n造成的傷害翻倍\n花費 2000 盧恩領取？","[Legendary] Weight of the Iron Head\nPhysical arrows and bolts\ndeal double damage\nSpend 2,000 runes to receive this ember?"),
        (30000352,"[史诗] 交错的箭羽\n属性箭矢命中时随机附加 25 点异常\n异常箭矢命中时追加 30% 随机属性伤害\n花费 2000 卢恩领取？","[史詩] 交錯的箭羽\n屬性箭矢命中時隨機附加 25 點異常\n異常箭矢命中時追加 30% 隨機屬性傷害\n花費 2000 盧恩領取？","[Epic] Crossed Fletching\nElemental arrows inflict 25 random ailment buildup on hit;\nailment arrows add 30% random elemental damage\nSpend 2,000 runes to receive this ember?"),
        (30000353,"[史诗] 轻弦\n跳跃与射箭消耗的精力\n降低 50%\n花费 2000 卢恩领取？","[史詩] 輕弦\n跳躍與射箭消耗的精力\n降低 50%\n花費 2000 盧恩領取？","[Epic] Light String\nStamina spent jumping and shooting\nis reduced by 50%\nSpend 2,000 runes to receive this ember?"),
        (30000354,"[史诗] 鹰隼跃射\n跳跃中射出的箭矢与弩箭\n造成的伤害提高 40%\n花费 2000 卢恩领取？","[史詩] 鷹隼躍射\n跳躍中射出的箭矢與弩箭\n造成的傷害提高 40%\n花費 2000 盧恩領取？","[Epic] Hawk's Leaping Shot\nArrows and bolts shot while jumping\ndeal 40% more damage\nSpend 2,000 runes to receive this ember?"),
        (30000355,"[传说] 命定之瞳\n死瞳标记更难引爆（所需点数 ×1.5）\n引爆时炸开命定之死斩击球\n范围伤害并附加命定之死\n最大生命降低 10%，持续 45 秒\n花费 2000 卢恩领取？","[傳說] 命定之瞳\n死瞳標記更難引爆（所需點數 ×1.5）\n引爆時炸開命定之死斬擊球\n範圍傷害並附加命定之死\n最大生命降低 10%，持續 45 秒\n花費 2000 盧恩領取？","[Legendary] Eye of Destined Death\nDeath Marks are harder to detonate (points needed ×1.5);\ndetonating bursts the Black Blade's Destined Death slash sphere (area damage),\ninflicting Destined Death: max HP −10% for 45 seconds\nSpend 2,000 runes to receive this ember?"),
        (30000356,"[传说] 静默之瞳\n死瞳标记存在期间敌人不受伤害\n伤害累积到引爆时 ×1.3 结算\n到期未引爆则 ×0.75 结算\n花费 2000 卢恩领取？","[傳說] 靜默之瞳\n死瞳標記存在期間敵人不受傷害\n傷害累積到引爆時 ×1.3 結算\n到期未引爆則 ×0.75 結算\n花費 2000 盧恩領取？","[Legendary] Silent Eye\nWhile Death Marked, enemies take no damage;\nthe damage is stored and dealt ×1.3 on detonation,\nor ×0.75 if the mark expires\nSpend 2,000 runes to receive this ember?"),
        (30000357,"[史诗] 循迹箭羽\n射出的箭矢与弩箭\n追踪锁定的目标\n花费 2000 卢恩领取？","[史詩] 循跡箭羽\n射出的箭矢與弩箭\n追蹤鎖定的目標\n花費 2000 盧恩領取？","[Epic] Seeking Fletching\nYour arrows and bolts\nhome in on the locked-on target\nSpend 2,000 runes to receive this ember?"),
        (30000358,"[史诗] 羽落之身\n翻滚动作永远轻一档\n（中→轻、重→中、过重→重）\n花费 2000 卢恩领取？","[史詩] 羽落之身\n翻滾動作永遠輕一檔\n（中→輕、重→中、過重→重）\n花費 2000 盧恩領取？","[Epic] Featherfall\nYour rolls are always one weight class lighter\n(medium→light, heavy→medium, overloaded→heavy)\nSpend 2,000 runes to receive this ember?"),
        (30000359,"[史诗] 无尽箭筒\n大箭不再消耗\n花费 2000 卢恩领取？","[史詩] 無盡箭筒\n大箭不再消耗\n花費 2000 盧恩領取？","[Epic] Endless Quiver\nGreat arrows are no longer consumed\nSpend 2,000 runes to receive this ember?"),
        (30000451,"[传说] 铁簇的重量\n物理箭矢与弩箭\n造成的伤害翻倍\n失去当前生命的 80%（至少保留 1 点），领取这枚余烬和 2000 卢恩？","[傳說] 鐵簇的重量\n物理箭矢與弩箭\n造成的傷害翻倍\n失去當前生命的 80%（至少保留 1 點），領取這枚餘燼和 2000 盧恩？","[Legendary] Weight of the Iron Head\nPhysical arrows and bolts\ndeal double damage\nLose 80% of current HP (retaining at least 1 HP) for this ember and 2,000 runes?"),
        (30000452,"[史诗] 交错的箭羽\n属性箭矢命中时随机附加 25 点异常\n异常箭矢命中时追加 30% 随机属性伤害\n失去当前生命的 80%（至少保留 1 点），领取这枚余烬和 2000 卢恩？","[史詩] 交錯的箭羽\n屬性箭矢命中時隨機附加 25 點異常\n異常箭矢命中時追加 30% 隨機屬性傷害\n失去當前生命的 80%（至少保留 1 點），領取這枚餘燼和 2000 盧恩？","[Epic] Crossed Fletching\nElemental arrows inflict 25 random ailment buildup on hit;\nailment arrows add 30% random elemental damage\nLose 80% of current HP (retaining at least 1 HP) for this ember and 2,000 runes?"),
        (30000453,"[史诗] 轻弦\n跳跃与射箭消耗的精力\n降低 50%\n失去当前生命的 80%（至少保留 1 点），领取这枚余烬和 2000 卢恩？","[史詩] 輕弦\n跳躍與射箭消耗的精力\n降低 50%\n失去當前生命的 80%（至少保留 1 點），領取這枚餘燼和 2000 盧恩？","[Epic] Light String\nStamina spent jumping and shooting\nis reduced by 50%\nLose 80% of current HP (retaining at least 1 HP) for this ember and 2,000 runes?"),
        (30000454,"[史诗] 鹰隼跃射\n跳跃中射出的箭矢与弩箭\n造成的伤害提高 40%\n失去当前生命的 80%（至少保留 1 点），领取这枚余烬和 2000 卢恩？","[史詩] 鷹隼躍射\n跳躍中射出的箭矢與弩箭\n造成的傷害提高 40%\n失去當前生命的 80%（至少保留 1 點），領取這枚餘燼和 2000 盧恩？","[Epic] Hawk's Leaping Shot\nArrows and bolts shot while jumping\ndeal 40% more damage\nLose 80% of current HP (retaining at least 1 HP) for this ember and 2,000 runes?"),
        (30000455,"[传说] 命定之瞳\n死瞳标记更难引爆（所需点数 ×1.5）\n引爆时炸开命定之死斩击球\n范围伤害并附加命定之死\n最大生命降低 10%，持续 45 秒\n失去当前生命的 80%（至少保留 1 点），领取这枚余烬和 2000 卢恩？","[傳說] 命定之瞳\n死瞳標記更難引爆（所需點數 ×1.5）\n引爆時炸開命定之死斬擊球\n範圍傷害並附加命定之死\n最大生命降低 10%，持續 45 秒\n失去當前生命的 80%（至少保留 1 點），領取這枚餘燼和 2000 盧恩？","[Legendary] Eye of Destined Death\nDeath Marks are harder to detonate (points needed ×1.5);\ndetonating bursts the Black Blade's Destined Death slash sphere (area damage),\ninflicting Destined Death: max HP −10% for 45 seconds\nLose 80% of current HP (retaining at least 1 HP) for this ember and 2,000 runes?"),
        (30000456,"[传说] 静默之瞳\n死瞳标记存在期间敌人不受伤害\n伤害累积到引爆时 ×1.3 结算\n到期未引爆则 ×0.75 结算\n失去当前生命的 80%（至少保留 1 点），领取这枚余烬和 2000 卢恩？","[傳說] 靜默之瞳\n死瞳標記存在期間敵人不受傷害\n傷害累積到引爆時 ×1.3 結算\n到期未引爆則 ×0.75 結算\n失去當前生命的 80%（至少保留 1 點），領取這枚餘燼和 2000 盧恩？","[Legendary] Silent Eye\nWhile Death Marked, enemies take no damage;\nthe damage is stored and dealt ×1.3 on detonation,\nor ×0.75 if the mark expires\nLose 80% of current HP (retaining at least 1 HP) for this ember and 2,000 runes?"),
        (30000457,"[史诗] 循迹箭羽\n射出的箭矢与弩箭\n追踪锁定的目标\n失去当前生命的 80%（至少保留 1 点），领取这枚余烬和 2000 卢恩？","[史詩] 循跡箭羽\n射出的箭矢與弩箭\n追蹤鎖定的目標\n失去當前生命的 80%（至少保留 1 點），領取這枚餘燼和 2000 盧恩？","[Epic] Seeking Fletching\nYour arrows and bolts\nhome in on the locked-on target\nLose 80% of current HP (retaining at least 1 HP) for this ember and 2,000 runes?"),
        (30000458,"[史诗] 羽落之身\n翻滚动作永远轻一档\n（中→轻、重→中、过重→重）\n失去当前生命的 80%（至少保留 1 点），领取这枚余烬和 2000 卢恩？","[史詩] 羽落之身\n翻滾動作永遠輕一檔\n（中→輕、重→中、過重→重）\n失去當前生命的 80%（至少保留 1 點），領取這枚餘燼和 2000 盧恩？","[Epic] Featherfall\nYour rolls are always one weight class lighter\n(medium→light, heavy→medium, overloaded→heavy)\nLose 80% of current HP (retaining at least 1 HP) for this ember and 2,000 runes?"),
        (30000459,"[史诗] 无尽箭筒\n大箭不再消耗\n失去当前生命的 80%（至少保留 1 点），领取这枚余烬和 2000 卢恩？","[史詩] 無盡箭筒\n大箭不再消耗\n失去當前生命的 80%（至少保留 1 點），領取這枚餘燼和 2000 盧恩？","[Epic] Endless Quiver\nGreat arrows are no longer consumed\nLose 80% of current HP (retaining at least 1 HP) for this ember and 2,000 runes?"),
    ];
    const float StageLifeScale=3f,StageHomingStop=1.5f;
    static readonly int[] Skills={820,825,830,835};
    static readonly string[] Correction={"atkPhysCorrection","atkMagCorrection","atkFireCorrection","atkThunCorrection","atkDarkCorrection","atkStamCorrection","atkSuperArmorCorrection","statusAilmentAtkPowerCorrectRate","wepRegainHpScale"};
    const string Tag="Tower deadeye";

    static object Get(PARAM.Row r,string key)=>r[key].Value;
    static void Set(PARAM.Row r,string key,object value)=>r[key].Value=Convert.ChangeType(value,r[key].Value.GetType());
    static double D(PARAM.Row r,string key)=>Convert.ToDouble(Get(r,key));
    static int I(PARAM.Row r,string key)=>Convert.ToInt32(Get(r,key));
    /// AtkParam 的硬直等级 → SpEffect repAtkDmgLv 的取值（从弱到强排序，0 = 不替换）
    static int ImpactOfAtk(int level)=>level switch {0=>1,8=>2,1=>3,2=>4,3=>5,7=>6,4=>7,6=>8,9=>9,5=>10,10=>11,11=>12,_=>0};
    static (int id,string fmg,string zh,string tw,string en)[] Text=>[
        (Dagger,"WeaponName","死瞳匕首","死瞳匕首","Deadeye Dagger"),
        (Dagger,"WeaponInfo","死瞳专用的匕首","死瞳專用的匕首","A dagger made for the Deadeye"),
        (Dagger,"WeaponCaption","死瞳的专属武器。\n由单刃小刀改造而成，保留了出血效果。\n\n不能安装战灰，也不能改变质变，也不能强化。","死瞳的專屬武器。\n由單刃小刀改造而成，保留了出血效果。\n\n不能安裝戰灰，也不能改變質變，也不能強化。","The Deadeye's own weapon.\nReworked from a great knife; it still causes blood loss.\n\nAshes of War cannot be applied, its affinity cannot be changed, and it cannot be reinforced."),
        (MarkArts,"ArtsName","死瞳标记","死瞳標記","Death Mark"),
        (MarkArts,"ArtsCaption",
            "死瞳匕首的专属战技\n\n向前疾冲，冲刺途中无敌并可穿过敌人。\n对碰到的敌人造成伤害，并挂上死瞳标记\n\n被标记的敌人受到的伤害提高。攻击被标记的敌人会积累引爆进度，冲击力越大积累越多；进度满时标记引爆，並获得一枚瞳；弩炮打中被标记的敌人一发即引爆\n\n冷却时间随持有的瞳增加：0～4 枚瞳依次为 0.5、1、3、3.5、4 秒","死瞳匕首的專屬戰技\n\n向前疾沖，沖刺途中無敵並可穿過敵人。\n對碰到的敵人造成傷害，並掛上死瞳標記\n\n被標記的敵人受到的傷害提高。攻擊被標記的敵人會積累引爆進度，沖擊力越大積累越多；進度滿時標記引爆，並獲得一枚瞳；弩炮打中被標記的敵人一發即引爆\n\n冷卻時間隨持有的瞳增加：0～4 枚瞳依次為 0.5、1、3、3.5、4 秒",
            "Skill unique to the Deadeye Dagger\n\nDash forward, invulnerable and passing through enemies.\nDamages the enemies it touches and leaves a Death Mark\n\nMarked enemies take more damage. Hitting them builds the mark toward detonation, faster with heavier impact. A detonated mark grants one Eye; a ballista bolt detonates it in one hit\n\nCooldown grows with Eyes held: 0.5 / 1 / 3 / 3.5 / 4 seconds for 0–4 Eyes"),
        (Rune,"GoodsName","死瞳的卢恩","死瞳的盧恩","Deadeye's Rune"),
        (Rune,"GoodsInfo","记下当前位置，再次使用时回到那里","記下當前位置，再次使用時回到那里","Marks where you stand; use again to return there"),
        (Rune,"GoodsCaption",
            "死瞳在旅途中留下的卢恩。\n\n本关第一次使用时消耗 4 枚瞳，记下当前的位置；\n在同一关内再次使用，回到记下的位置。\n回归之后本关不能再使用，直到下一关。\n记下位置后没有回归就离开本关，记录作废。\n\n使用后不会消失。","死瞳在旅途中留下的盧恩。\n\n本關第一次使用時消耗 4 枚瞳，記下當前的位置；\n在同一關內再次使用，回到記下的位置。\n回歸之后本關不能再使用，直到下一關。\n記下位置后沒有回歸就離開本關，紀錄作廢。\n\n使用后不會消失。",
            "A rune left behind by the Deadeye on the road.\n\nThe first use in a stage spends 4 eyes and marks where you stand;\nuse it again in the same stage to return there.\nAfter returning it cannot be used again until the next stage.\nA mark left unused is lost when you leave the stage.\n\nNot consumed on use."),
        ..EmberTexts.SelectMany(e=>new[]{EmberGoods+e.index,(EmberGoods+e.index)&0x7fffff}.SelectMany(id=>new (int,string,string,string,string)[]{(id,"GoodsName","余烬："+e.zh,"餘燼："+e.tw,"Ember: "+e.en),(id,"GoodsInfo",e.zhInfo,e.twInfo,e.enInfo),(id,"GoodsCaption",e.zhInfo,e.twInfo,e.enInfo)})),
    ];

    static PARAM Read(BND4 reg,string table,string def,out BinderFile file,out byte[] before) {
        file=reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))==table);
        before=file.Bytes.ToArray();
        var p=PARAM.Read(before);
        p.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(Environment.GetEnvironmentVariable("TOWER_PARAMDEFS")??"work/SoulsRandomizers/diste/Defs",def+".xml")));
        return p;
    }
    static void Put(PARAM p,string table,PARAM.Row row,HashSet<int> added) {
        var old=p.Rows.SingleOrDefault(r=>r.ID==row.ID);
        if(old!=null&&!old.Name.StartsWith(Tag))throw new Exception($"ID collision: {table}/{row.ID} ({old.Name})");
        // 这次生成里已经写过的行只能被同名的覆盖（几种射击共用一个弹体时会写两次同样的副本）；名字不同说明两种副本撞了编号
        if(old!=null&&added.Contains(row.ID)&&old.Name!=row.Name)throw new Exception($"DeadEye ID clash: {table}/{row.ID} ({old.Name} vs {row.Name})");
        p.Rows.RemoveAll(r=>r.ID==row.ID);p.Rows.Add(row);added.Add(row.ID);
    }
    static void Unchanged(byte[] before,PARAM after,PARAMDEF def,HashSet<int> added,string table) {
        var original=PARAM.Read(before);original.ApplyParamdef(def);
        var now=after.Rows.Where(r=>!added.Contains(r.ID)).ToDictionary(r=>r.ID);
        var old=original.Rows.Where(r=>!added.Contains(r.ID)).ToArray();
        if(now.Count!=old.Length)throw new Exception($"{table}: unrelated row count changed");
        foreach(var r in old)for(int i=0;i<r.Cells.Count;i++)
            if(!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(r.Cells[i].Value,now[r.ID].Cells[i].Value))
                throw new Exception($"{table}: unrelated row changed {r.ID}/{r.Cells[i].Def.InternalName}");
    }

    public static void Patch(string input,string output,string game) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging required");
        var reg=RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        var defs=Environment.GetEnvironmentVariable("TOWER_PARAMDEFS")??"work/SoulsRandomizers/diste/Defs";
        var tables=new (string table,string def)[]{("EquipParamWeapon","EquipParamWeapon"),("SpEffectParam","SpEffect"),("SpEffectVfxParam","SpEffectVfx"),("BehaviorParam_PC","BehaviorParam"),("Bullet","BulletParam"),("AtkParam_Pc","AtkParam"),("SwordArtsParam","SwordArtsParam"),("AttackElementCorrectParam","AttackElementCorrectParam"),("EquipParamGoods","EquipParamGoods")};
        var P=new Dictionary<string,PARAM>();var F=new Dictionary<string,BinderFile>();var B=new Dictionary<string,byte[]>();var A=new Dictionary<string,HashSet<int>>();
        foreach(var (t,d) in tables){P[t]=Read(reg,t,d,out var f,out var b);F[t]=f;B[t]=b;A[t]=[];}
        PARAM.Row Row(string t,int id)=>P[t].Rows.SingleOrDefault(r=>r.ID==id)??throw new Exception($"{t}/{id} missing");
        bool Has(string t,int id)=>P[t].Rows.Any(r=>r.ID==id);
        // 原版有几行射击指向不存在的弹体（例如 20003501），这些射击本来就射不出东西，不做变体
        bool Fires(PARAM.Row shot)=>I(shot,"refType")==1&&Has("Bullet",I(shot,"refId"));
        // 调试：DEADEYE_DUMP=表:编号,编号;表:编号… 打出这些行与默认行（第一行）不同的字段，查原版行时用
        // 调试：DEADEYE_INSPECT=1 打出远程武器（默认战技、能否装战灰）、弹药（图标）、指定名字的防具、弓用战灰的可装类型
        if(Environment.GetEnvironmentVariable("DEADEYE_INSPECT")=="1") {
            Oodle.Oodle6Ptr=System.Runtime.InteropServices.NativeLibrary.Load(Path.Combine(game,"oo2core_6_win64.dll"));
            var msgs=new[]{Path.Combine(game,"msg/zhocn/item.msgbnd.dcx"),Path.Combine(input,"msg/zhocn/item.msgbnd.dcx"),Path.Combine(input,"msg/zhocn/item_dlc02.msgbnd.dcx")}.Where(File.Exists).Select(BND4.Read).ToArray();
            Dictionary<int,string> Names(string table){var d=new Dictionary<int,string>();foreach(var f in msgs.SelectMany(m=>m.Files).Where(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/')).Split("_dlc")[0]==table))foreach(var e in FMG.Read(f.Bytes).Entries)if(!string.IsNullOrEmpty(e.Text))d[e.ID]=e.Text;return d;}
            var wn=Names("WeaponName");var an=Names("ArtsName");var pn=Names("ProtectorName");var gn=Names("GemName");
            string N(Dictionary<int,string> d,int id)=>d.TryGetValue(id,out var t)?t:"?";
            foreach(var r in P["EquipParamWeapon"].Rows.Where(r=>r.ID>=40000000&&r.ID<54000000&&r.ID%10000==0))
                Console.WriteLine($"WEP {r.ID}|{N(wn,r.ID)}|wepType={r["wepType"].Value}|icon={r["iconId"].Value}|arts={r["swordArtsParamId"].Value}:{N(an,I(r,"swordArtsParamId"))}|gemMount={r["gemMountType"].Value}|disableGemAttr={r["disableGemAttr"].Value}");
            var prot=Read(reg,"EquipParamProtector","EquipParamProtector",out _,out _);
            foreach(var want in new[]{"亡骨面具","黑夜骑兵铠甲","旅行手套","随从长裤"})
                foreach(var (id,name) in pn.Where(x=>x.Value.Contains(want)))Console.WriteLine($"ARMOR {id}|{name}|row={prot.Rows.Any(r=>r.ID==id)}");
            var gem=Read(reg,"EquipParamGem","EquipParamGem",out _,out _);
            foreach(var r in gem.Rows.Where(r=>r.Cells.Any(c=>c.Def.InternalName.StartsWith("canMountWep_")&&c.Def.InternalName.Contains("ow")&&Convert.ToInt32(c.Value)==1)))
                Console.WriteLine($"GEM {r.ID}|{N(gn,r.ID)}|arts={r["swordArtsParamId"].Value}:{N(an,I(r,"swordArtsParamId"))}|"+string.Join(",",r.Cells.Where(c=>c.Def.InternalName.StartsWith("canMountWep_")&&Convert.ToInt32(c.Value)==1).Select(c=>c.Def.InternalName[12..])));
            return;
        }
        // 调试：DEADEYE_TALK=talkesdbnd 路径|命令号 列出用到这个命令（第 1 组）的状态、它的条件与下一状态的条件（十六进制）
        if(Environment.GetEnvironmentVariable("DEADEYE_TALK") is string talkWant) {
            Oodle.Oodle6Ptr=System.Runtime.InteropServices.NativeLibrary.Load(Path.Combine(game,"oo2core_6_win64.dll"));
            var (talkPath,cmd)=(talkWant.Split('|')[0],int.Parse(talkWant.Split('|')[1]));
            foreach(var file in BND4.Read(talkPath).Files.Where(f=>f.Name.Contains("t000001000"))) {
                var esd=ESD.Read(file.Bytes);
                foreach(var group in esd.StateGroups)foreach(var state in group.Value)foreach(var c in state.Value.EntryCommands.Where(c=>c.CommandBank==1&&c.CommandID==cmd)) {
                    Console.WriteLine($"TALK {file.Name} {group.Key}:{state.Key} c1_{c.CommandID}({string.Join(",",c.Arguments.Select(Convert.ToHexString))}) entry={string.Join(" ",state.Value.EntryCommands.Select(e=>$"c{e.CommandBank}_{e.CommandID}"))}");
                    foreach(var cond in state.Value.Conditions) {
                        Console.WriteLine($"  COND {Convert.ToHexString(cond.Evaluator)} -> {cond.TargetState}");
                        if(cond.TargetState is long target&&group.Value.TryGetValue(target,out var next))foreach(var follow in next.Conditions)Console.WriteLine($"    NEXT {Convert.ToHexString(follow.Evaluator)} -> {follow.TargetState}");
                    }
                }
            }
            return;
        }
        // 调试：DEADEYE_GOODS=关键词,关键词 按道具名找道具行，打出与默认行不同的字段
        if(Environment.GetEnvironmentVariable("DEADEYE_GOODS") is string goodsWant) {
            Oodle.Oodle6Ptr=System.Runtime.InteropServices.NativeLibrary.Load(Path.Combine(game,"oo2core_6_win64.dll"));
            var msgs=new[]{Path.Combine(game,"msg/zhocn/item.msgbnd.dcx"),Path.Combine(game,"msg/zhocn/item_dlc01.msgbnd.dcx"),Path.Combine(game,"msg/zhocn/item_dlc02.msgbnd.dcx"),Path.Combine(input,"msg/zhocn/item_dlc02.msgbnd.dcx")}.Where(File.Exists).Select(BND4.Read).ToArray();
            var names=new Dictionary<int,string>();
            foreach(var f in msgs.SelectMany(m=>m.Files).Where(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/')).Split("_dlc")[0]=="GoodsName"))foreach(var e in FMG.Read(f.Bytes).Entries)if(!string.IsNullOrEmpty(e.Text))names[e.ID]=e.Text;
            var zero=P["EquipParamGoods"].Rows[0];
            foreach(var want in goodsWant.Split(',',StringSplitOptions.RemoveEmptyEntries))
                foreach(var (id,name) in names.Where(x=>x.Value.Contains(want))) {
                    var r=P["EquipParamGoods"].Rows.SingleOrDefault(x=>x.ID==id);
                    if(r!=null)Console.WriteLine($"  USE {id}: "+string.Join(" ",new[]{"disableUseAtColiseum","disableUseAtOutOfColiseum","quickMatchUseRestriction","useEnableSpEffectType","useLimitSpEffectType","useLimitCategory","enable_live","enable_multi","disable_offline","isUseNoAttackRegion","isUseMultiPlayPreparation","goodsUseAnim","goodsType"}.Select(k=>k+"="+(r.Cells.FirstOrDefault(c=>c.Def.InternalName==k)?.Value??(object)'?'))));
                    Console.WriteLine($"GOODS {id}|{name}|"+(r==null?"no row":string.Join(" ",r.Cells.Where(c=>!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(c.Value,zero[c.Def.InternalName].Value)).Select(c=>$"{c.Def.InternalName}={c.Value}"))));
                }
            return;
        }
        if(Environment.GetEnvironmentVariable("DEADEYE_DUMP") is string dump) {
            foreach(var part in dump.Split(';',StringSplitOptions.RemoveEmptyEntries)) {
                var (t,ids)=(part.Split(':')[0],part.Split(':')[1].Split(',').Select(int.Parse));
                foreach(var id in ids) {
                    var r=P[t].Rows.SingleOrDefault(x=>x.ID==id);if(r==null){Console.WriteLine($"DUMP {t}/{id} missing");continue;}
                    var zero=P[t].Rows[0];
                    Console.WriteLine($"DUMP {t}/{id} "+string.Join(" ",r.Cells.Where(c=>!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(c.Value,zero[c.Def.InternalName].Value)).Select(c=>$"{c.Def.InternalName}={c.Value}")));
                }
            }
            return;
        }

        // ── 死瞳匕首 ──
        var dagger=new PARAM.Row(Row("EquipParamWeapon",DaggerTemplate)){ID=Dagger,Name=Tag+" dagger"};
        Set(dagger,"gemMountType",0);Set(dagger,"disableGemAttr",1);Set(dagger,"originEquipWep",Dagger);
        // 跟陨石杖一样不能强化：强化类型 3000（只有 +0 一行）、没有强化材料、各强化等级都不指回别的行
        Set(dagger,"reinforceTypeId",3000);Set(dagger,"materialSetId",0);
        for(int lv=1;lv<=25;lv++)Set(dagger,"originEquipWep"+lv,-1);
        // 力量 D、敏捷 A，都取这一档的最高值（D 是 25～59，A 是 140～174）
        Set(dagger,"correctStrength",DaggerStr);Set(dagger,"correctAgility",DaggerDex);
        // 不能出售（商店的出售列表里不出现）
        Set(dagger,"sellValue",-1);
        // ── 远程武器的灵巧补正：词条变体用的属性补正行里，灵巧不影响伤害的，复制一行（编号 +DexAeOffset）让灵巧影响全部五种伤害；
        //    死瞳的旅程里 runtime 把这些远程武器换到复制行，并给没有灵巧补正的补上（见 native/src/deadeye.rs）──
        var rangedTypes=new[]{50,51,53,55,56};
        var aeIds=P["EquipParamWeapon"].Rows.Where(r=>rangedTypes.Contains(Convert.ToInt32(r["wepType"].Value))).Select(r=>Convert.ToInt32(r["attackElementCorrectId"].Value)).Distinct().OrderBy(x=>x).ToArray();
        int dexAe=0;
        foreach(var id in aeIds) {
            var src=P["AttackElementCorrectParam"].Rows.SingleOrDefault(r=>r.ID==id);
            if(src==null||id>=DexAeOffset&&src.Name.StartsWith(Tag))continue;
            if(Convert.ToInt32(src["isDexterityCorrect_byPhysics"].Value)!=0)continue;
            var copy=new PARAM.Row(src){ID=id+DexAeOffset,Name=Tag+" ranged dex "+id};
            foreach(var e in new[]{"Physics","Magic","Fire","Thunder","Dark"})Set(copy,"isDexterityCorrect_by"+e,1);
            Put(P["AttackElementCorrectParam"],"AttackElementCorrectParam",copy,A["AttackElementCorrectParam"]);dexAe++;
        }
        // 专属战技「死瞳标记」：碎步复制一行，只改消耗
        var arts=new PARAM.Row(Row("SwordArtsParam",QuickstepArts)){ID=MarkArts,Name=Tag+" death mark"};
        Set(arts,"useMagicPoint_L2",MarkFp);
        // 和盾的战技一样：匕首在左手、两手都没双持时，L2 放的是匕首的战技（不借右手武器的）；匕首在右手时左手武器让位由 DLL 处理（见 deadeye.rs）
        Set(arts,"isRefRightArts",0);Set(arts,"isGrayoutLeftHand",0);
        // 名称与说明按 textId 取（复制来的是碎步的，不改就还显示「碎步」）
        Set(arts,"textId",MarkArts);
        Put(P["SwordArtsParam"],"SwordArtsParam",arts,A["SwordArtsParam"]);
        Set(dagger,"swordArtsParamId",MarkArts);
        Put(P["EquipParamWeapon"],"EquipParamWeapon",dagger,A["EquipParamWeapon"]);

        // ── 死瞳标记：接触伤害与引爆 ──
        var light=Row("AtkParam_Pc",109300);
        foreach(var (_,_,aid) in Contacts) {
            var contactAtk=new PARAM.Row(light){ID=aid,Name=Tag+" death mark contact"};
            foreach(var k in new[]{"atkPhysCorrection","atkMagCorrection","atkFireCorrection","atkThunCorrection","atkDarkCorrection"})Set(contactAtk,k,ContactCorrection);
            Set(contactAtk,"dmgLevel",ContactLevel);
            Put(P["AtkParam_Pc"],"AtkParam_Pc",contactAtk,A["AtkParam_Pc"]);
        }
        var blastAtk=new PARAM.Row(light){ID=DetonateAtk,Name=Tag+" death mark detonation"};
        foreach(var k in new[]{"atkPhysCorrection","atkMagCorrection","atkFireCorrection","atkThunCorrection","atkDarkCorrection"})Set(blastAtk,k,1);
        Set(blastAtk,"dmgLevel",3);Set(blastAtk,"atkSuperArmor",200f);Set(blastAtk,"atkSuperArmorCorrection",500f);
        foreach(var key in new[]{"spEffectId0","spEffectId1","spEffectId2","spEffectId3","spEffectId4"})Set(blastAtk,key,-1);
        var arrow=Row("Bullet",20000000);
        foreach(var (bid,aid,radius,label) in Contacts.Select(c=>(c.bullet,c.atk,0.6f,"contact")).Append((DetonateBullet,DetonateAtk,0.8f,"detonation"))) {
            var u=new PARAM.Row(arrow){ID=bid,Name=$"{Tag} death mark {label}"};
            foreach(var (k,v) in new (string,object)[]{("sfxId_Bullet",-1),("sfxId_Hit",-1),("sfxId_Flick",-1),("life",0.15f),("dist",1f),("initVellocity",0f),
                ("accelInRange",0f),("accelOutRange",0f),("gravityInRange",0f),("gravityOutRange",0f),("hitRadius",radius),("hitRadiusMax",radius),
                ("isPenetrateChr",1),("isPenetrateMap",1),("homingAngle",0),("isEnableAutoHoming",0),("atkId_Bullet",aid)})Set(u,k,v);
            Put(P["Bullet"],"Bullet",u,A["Bullet"]);
        }
        foreach(var (beh,bid) in Contacts.Select(c=>(c.behavior,c.bullet)).Append((DetonateBehavior,DetonateBullet))) {
            var b=new PARAM.Row(Row("BehaviorParam_PC",100109300)){ID=beh,Name=$"{Tag} death mark {beh}"};
            Set(b,"refType",1);Set(b,"refId",bid);Set(b,"stamina",0);
            Put(P["BehaviorParam_PC"],"BehaviorParam_PC",b,A["BehaviorParam_PC"]);
        }
        Put(P["AtkParam_Pc"],"AtkParam_Pc",blastAtk,A["AtkParam_Pc"]);
        var mark=EmberAssets.Enemy(P["SpEffectParam"],Mark,Tag+" death mark",MarkSeconds);
        Set(mark,"effectTargetSelfTarget",1);
        foreach(var cut in new[]{"slash","blow","thrust","neutral","magic","fire","thunder","dark"})Set(mark,cut+"DamageCutRate",MarkDamageTaken);
        Put(P["SpEffectParam"],"SpEffectParam",mark,A["SpEffectParam"]);
        for(int i=0;i<Fills.Length;i++) {
            var (template,field)=Fills[i];
            var fill=new PARAM.Row(Row("SpEffectParam",template)){ID=FillFirst+i,Name=$"{Tag} death mark fill {field}"};
            Set(fill,field,Buildup);Set(fill,"effectTargetSelfTarget",1);
            Put(P["SpEffectParam"],"SpEffectParam",fill,A["SpEffectParam"]);
        }

        // ── 拉弓阶段的特效与加成 ──
        var greatAtk=Row("AtkParam_Pc",I(Row("Bullet",I(Row("BehaviorParam_PC",GreatArrowShot),"refId")),"atkId_Bullet"));
        int impact=ImpactOfAtk(I(greatAtk,"dmgLevel"));
        foreach(var (id,name,endurance,attack,midst,midstDmy,init,initDmy,initSe) in new (int,string,float,float,int,int,int,int,int)[]{
            (Stage1,"draw stage 1",-1f,Stage1Attack,690020,92,-1,-1,-1),
            (Stage2,"draw stage 2",-1f,Stage1Attack*Stage2Attack,690020,92,440150,220,440151),
            (Release,"stage 2 release",1.5f,0f,-1,-1,440750,10130,440751),
            (StageClear,"draw stage clear",0.1f,0f,-1,-1,-1,-1,-1),
        }) {
            var e=new PARAM.Row(Row("SpEffectParam",9600011)){ID=id,Name=$"{Tag} {name}"};
            foreach(var (k,value) in new (string,object)[]{("iconId",-1),("effectEndurance",endurance),("spCategory",StageCategory),("categoryPriority",0),("saveCategory",-1),("dontDeleteOnDead",0),("artsConsumptionRate",1f),("effectTargetSelf",1),("effectTargetPlayer",1),("vfxId",id)})Set(e,k,value);
            if(attack>0) {
                foreach(var el in new[]{"physics","magic","fire","thunder","dark"})Set(e,el+"AttackPowerRate",attack);
                Set(e,"saAttackPowerRate",Poise);Set(e,"repAtkDmgLv",impact);
            }
            Put(P["SpEffectParam"],"SpEffectParam",e,A["SpEffectParam"]);
            var fx=new PARAM.Row(Row("SpEffectVfxParam",1605000)){ID=id,Name=$"{Tag} {name}"};
            foreach(var (k,val) in new (string,object)[]{("midstSfxId",midst),("midstDmyId",midstDmy),("midstSeId",-1),("initSfxId",init),("initDmyId",initDmy),("initSeId",initSe),("finishSfxId",-1),("finishSeId",-1),("isInitFullbody",0),("isMidstFullbody",0),("playCategory",0),("playPriority",0)})Set(fx,k,val);
            Put(P["SpEffectVfxParam"],"SpEffectVfxParam",fx,A["SpEffectVfxParam"]);
        }

        // ── 第二阶段的箭：箭与大箭的每个普通射击复制一份（+Stage2Copy），打开穿透、追踪（近身 1.5 米停止追踪），寿命与射程 ×3 ──
        var shots=P["BehaviorParam_PC"].Rows.Where(r=>NormalShot(r)&&r.ID<ArrowsTo&&Fires(r)).ToArray();
        foreach(var shot in shots) {
            var bullet=Row("Bullet",I(shot,"refId"));
            var u=new PARAM.Row(bullet){ID=bullet.ID+StageBulletOffset,Name=$"{Tag} stage 2 arrow {bullet.ID}"};
            Set(u,"isPenetrateChr",1);Set(u,"homingAngle",Homing);Set(u,"homingBeginDist",0f);Set(u,"isEnableAutoHoming",1);
            Set(u,"life",D(bullet,"life")*StageLifeScale);Set(u,"dist",D(bullet,"dist")*StageLifeScale);
            // 离锁定目标 1.5 米就停止追踪：穿过目标后直线飞走（还能打中后面的敌人），不再绕着已经打过的目标转
            Set(u,"hormingStopRange",StageHomingStop);
            Put(P["Bullet"],"Bullet",u,A["Bullet"]);
            var b=new PARAM.Row(shot){ID=shot.ID+Stage2Copy,Name=$"{Tag} stage 2 shot {shot.ID}"};
            Set(b,"refId",u.ID);
            Put(P["BehaviorParam_PC"],"BehaviorParam_PC",b,A["BehaviorParam_PC"]);
            if(shot.ID>=GreatArrowsFrom)continue;// 大箭只有大弓能射
            var lu=new PARAM.Row(u){ID=bullet.ID+LightBulletOffset,Name=$"{Tag} light bow stage 2 arrow {bullet.ID}"};
            Set(lu,"hormingStopRange",0f);Set(lu,"dmgHitRecordLifeTime",LightRehit);
            Put(P["Bullet"],"Bullet",lu,A["Bullet"]);
            var lb=new PARAM.Row(shot){ID=shot.ID+EyeCopy,Name=$"{Tag} light bow stage 2 shot {shot.ID}"};
            Set(lb,"refId",lu.ID);
            Put(P["BehaviorParam_PC"],"BehaviorParam_PC",lb,A["BehaviorParam_PC"]);
        }

        // ── 弩炮：死瞳有瞳时每一发自动消耗 1 枚瞳，换成和小弓第二阶段一样的箭（穿透、一直追踪、绕着目标每隔 1 秒再打中一次）──
        // 大弩箭的每个普通射击（实测弩炮用的是 320）→ +EyeCopy；DLL 在弹体钩子里换行为编号（见 native/src/deadeye.rs）
        var ballistaShots=P["BehaviorParam_PC"].Rows.Where(r=>NormalShot(r)&&r.ID>=BallistaFrom&&Fires(r)).ToArray();
        foreach(var shot in ballistaShots) {
            var bullet=Row("Bullet",I(shot,"refId"));
            var lu=new PARAM.Row(bullet){ID=bullet.ID+BallistaBulletOffset,Name=$"{Tag} ballista eye bolt {bullet.ID}"};
            Set(lu,"isPenetrateChr",1);Set(lu,"homingAngle",Homing);Set(lu,"homingBeginDist",0f);Set(lu,"isEnableAutoHoming",1);
            Set(lu,"life",D(bullet,"life")*StageLifeScale);Set(lu,"dist",D(bullet,"dist")*StageLifeScale);
            Set(lu,"hormingStopRange",0f);Set(lu,"dmgHitRecordLifeTime",LightRehit);
            Put(P["Bullet"],"Bullet",lu,A["Bullet"]);
            var lb=new PARAM.Row(shot){ID=shot.ID+EyeCopy,Name=$"{Tag} ballista eye shot {shot.ID}"};
            Set(lb,"refId",lu.ID);
            Put(P["BehaviorParam_PC"],"BehaviorParam_PC",lb,A["BehaviorParam_PC"]);
        }

        // ── 死瞳专属余烬（运行时在 native/src/deadeye_embers.rs、deadeye_mark.rs）──
        // 鹰隼跃射：每个普通射击（箭、大箭、弩箭、大弩箭）复制一行到 +JumpCopy，内容不变；跳射时 DLL 换成这一行，伤害里按行为编号认出来翻倍
        var jumpShots=P["BehaviorParam_PC"].Rows.Where(NormalShot).ToArray();
        foreach(var shot in jumpShots) {
            var j=new PARAM.Row(shot){ID=shot.ID+JumpCopy,Name=$"{Tag} jump shot {shot.ID}"};
            Put(P["BehaviorParam_PC"],"BehaviorParam_PC",j,A["BehaviorParam_PC"]);
        }
        // 轻弦：精力消耗 ×0.5（DLL 只在空中、起跳、射箭时挂）；羽落之身：最大负重 ×3（翻滚总是轻负重的）
        var lightString=EmberAssets.Player(P["SpEffectParam"],LightString,Tag+" light string",1f,-1f);Set(lightString,"consumeStaminaRate",LightStringRate);
        Put(P["SpEffectParam"],"SpEffectParam",lightString,A["SpEffectParam"]);
        var feather=EmberAssets.Player(P["SpEffectParam"],Featherfall,Tag+" featherfall",1f,-1f);Set(feather,"equipWeightChangeRate",FeatherfallLoad);
        Put(P["SpEffectParam"],"SpEffectParam",feather,A["SpEffectParam"]);
        // 余烬拾取的原生显示物品（ember_notice）：复制百毒淬羽的那一行，图标借用已有的
        foreach(var (index,icon,_,_,_,_,_,_) in EmberTexts) {
            var g=new PARAM.Row(Row("EquipParamGoods",EmberGoods+45)){ID=EmberGoods+index,Name=$"{Tag} ember display {index}"};
            Set(g,"iconId",OwnIcons?DeadEyeIconBase+index:EmberIcon+icon);
            Put(P["EquipParamGoods"],"EquipParamGoods",g,A["EquipParamGoods"]);
            // 商店卖余烬用的低位编号（编号 & 0x7fffff，见 native_shop ember_receipt / ShopEmberReceipts）：缺了商店会进不去
            var receipt=new PARAM.Row(g){ID=(EmberGoods+index)&0x7fffff,Name=$"{Tag} ember shop receipt {index}"};
            Put(P["EquipParamGoods"],"EquipParamGoods",receipt,A["EquipParamGoods"]);
        }

        // 死瞳的卢恩
        {
            var runeUse=EmberAssets.Player(P["SpEffectParam"],RuneMark,Tag+" rune use",1f,0.5f);
            foreach(var key in new[]{"effectTargetSelf","effectTargetSelfTarget","effectTargetPlayer","effectTargetLive"})Set(runeUse,key,1);
            Put(P["SpEffectParam"],"SpEffectParam",runeUse,A["SpEffectParam"]);
            var rune=new PARAM.Row(Row("EquipParamGoods",RuneTemplate)){ID=Rune,Name=Tag+" rune"};
            Set(rune,"iconId",I(Row("EquipParamGoods",RuneIconSource),"iconId"));
            Set(rune,"refCategory",2);Set(rune,"refId_default",RuneMark);
            foreach(var (key,value) in new (string,int)[]{("isConsume",0),("maxNum",1),("maxRepositoryNum",1),("isDeposit",0),("isDrop",0),("sellValue",-1),("rarity",3)})Set(rune,key,value);
            Put(P["EquipParamGoods"],"EquipParamGoods",rune,A["EquipParamGoods"]);
        }

        // ── 大弓的连续射击、宿灵射击 ──
        PARAM.Row arrowShot=Row("BehaviorParam_PC",105000300),arrowBullet=Row("Bullet",20000000),arrowAtk=Row("AtkParam_Pc",5000300);
        IEnumerable<string> Diff(PARAM.Row a,PARAM.Row b)=>a.Cells.Select(c=>c.Def.InternalName).Where(k=>!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(a[k].Value,b[k].Value));
        int greatbow=0;
        // 大箭的射击变体 5100～5107（v = 0～7，按 behaviorVariationId；埃贡的鱼叉 51500000 是 5107）
        foreach(var (v,slot) in Enumerable.Range(0,8).Select(v=>(v,v))) {
            var shot=P["BehaviorParam_PC"].Rows.SingleOrDefault(r=>r.ID==105100000+v*1000+300);if(shot==null)continue;
            var bullet=Row("Bullet",I(shot,"refId"));var atk=Row("AtkParam_Pc",I(bullet,"atkId_Bullet"));
            foreach(var j in Skills) {
                int bid=105100000+v*1000+j,uid=20005000+slot*100+(j-800),aid=5100000+v*1000+j;
                string name=$"{Tag} greatbow {(j<830?"barrage":"enchanted shot")} {j} (great arrow {v})";
                var skillShot=Row("BehaviorParam_PC",105000000+j);var skillBullet=Row("Bullet",20000000+j-800);var skillAtk=Row("AtkParam_Pc",5000000+j);
                var a=new PARAM.Row(atk){ID=aid,Name=name};
                foreach(var k in Diff(arrowAtk,skillAtk)) {
                    if(k=="dmgLevel")continue;
                    if(Correction.Contains(k)) {
                        double old=D(arrowAtk,k),mine=D(atk,k),skill=D(skillAtk,k);
                        double value=old!=0?mine*skill/old:skill;
                        bool real=Get(a,k) is float||Get(a,k) is double;
                        Set(a,k,real?value:Math.Round(value));
                    } else Set(a,k,Get(skillAtk,k));
                }
                var u=new PARAM.Row(bullet){ID=uid,Name=name};
                foreach(var k in Diff(arrowBullet,skillBullet))if(k!="atkId_Bullet")Set(u,k,Get(skillBullet,k));
                Set(u,"atkId_Bullet",aid);
                var b=new PARAM.Row(shot){ID=bid,Name=name};
                foreach(var k in Diff(arrowShot,skillShot))if(k!="refId")Set(b,k,Get(skillShot,k));
                Set(b,"refId",uid);Set(b,"stamina",Get(skillShot,"stamina"));
                Put(P["AtkParam_Pc"],"AtkParam_Pc",a,A["AtkParam_Pc"]);Put(P["Bullet"],"Bullet",u,A["Bullet"]);Put(P["BehaviorParam_PC"],"BehaviorParam_PC",b,A["BehaviorParam_PC"]);
                greatbow++;
            }
        }

        foreach(var (t,d) in tables) {
            P[t].Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));F[t].Bytes=P[t].Write();
            Unchanged(B[t],P[t],PARAMDEF.XmlDeserialize(Path.Combine(defs,d+".xml")),A[t],t);
        }
        Directory.CreateDirectory(output);
        var path=Path.Combine(output,"regulation.bin");RegulationDecryptor.EncryptERRegulation(path,reg);
        var check=RegulationDecryptor.DecryptERRegulation(path);
        foreach(var f in reg.Files)if(!f.Bytes.SequenceEqual(check.Files.Single(x=>x.Name==f.Name).Bytes))throw new Exception("Regulation roundtrip mismatch");
        Console.WriteLine($"DeadEyeAssets: dagger {Dagger}, draw effects {Stage1}-{Release} (impact {impact}), {shots.Length} stage-2 shots, {ballistaShots.Length} ballista eye shots, {greatbow} greatbow skill shots, {dexAe} ranged dex element rows, {jumpShots.Length} jump shots, {EmberTexts.Length} ember goods; other rows unchanged.");

        // ── 文本（需要游戏目录的 oo2core_6_win64.dll） ──
        var oodle=Path.Combine(game,"oo2core_6_win64.dll");
        if(!File.Exists(oodle)){Console.WriteLine("DeadEyeAssets: oo2core_6_win64.dll not found; text skipped (run on Windows with the game directory).");return;}
        Oodle.Oodle6Ptr=System.Runtime.InteropServices.NativeLibrary.Load(oodle);
        foreach(var lang in new[]{"zhocn","zhotw","engus"}) {
            var relative=$"msg/{lang}/item_dlc02.msgbnd.dcx";var source=Path.Combine(input,relative);
            if(!File.Exists(source)){Console.WriteLine($"DeadEyeAssets: {relative} missing; skipped");continue;}
            var msg=BND4.Read(source);
            foreach(var (id,table,zh,tw,en) in Text) {
                var files=msg.Files.Where(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/')).Split("_dlc")[0]==table).ToArray();
                if(files.Length==0)throw new Exception($"{lang}: {table} missing");
                var text=lang switch {"zhocn"=>zh,"zhotw"=>tw,_=>en};
                foreach(var file in files){var fmg=FMG.Read(file.Bytes);fmg.Entries.RemoveAll(e=>e.ID==id);fmg.Entries.Add(new FMG.Entry(id,text));file.Bytes=fmg.Write();}
            }
            var dest=Path.Combine(output,relative);Directory.CreateDirectory(Path.GetDirectoryName(dest)!);msg.Write(dest);
            var roundtrip=BND4.Read(dest);
            foreach(var f in msg.Files)if(!f.Bytes.SequenceEqual(roundtrip.Files.Single(x=>x.ID==f.ID).Bytes))throw new Exception("Text roundtrip mismatch");
            Console.WriteLine($"DeadEyeAssets: {relative} written.");
        }
        PatchMenus(input,output);
    }
    public static void PatchMenus(string input,string output) {
        foreach(var (lang,index) in new[]{("zhocn",0),("zhotw",1),("engus",2)}) {
            var relative=$"msg/{lang}/menu_dlc02.msgbnd.dcx";var source=Path.Combine(input,relative);
            if(!File.Exists(source)){Console.WriteLine($"DeadEyeAssets: {relative} missing; skipped");continue;}
            var msg=BND4.Read(source);var file=msg.Files.Single(f=>f.ID==33);var fmg=FMG.Read(file.Bytes);
            foreach(var (id,zh,tw,en) in EventTexts) {
                var text=index switch {0=>zh,1=>tw,_=>en};
                var old=fmg.Entries.SingleOrDefault(e=>e.ID==id);
                if(old!=null&&!string.IsNullOrEmpty(old.Text)&&old.Text!=text&&!(id==9500123&&old.Text==text+(index==2?" (F6)":"（F6）")))throw new Exception($"{relative}: dialogue text {id} already used");
                fmg.Entries.RemoveAll(e=>e.ID==id);fmg.Entries.Add(new FMG.Entry(id,text));
            }
            fmg.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));file.Bytes=fmg.Write();
            var dest=Path.Combine(output,relative);Directory.CreateDirectory(Path.GetDirectoryName(dest)!);msg.Write(dest);
            var roundtrip=BND4.Read(dest);
            foreach(var f in msg.Files)if(!f.Bytes.SequenceEqual(roundtrip.Files.Single(x=>x.ID==f.ID).Bytes))throw new Exception("Menu text roundtrip mismatch");
            Console.WriteLine($"DeadEyeAssets: {relative} written ({EventTexts.Length} event dialogue lines).");
        }
    }
    /// 导出菜单贴图里的物品图标（给奖励卡用）：input/menu/hi 的 01_common → output/icons/图集.dds 与 icons.tsv（图标号、图集、x、y、宽、高）
    // ── 死瞳余烬的原生图标：单独一张图集 SB_Icon_TowerDeadEye（3 × 3 格，480 × 480），图标号 63051–63059 ──
    // 不扩大作者的 SB_Icon_TowerEmbers（作者以后重新生成它时不会冲掉死瞳的），也不和作者以后的 65000+序号 撞号
    public const string DeadEyeAtlas="SB_Icon_TowerDeadEye";
    public const int DeadEyeIconBase=63000;
    /// SceneBuilder <game> <output> <scene-assets> deadeye-atlas：读 scene-assets 下 menu/hi 与 locales/*/menu/hi 的 01_common，
    /// 加图集与布局写到 output 的同名位置（其他贴图、布局逐字节不变，写完回读核对）
    public static void BuildAtlas(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate output required");
        var cells=EmberTexts.Select(e=>e.index).ToArray();
        const int Columns=3;int rows=(cells.Length+Columns-1)/Columns,width=Columns*160,height=rows*160;
        var pixels=new byte[width*height*4];
        for(int k=0;k<cells.Length;k++) {
            var rgba=File.ReadAllBytes(Path.Combine(input,"reward-icons",$"{990000+cells[k]}.rgba"));
            if(rgba.Length!=102400)throw new Exception($"Invalid DeadEye emblem {990000+cells[k]}");
            for(int y=0;y<160;y++)for(int x=0;x<160;x++) {
                int src=(y*160+x)*4,dst=((k/Columns*160+y)*width+k%Columns*160+x)*4;
                pixels[dst]=rgba[src+2];pixels[dst+1]=rgba[src+1];pixels[dst+2]=rgba[src];pixels[dst+3]=rgba[src+3];
            }
        }
        var dds=new byte[128+pixels.Length];
        void U(int offset,uint value)=>BitConverter.GetBytes(value).CopyTo(dds,offset);
        U(0,0x20534444);U(4,124);U(8,0x100f);U(12,(uint)height);U(16,(uint)width);U(20,(uint)width*4);U(28,1);U(76,32);U(80,0x41);U(88,32);U(92,0xff0000);U(96,0xff00);U(100,0xff);U(104,0xff000000);U(108,0x1000);pixels.CopyTo(dds,128);
        var roots=new[]{""}.Concat(Directory.Exists(Path.Combine(input,"locales"))?Directory.GetDirectories(Path.Combine(input,"locales")).Select(d=>Path.Combine("locales",Path.GetFileName(d))):[]);
        foreach(var root in roots) {
            var relative=Path.Combine(root,"menu","hi");var dir=Path.Combine(input,relative);
            if(!File.Exists(Path.Combine(dir,"01_common.tpf.dcx"))||!File.Exists(Path.Combine(dir,"01_common.sblytbnd.dcx")))continue;
            var tpf=TPF.Read(Path.Combine(dir,"01_common.tpf.dcx"));var layout=BND4.Read(Path.Combine(dir,"01_common.sblytbnd.dcx"));
            foreach(var f in layout.Files.Where(f=>f.Name.EndsWith(".layout")&&!f.Name.EndsWith(DeadEyeAtlas+".layout"))) {
                var xml=System.Xml.Linq.XElement.Parse(System.Text.Encoding.UTF8.GetString(f.Bytes));
                foreach(var e in xml.Elements())if(System.Text.RegularExpressions.Regex.Match((string?)e.Attribute("name")??"",@"MENU_ItemIcon_(\d+)") is var m&&m.Success&&cells.Any(c=>DeadEyeIconBase+c==int.Parse(m.Groups[1].Value)))throw new Exception($"Icon ID collision {m.Groups[1].Value} in {f.Name}");
            }
            var originalTextures=tpf.Textures.Where(t=>t.Name!=DeadEyeAtlas).ToArray();var originalLayouts=layout.Files.Where(f=>!f.Name.EndsWith(DeadEyeAtlas+".layout")).ToArray();
            tpf.Textures.RemoveAll(t=>t.Name==DeadEyeAtlas);layout.Files.RemoveAll(f=>f.Name.EndsWith(DeadEyeAtlas+".layout"));
            tpf.Textures.Add(new TPF.Texture(DeadEyeAtlas,9,0,dds,TPF.TPFPlatform.PC){Mipmaps=1});
            var xmlOut=new System.Xml.Linq.XElement("TextureAtlas",new System.Xml.Linq.XAttribute("imagePath",DeadEyeAtlas+".png"));
            for(int k=0;k<cells.Length;k++)xmlOut.Add(new System.Xml.Linq.XElement("SubTexture",new System.Xml.Linq.XAttribute("name",$"MENU_ItemIcon_{DeadEyeIconBase+cells[k]}.png"),new System.Xml.Linq.XAttribute("x",k%Columns*160),new System.Xml.Linq.XAttribute("y",k/Columns*160),new System.Xml.Linq.XAttribute("width",160),new System.Xml.Linq.XAttribute("height",160),new System.Xml.Linq.XAttribute("half",0)));
            var template=layout.Files.First(f=>f.Name.EndsWith(".layout"));
            var name=template.Name[..(template.Name.LastIndexOf('\\')+1)]+DeadEyeAtlas+".layout";
            layout.Files.Add(new BinderFile(template.Flags,layout.Files.Max(f=>f.ID)+1,name,System.Text.Encoding.UTF8.GetBytes(xmlOut.ToString())){CompressionInfo=template.CompressionInfo});
            var dest=Path.Combine(output,relative);Directory.CreateDirectory(dest);
            tpf.Write(Path.Combine(dest,"01_common.tpf.dcx"));layout.Write(Path.Combine(dest,"01_common.sblytbnd.dcx"));
            var check=TPF.Read(Path.Combine(dest,"01_common.tpf.dcx"));var checkLayout=BND4.Read(Path.Combine(dest,"01_common.sblytbnd.dcx"));
            foreach(var t in originalTextures)if(!check.Textures.Single(x=>x.Name==t.Name).Bytes.SequenceEqual(t.Bytes))throw new Exception($"Unrelated texture changed: {relative} {t.Name}");
            foreach(var f in originalLayouts)if(!checkLayout.Files.Single(x=>x.ID==f.ID).Bytes.SequenceEqual(f.Bytes))throw new Exception("Unrelated layout changed");
            if(!check.Textures.Single(t=>t.Name==DeadEyeAtlas).Bytes.SequenceEqual(dds))throw new Exception("DeadEye atlas roundtrip failed");
            Console.WriteLine($"DeadEyeAssets: {relative}: {cells.Length} DeadEye ember icons added ({width}x{height}), existing resources preserved");
        }
    }
    public static void ExportIcons(string input,string output,int[] ids) {
        var dir=Path.Combine(input,"menu","hi");
        var tpf=TPF.Read(Path.Combine(dir,"01_common.tpf.dcx"));var layout=BND4.Read(Path.Combine(dir,"01_common.sblytbnd.dcx"));
        var dest=Path.Combine(output,"icons");Directory.CreateDirectory(dest);
        var lines=new List<string>();var atlases=new HashSet<string>();
        foreach(var f in layout.Files.Where(f=>f.Name.EndsWith(".layout"))) {
            var xml=System.Xml.Linq.XElement.Parse(System.Text.Encoding.UTF8.GetString(f.Bytes));
            var atlas=Path.GetFileNameWithoutExtension((string?)xml.Attribute("imagePath")??"");
            foreach(var e in xml.Elements()) {
                var m=System.Text.RegularExpressions.Regex.Match((string?)e.Attribute("name")??"",@"MENU_ItemIcon_(\d+)\.png");
                if(!m.Success||!ids.Contains(int.Parse(m.Groups[1].Value)))continue;
                lines.Add($"{int.Parse(m.Groups[1].Value)}\t{atlas}\t{e.Attribute("x")!.Value}\t{e.Attribute("y")!.Value}\t{e.Attribute("width")!.Value}\t{e.Attribute("height")!.Value}");
                atlases.Add(atlas);
            }
        }
        foreach(var a in atlases)File.WriteAllBytes(Path.Combine(dest,a+".dds"),tpf.Textures.Single(t=>t.Name==a).Bytes);
        File.WriteAllLines(Path.Combine(dest,"icons.tsv"),lines);
        var missing=ids.Where(id=>!lines.Any(l=>l.StartsWith(id+"\t"))).ToArray();
        Console.WriteLine($"DeadEyeAssets: exported {lines.Count} icons from {atlases.Count} atlases"+(missing.Length>0?$"; missing {string.Join(",",missing)}":""));
    }
}
